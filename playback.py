"""Shared, progressive audio cache. Playback never waits for the lyric worker."""

import os, re, threading, time, logging
from concurrent.futures import ThreadPoolExecutor
from fastapi import APIRouter, HTTPException, Request
from fastapi.responses import FileResponse, StreamingResponse, Response
from yt_dlp import YoutubeDL
from yt_dlp.networking import Request as MediaRequest
from timing import cache

router = APIRouter()
desktop = bool(os.getenv("STILLWAVE_KEY"))
ext = ".webm" if desktop else ".m4a"
mime = "audio/webm" if desktop else "audio/mp4"
lock = threading.RLock()
pending = {}
active = {}
warmers = ThreadPoolExecutor(3)
intent_worker = ThreadPoolExecutor(1)
openings = ThreadPoolExecutor(2)
prefixes = {}
PREFIX_SIZE = 256 * 1024
players = ThreadPoolExecutor(4)
logger = logging.getLogger("uvicorn.error")


def media(id):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{11}", id):
        raise HTTPException(400)
    return cache / (id + ext)


def resolve(id):
    opts = dict(
        quiet=True,
        noprogress=True,
        no_warnings=True,
        noplaylist=True,
        js_runtimes={"node": {}},
        socket_timeout=12,
        retries=2,
        extractor_retries=1,
        fixup="never",
        updatetime=False,
        format=f"ba[ext={ext[1:]}][protocol=https]",
        extractor_args={"youtube": {"skip": ["hls", "dash", "translated_subs"]}},
    )
    with YoutubeDL(opts) as y:
        return opts, y.extract_info(
            "https://music.youtube.com/watch?v=" + id, download=False
        )


def schedule_prefix(id, future):
    # The source may require a delay before audio becomes available.
    if future.cancelled() or future.exception():
        return
    _, info = future.result()
    if not info.get("filesize") or info["filesize"] <= PREFIX_SIZE:
        return
    delay = max(0, (info.get("available_at") or 0) - int(time.time()))
    timer = threading.Timer(delay, lambda: openings.submit(fetch_prefix, id, future))
    timer.daemon = True
    timer.start()


def fetch_prefix(id, future):
    with lock:
        if pending.get(id, (None, None))[1] is not future:
            return
    opts, info = future.result()
    try:
        headers = {
            **info.get("http_headers", {}),
            "Range": f"bytes=0-{PREFIX_SIZE - 1}",
        }
        with (
            YoutubeDL({**opts, "socket_timeout": 4}) as y,
            y.urlopen(MediaRequest(info["url"], headers=headers)) as response,
        ):
            if (
                response.status != 206
                or response.headers.get("Content-Range")
                != f"bytes 0-{PREFIX_SIZE - 1}/{info['filesize']}"
            ):
                return
            data = response.read(PREFIX_SIZE)
        with lock:
            if len(data) == PREFIX_SIZE and pending.get(id, (None, None))[1] is future:
                prefixes[id] = data
    except Exception:
        # A failed hint must never prevent an ordinary play request.
        logger.debug("Opening buffer unavailable for %s", id)


def prune():
    for k, (stamp, f) in list(pending.items()):
        if time.monotonic() - stamp > 1200 or (f.done() and f.exception()):
            pending.pop(k, None)
            prefixes.pop(k, None)


@router.get("/api/warm/{id}")
def warm(id: str, urgent: bool = False):
    path = media(id)
    with lock:
        prune()
        if path.exists() or id in active or id in pending:
            return {"accepted": True}
        if sum(not f.done() for _, f in pending.values()) >= (4 if urgent else 3):
            return {"accepted": False}
        if len(pending) >= 30:
            old = next(iter(pending))
            pending.pop(old)
            prefixes.pop(old, None)
        worker = (
            intent_worker
            if urgent and sum(not f.done() for _, f in pending.values()) >= 3
            else warmers
        )
        pending[id] = (time.monotonic(), worker.submit(resolve, id))
        pending[id][1].add_done_callback(lambda f: schedule_prefix(id, f))
        return {"accepted": True}


class Transfer:
    def __init__(self, id):
        self.id = id
        self.path = media(id)
        self.part = self.path.with_name(self.path.name + ".part")
        self.signal = threading.Condition()
        self.total = self.received = 0
        self.done = False
        self.seed = b""

    def progress(self, event):
        if event["status"] != "downloading":
            return
        with self.signal:
            self.total = event.get("total_bytes") or 0
            self.received = event.get("downloaded_bytes") or 0
            self.signal.notify_all()

    def run(self):
        try:
            with lock:
                prune()
                _, future = pending.pop(self.id, (0, None))
                prefix = prefixes.pop(self.id, None)
            for attempt in range(2):
                try:
                    opts, info = (
                        future.result() if future and not attempt else resolve(self.id)
                    )
                    resume = bool(prefix and not attempt)
                    if resume:
                        with self.signal:
                            self.seed = prefix
                            self.total = info["filesize"]
                            self.received = len(prefix)
                            self.signal.notify_all()
                        self.part.write_bytes(prefix)
                    opts.update(
                        outtmpl=str(self.path),
                        progress_hooks=[self.progress],
                        continuedl=resume,
                    )
                    with YoutubeDL(opts) as y:
                        y.process_info(info)
                    if not self.path.is_file() or not self.path.stat().st_size:
                        raise OSError("No audio")
                    break
                except Exception:
                    if attempt or (self.received and not resume):
                        raise
            for file in cache.glob("*" + ext):
                try:
                    if file != self.path and time.time() - file.stat().st_mtime > 86400:
                        file.unlink(missing_ok=True)
                except OSError:
                    pass
        except Exception:
            logger.warning("Playback source unavailable for %s", self.id)
        finally:
            with self.signal:
                self.done = True
                self.signal.notify_all()
            with lock:
                active.pop(self.id, None)

    def read(self, start, end):
        while start <= end:
            with self.signal:
                if not self.signal.wait_for(
                    lambda: self.done or self.received > start, timeout=60
                ):
                    return
                # Only treat EOF as final if the transfer was already finished
                # before this read. The .part may be renamed during open().
                finished = self.done
                stop = min(end + 1, start + 131072)
                if not finished:
                    stop = min(stop, self.received)
            if start < len(self.seed):
                data = self.seed[start:stop]
                start += len(data)
                yield data
                continue
            # Close between reads so yt-dlp can finalize the file on Windows.
            try:
                with (self.path if self.path.exists() else self.part).open("rb") as f:
                    f.seek(start)
                    data = f.read(stop - start)
            except (FileNotFoundError, PermissionError):
                # Windows can briefly deny access to a file pending rename.
                data = b""
            if not data:
                if finished:
                    return
                time.sleep(0.015)
                continue
            start += len(data)
            yield data


def prepare(id):
    path = media(id)
    with lock:
        if path.is_file() and path.stat().st_size:
            return None
        if id not in active:
            task = active[id] = Transfer(id)
            players.submit(task.run)
        return active[id]


@router.get("/api/next/{id}")
def preload(id: str):
    media(id)
    with lock:
        if len(active) < 2:
            prepare(id)
    return Response(status_code=204)


@router.get("/api/audio/{id}")
def stream(id: str, request: Request):
    task = prepare(id)
    if task:
        with task.signal:
            if not task.signal.wait_for(
                lambda: task.done or (task.total and task.received >= 12288), timeout=75
            ):
                raise HTTPException(504)
            if not task.done:
                size = task.total
                raw = request.headers.get("range", "")
                match = re.fullmatch(r"bytes=(\d+)-(\d*)", raw)
                start = int(match[1]) if match else 0
                end = min(int(match[2]), size - 1) if match and match[2] else size - 1
                if start > end:
                    return Response(
                        status_code=416, headers={"Content-Range": f"bytes */{size}"}
                    )
                headers = {
                    "Content-Length": str(end - start + 1),
                    "Accept-Ranges": "bytes",
                    "Cache-Control": "no-store",
                }
                if match:
                    headers["Content-Range"] = f"bytes {start}-{end}/{size}"
                return StreamingResponse(
                    task.read(start, end),
                    status_code=206 if match else 200,
                    headers=headers,
                    media_type=mime,
                )
    if not media(id).exists():
        raise HTTPException(502, "Audio unavailable")
    return FileResponse(media(id), media_type=mime)
