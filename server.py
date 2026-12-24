import os
import json, re, time, hashlib, threading, traceback
from concurrent.futures import ThreadPoolExecutor
from functools import wraps
from pathlib import Path
import requests
from fastapi import FastAPI, HTTPException, Query, Request
from fastapi.responses import JSONResponse
from fastapi.staticfiles import StaticFiles
from starlette.middleware.trustedhost import TrustedHostMiddleware
from ytmusicapi import YTMusic
from timing import align, cache
from contextlib import asynccontextmanager

desktop_key = os.getenv("STILLWAVE_KEY")
from playback import media, router as audio_router, active, warm


@asynccontextmanager
async def lifespan(app):
    if desktop_key:
        warm("RmYCOm4ehKs")
        warm("WKZO-CWeOVA")
    yield


app = FastAPI(docs_url=None, redoc_url=None, lifespan=lifespan)
app.include_router(audio_router)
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
            "default-src 'self'; media-src 'self' blob:; connect-src 'self' https://zsflblkuqbcwhglrdnlu.supabase.co; img-src 'self' https: data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'"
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
    found = tasks["songs"].result()
    for track in found[:2]:
        warm(track["id"])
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
    # Resolve the initial picks while the live landing page is being assembled.
    for video in ("RmYCOm4ehKs", "WKZO-CWeOVA"):
        warm(video)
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


@memo
def lyrics(title, name, duration):
    params = dict(track_name=title, artist_name=name)
    r = requests.get("https://lrclib.net/api/search", params=params, timeout=15)
    r.raise_for_status()
    hits = [
        x
        for x in r.json()
        if isinstance(x, dict)
        and isinstance(x.get("duration"), (int, float))
        and abs(x["duration"] - duration) < 5
        and isinstance(x.get("syncedLyrics"), str)
        and x["syncedLyrics"]
    ]
    if not hits:
        return []
    raw = min(hits, key=lambda x: abs(x["duration"] - duration))["syncedLyrics"]
    return [
        dict(at=round(int(m) * 60 + float(s), 3), text=t.strip())
        for m, s, t in re.findall(r"\[(\d+):(\d+(?:\.\d+)?)\](.*)", raw)
    ]


from providers import lookup

cached_lookup = memo(lookup)


@app.get("/api/provider/{provider}/{video}")
def provider_lyrics(
    provider: str,
    video: str,
    title: str = Query(max_length=250),
    name: str = Query(max_length=150),
    duration: int = Query(gt=0, lt=43200),
    album: str = Query("", max_length=250),
):
    media(video)
    if provider not in ("ttml", "qq", "netease", "youtube", "ovh", "kugou"):
        raise HTTPException(404)
    try:
        return cached_lookup(provider, video, title, name, duration, album) or {}
    except Exception:
        return {}


AMLL = "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/main/"


def canonical(value):
    return "".join(c for c in value.casefold() if c.isalnum())


@memo
def songbook():
    r = requests.get(AMLL + "metadata/raw-lyrics-index.jsonl", timeout=10)
    r.raise_for_status()
    index = {}
    for row in r.content.splitlines():
        if not row.strip():
            continue
        item = json.loads(row)
        meta = dict(item["metadata"])
        filename = item["rawLyricFile"]
        if not re.fullmatch(r"[\w-]+\.ttml", filename):
            continue
        for title in meta.get("musicName", []):
            for singer in meta.get("artists", []):
                index[canonical(title) + ":" + canonical(singer)] = filename
    return index


@memo
def score(title, artist):
    filename = songbook().get(canonical(title) + ":" + canonical(artist))
    if not filename:
        return None
    r = requests.get(AMLL + "raw-lyrics/" + filename, timeout=8)
    r.raise_for_status()
    if len(r.content) <= 512000:
        return r.content.decode("utf8")


@app.get("/api/score")
def community(title: str = Query(max_length=250), name: str = Query(max_length=150)):
    return {"text": score(title, name)}


@app.get("/api/version")
@memo
def latest_release():
    r = requests.get(
        "https://api.github.com/repos/veki34715-create/Stillwave/releases/latest",
        timeout=8,
    )
    r.raise_for_status()
    return {"version": r.json()["tag_name"].lstrip("v")}


@app.get("/api/storage")
def storage():
    files = [p for p in cache.iterdir() if p.suffix in (".webm", ".m4a")]
    return {
        "bytes": sum(p.stat().st_size for p in files if p.exists()),
        "songs": len(files),
    }


@app.post("/api/storage/clear")
def clear_audio(keep: str = ""):
    for p in cache.iterdir():
        if p.suffix in (".webm", ".m4a") and p.stem != keep and p.stem not in active:
            try:
                p.unlink()
            except OSError:
                continue
    return storage()


@app.get("/api/radio/{id}")
def radio(id: str):
    media(id)
    return songs(
        YTMusic().get_watch_playlist(videoId=id, radio=True, limit=30)["tracks"]
    )


presence_worker = ThreadPoolExecutor(1)
presence = None


def activity(client, title, artist):
    import asyncio
    from pypresence import Presence, ActivityType

    global presence
    if presence and (not title or client != presence.client_id):
        old, presence = presence, None
        try:
            old.clear()
        finally:
            old.close()
    if not title:
        return
    if not presence:
        loop = asyncio.new_event_loop()
        asyncio.set_event_loop(loop)
        rpc = Presence(client, loop=loop, connection_timeout=4, response_timeout=4)
        try:
            rpc.connect()
        except Exception:
            loop.close()
            raise
        presence = rpc
    try:
        presence.update(
            activity_type=ActivityType.LISTENING,
            details=title[:100],
            state=artist[:100] or None,
        )
    except Exception:
        old, presence = presence, None
        old.close()
        raise


@app.post("/api/presence")
def discord(data: dict[str, str]):
    if not desktop_key:
        raise HTTPException(404)
    client = data.get("client", "")
    if client and not re.fullmatch(r"[0-9]{16,22}", client):
        raise HTTPException(400)
    try:
        presence_worker.submit(
            activity,
            client,
            data.get("title", "") if client else "",
            data.get("artist", ""),
        ).result(timeout=12)
    except Exception:
        raise HTTPException(503, "Discord unavailable")
    return {"ok": True}


partial = {}


def sync(file, lines, dest):
    try:
        data = align(file, lines, lambda rows: partial.update({dest.name: rows}))
    finally:
        partial.pop(dest.name, None)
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
    dest = cache / (id + ".v2.words")
    if dest.exists():
        with mutex:
            jobs.pop(dest.name, None)
        return dict(lines=json.loads(dest.read_text(encoding="utf8")))
    lines = lyrics(title, name, duration)
    pending = bool(lines and not file.exists() and id in active)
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
    return dict(lines=partial.get(dest.name, lines), pending=pending)


import imports

imports.attach(app, search)
app.mount("/", StaticFiles(directory="dist", html=True, check_dir=False))
