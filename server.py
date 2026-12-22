import os
import json, re, time, subprocess, sys, hashlib, threading, traceback
from concurrent.futures import ThreadPoolExecutor
from functools import wraps
from pathlib import Path
import requests
from fastapi import FastAPI, HTTPException, Query, Request
from fastapi.responses import FileResponse, JSONResponse
from fastapi.staticfiles import StaticFiles
from starlette.middleware.trustedhost import TrustedHostMiddleware
from ytmusicapi import YTMusic
from timing import align, cache

desktop_key = os.getenv("STILLWAVE_KEY")
extension = ".webm" if desktop_key else ".m4a"
app = FastAPI(docs_url=None, redoc_url=None)
app.add_middleware(TrustedHostMiddleware, allowed_hosts=["localhost", "127.0.0.1"])


@app.middleware("http")
async def local(request: Request, call_next):
    if desktop_key and request.headers.get("x-stillwave") != desktop_key:
        return JSONResponse({}, 403)
    if request.url.path.startswith("/api/") and request.headers.get(
        "sec-fetch-site", "same-origin"
    ) not in ("same-origin", "none"):
        return JSONResponse({}, 403)
    response = await call_next(request)
    if desktop_key and request.url.path == "/":
        response.headers["X-Stillwave-Ready"] = desktop_key
        response.headers["Content-Security-Policy"] = (
            "default-src 'self'; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'"
        )
    return response


pool = ThreadPoolExecutor(6)
workers = ThreadPoolExecutor(3)
jobs = {}
mutex = threading.Lock()


def memo(fn):
    @wraps(fn)
    def get(*args):
        path = cache / (
            hashlib.sha256(repr((fn.__name__, args)).encode()).hexdigest() + ".json"
        )
        if path.exists() and time.time() - path.stat().st_mtime < 86400:
            return json.loads(path.read_text(encoding="utf8"))
        try:
            result = fn(*args)
        except Exception:
            if path.exists():
                return json.loads(path.read_text(encoding="utf8"))
            raise
        tmp = path.with_suffix(f".{threading.get_ident()}.tmp")
        tmp.write_text(json.dumps(result), encoding="utf8")
        tmp.replace(path)
        return result

    return get


def photo(item, size=480):
    pics = item.get("thumbnails") or []
    if not pics:
        return ""
    return re.sub(r"=w\d+-h\d+", f"=w{size}-h{size}", pics[-1]["url"])


def artist(a):
    return dict(
        id=a.get("browseId") or a.get("id"),
        name=a.get("artist") or a.get("title") or a.get("name"),
        img=photo(a),
    )


def album(a):
    return dict(
        id=a.get("browseId"),
        name=a.get("title"),
        img=photo(a),
        sub=a.get("year") or (a.get("artists") or [{}])[0].get("name"),
    )


def songs(data, parent=None):
    parent = parent or {}
    return [
        dict(
            id=s["videoId"],
            name=s["title"],
            artists=s.get("artists") or parent.get("artists") or [],
            img=photo(s) or photo(parent),
            duration=s.get("duration"),
            album=s.get("album") or parent.get("album"),
        )
        for s in data
        if s.get("videoId") and s.get("isAvailable", True)
    ]


@memo
def search(q, kind):
    data = YTMusic().search(q, filter=kind, limit=20)
    if kind == "songs":
        return songs(data)
    return [
        artist(x) if kind == "artists" else album(x) for x in data if x.get("browseId")
    ]


@app.get("/api/search")
def find(q: str = Query(min_length=1, max_length=150)):
    tasks = {k: pool.submit(search, q, k) for k in ("songs", "artists", "albums")}
    return {k: v.result() for k, v in tasks.items()}


picks = [
    "Save Your Tears The Weeknd",
    "Birds of a Feather Billie Eilish",
    "Pink + White Frank Ocean",
    "Good Days SZA",
    "Nights Like This The Kid Laroi",
    "Espresso Sabrina Carpenter",
    "Die With A Smile Lady Gaga",
    "Ivy Frank Ocean",
    "Supercut Lorde",
    "Saturn SZA",
    "Midnight City M83",
    "As It Was Harry Styles",
]
names = [
    "SZA",
    "Sabrina Carpenter",
    "The Weeknd",
    "Kendrick Lamar",
    "Rihanna",
    "Billie Eilish",
    "Lana Del Rey",
    "Drake",
    "Ariana Grande",
    "Tyler The Creator",
    "Bruno Mars",
    "Olivia Rodrigo",
]


@app.get("/api/home")
def home():
    tasks = [
        pool.submit(search, q, "artists" if q in names else "songs")
        for q in names + picks
    ]

    def first(group):
        out = []
        for t in group:
            try:
                out.append(t.result()[0])
            except Exception:
                traceback.print_exc()
        return out

    return dict(artists=first(tasks[: len(names)]), songs=first(tasks[len(names) :]))


@memo
def catalog(kind, id):
    y = YTMusic()
    if kind == "artist":
        a = y.get_artist(id)
        sec = lambda key: (a.get(key) or {}).get("results", [])
        popular = sec("songs")
        playlist = (a.get("songs") or {}).get("browseId")
        if playlist:
            try:
                popular = (
                    y.get_playlist(playlist.removeprefix("VL"), limit=100)["tracks"]
                    or popular
                )
            except Exception:
                pass
        return dict(
            id=id,
            name=a["name"],
            img=photo(a),
            bio=a.get("description"),
            sub=a.get("subscribers"),
            songs=songs(popular, {"artists": [dict(id=id, name=a["name"])]}),
            albums=list(map(album, sec("albums") + sec("singles"))),
            artists=list(map(artist, sec("related"))),
        )
    a = y.get_album(id)
    a["album"] = dict(id=id, name=a["title"])
    return dict(
        id=id,
        name=a["title"],
        img=photo(a, 720),
        sub=a.get("year"),
        artists=a.get("artists"),
        songs=songs(a["tracks"], a),
    )


@app.get("/api/detail/{kind}/{id}")
def details(kind: str, id: str):
    if kind not in ("artist", "album") or not re.fullmatch(r"[\w-]{3,100}", id):
        raise HTTPException(400)
    return catalog(kind, id)


def download(id):
    subprocess.run(
        [
            sys.executable,
            "-m",
            "yt_dlp",
            "--ignore-config",
            "--js-runtimes",
            "node",
            "--no-playlist",
            "--no-mtime",
            "--no-progress",
            "-f",
            "ba[ext=webm]" if desktop_key else "ba[ext=m4a]/ba",
            *(["--fixup", "never"] if desktop_key else ["-x", "--audio-format", "m4a"]),
            "-o",
            str(cache / (id + ".%(ext)s")),
            "https://music.youtube.com/watch?v=" + id,
        ],
        check=True,
        timeout=140,
    )
    for f in cache.glob("*" + extension):
        if (
            time.time() - f.stat().st_mtime > 86400
            and f.stem != id
            and f.stem not in jobs
        ):
            f.unlink(missing_ok=True)
    file = media(id)
    if not file.is_file() or file.stat().st_size == 0:
        raise ValueError("Missing audio")
    file.touch()


def job(key, fn, *args):
    with mutex:
        if key not in jobs:
            jobs[key] = workers.submit(fn, *args)
        task = jobs[key]
        if not task.done():
            return False
        del jobs[key]
    try:
        task.result()
    except Exception:
        traceback.print_exc()
        raise HTTPException(502, "Source unavailable")
    return True


def media(id):
    if not re.fullmatch("[a-zA-Z0-9_-]{11}", id):
        raise HTTPException(400)
    return cache / (id + extension)


@app.get("/api/prepare/{id}")
def prepare(id: str):
    file = media(id)
    if id in jobs or not file.exists():
        return dict(ready=job(id, download, id))
    return dict(ready=True)


@app.get("/api/audio/{id}")
def stream(id: str):
    file = media(id)
    if id in jobs or not file.exists():
        raise HTTPException(404)
    return FileResponse(file, media_type="audio/webm" if desktop_key else "audio/mp4")


@memo
def lyrics(title, name, duration):
    params = dict(track_name=title, artist_name=name)
    r = requests.get("https://lrclib.net/api/search", params=params, timeout=15)
    r.raise_for_status()
    hits = [
        x
        for x in r.json()
        if abs(x["duration"] - duration) < 5 and x.get("syncedLyrics")
    ]
    if not hits:
        return []
    raw = min(hits, key=lambda x: abs(x["duration"] - duration))["syncedLyrics"]
    return [
        dict(at=round(int(m) * 60 + float(s), 3), text=t.strip())
        for m, s, t in re.findall(r"\[(\d+):([\d.]+)\](.*)", raw)
    ]


def sync(file, lines, dest):
    data = align(file, lines)
    tmp = dest.with_suffix(".pending")
    tmp.write_text(json.dumps(data), encoding="utf8")
    tmp.replace(dest)


@app.get("/api/lyrics/{id}")
def words(
    id: str,
    title: str = Query(max_length=250),
    name: str = Query(max_length=150),
    duration: int = Query(gt=0, lt=43200),
):
    file = media(id)
    dest = cache / (id + ".words")
    if dest.exists() and (dest.name not in jobs or jobs[dest.name].done()):
        jobs.pop(dest.name, None)
        return dict(lines=json.loads(dest.read_text(encoding="utf8")))
    lines = lyrics(title, name, duration)
    pending = False
    text = " ".join(l["text"] for l in lines)
    english = re.findall(
        r"\b(?:the|and|you|your|it|my|in|to|is|of|me|that|for|with|on|this|we|are|what|but|like|can)\b",
        text,
        re.I,
    )
    if lines and len(english) >= 3 and file.exists() and duration < 900:
        try:
            pending = not job(dest.name, sync, file, lines, dest)
            if not pending:
                lines = json.loads(dest.read_text(encoding="utf8"))
        except HTTPException:
            pass
    return dict(lines=lines, pending=pending)


app.mount("/", StaticFiles(directory="dist", html=True, check_dir=False))
