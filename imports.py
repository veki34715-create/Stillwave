"""Read public playlist metadata only. Never fetch an arbitrary user-supplied host."""

import re, json, unicodedata
from urllib.parse import urlsplit, urljoin, parse_qs
from difflib import SequenceMatcher
import requests
from fastapi import APIRouter, HTTPException
from pydantic import BaseModel, Field
from yt_dlp import YoutubeDL
from yt_dlp.extractor.soundcloud import SoundcloudSetIE

router = APIRouter()


class Link(BaseModel):
    url: str = Field(max_length=2048)


class Track(BaseModel):
    title: str = Field(min_length=1, max_length=250)
    artist: str = Field(max_length=200)
    seconds: float = Field(default=0, ge=0, le=86400)


def page(url):
    r = requests.get(
        url,
        timeout=14,
        allow_redirects=False,
        headers={
            "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36"
        },
    )
    r.raise_for_status()
    return r.content.decode("utf8")


def source(title, artist, seconds=0):
    return dict(
        title=title.strip()[:250],
        artist=(artist or "").strip()[:200],
        seconds=seconds or 0,
    )


def spotify(html):
    script = re.search(
        r'<script[^>]+id="__NEXT_DATA__"[^>]*>(.*?)</script>', html, re.S
    )
    entity = json.loads(script[1])["props"]["pageProps"]["state"]["data"]["entity"]
    return entity["name"], [
        source(x["title"], x.get("subtitle"), (x.get("duration") or 0) / 1000)
        for x in entity["trackList"]
        if x.get("title")
    ]


def apple(html):
    script = re.search(
        r'<script[^>]+id="serialized-server-data"[^>]*>(.*?)</script>', html, re.S
    )

    def walk(o):
        if isinstance(o, list):
            for x in o:
                yield from walk(x)
        elif isinstance(o, dict):
            if str(o.get("id", "")).startswith("track-lockup") and o.get("title"):
                artist = o.get("artistName") or ", ".join(
                    x["title"] for x in o.get("subtitleLinks", [])
                )
                d = o.get("duration") or 0
                yield source(o["title"], artist, d / 1000 if d > 10000 else d)
            else:
                for x in o.values():
                    yield from walk(x)

    schema = json.loads(
        re.search(
            r'<script[^>]+type="application/ld\+json"[^>]*>(.*?)</script>', html, re.S
        )[1]
    )
    tracks = list(walk(json.loads(script[1]))) if script else []
    return schema["name"], tracks or [
        source(t["name"], (t.get("byArtist") or {}).get("name"))
        for t in schema["track"]
    ]


class PublicSet(SoundcloudSetIE):
    def _extract_set(self, playlist, token=None):
        rows = playlist["tracks"]
        missing = [str(x["id"]) for x in rows if not x.get("title")]
        resolved = {}
        for i in range(0, len(missing), 50):
            batch = self._call_api(
                self._API_V2_BASE + "tracks",
                str(playlist["id"]),
                query={"ids": ",".join(missing[i : i + 50])},
                headers=self._HEADERS,
            )
            resolved.update({x["id"]: x for x in batch})
        tracks = []
        for item in rows:
            x = resolved.get(item["id"], item)
            if not x.get("title"):
                continue
            artist = (x.get("publisher_metadata") or {}).get("artist") or (
                x.get("user") or {}
            ).get("username")
            title = x["title"]
            if " - " in title:
                credit, title = title.split(" - ", 1)
                artist = credit
            duration = (x.get("full_duration") or x.get("duration") or 0) / 1000
            tracks.append(source(title, artist, duration if duration > 30 else 0))
        return {"title": playlist["title"], "rows": tracks}


def parse(url, depth=0):
    p = urlsplit(url.strip())
    if (
        p.scheme != "https"
        or not p.hostname
        or p.netloc.lower() != p.hostname
        or depth > 3
    ):
        raise ValueError()
    host = p.hostname
    if host in (
        "spotify.link",
        "spotify.app.link",
        "on.soundcloud.com",
        "apple.co",
    ) and re.fullmatch(r"/[\w-]+/?", p.path):
        r = requests.get("https://" + host + p.path, allow_redirects=False, timeout=10)
        return parse(urljoin(url, r.headers["Location"]), depth + 1)
    if (
        host in ("youtube.com", "www.youtube.com", "music.youtube.com")
        and p.path == "/playlist"
    ):
        from ytmusicapi import YTMusic

        playlist = parse_qs(p.query).get("list", [""])[0]
        if not re.fullmatch(r"[a-zA-Z0-9_-]{10,100}", playlist):
            raise ValueError()
        data = YTMusic().get_playlist(playlist, limit=None)
        return data["title"], [
            dict(
                **source(t["title"], (t.get("artists") or [{}])[0].get("name") or ""),
                direct=dict(
                    id=t["videoId"],
                    name=t["title"],
                    artists=t.get("artists") or [],
                    duration=t.get("duration"),
                    album=t.get("album"),
                    img=(t.get("thumbnails") or [{}])[-1].get("url"),
                ),
            )
            for t in data["tracks"]
            if re.fullmatch(r"[a-zA-Z0-9_-]{11}", t.get("videoId") or "")
            and t.get("isAvailable", True)
        ]
    if host == "open.spotify.com":
        m = re.fullmatch(
            r"/(?:intl-[\w-]+/)?(?:embed/)?playlist/([a-zA-Z0-9]{22})/?", p.path
        )
        if m:
            return spotify(page("https://open.spotify.com/embed/playlist/" + m[1]))
    if host == "music.apple.com" and re.fullmatch(
        r"/(?:[a-z]{2}/)?playlist/(?:[^/?#\\]+/)?pl\.[\w.-]+/?", p.path
    ):
        return apple(page("https://music.apple.com" + p.path))
    if host in (
        "soundcloud.com",
        "www.soundcloud.com",
        "m.soundcloud.com",
    ) and re.fullmatch(r"/[\w-]+/sets/[\w-]+/?", p.path):
        with YoutubeDL(dict(quiet=True, no_warnings=True, socket_timeout=12)) as y:
            result = PublicSet(y).extract("https://soundcloud.com" + p.path.rstrip("/"))
            return result["title"], result["rows"]
    raise ValueError()


@router.post("/api/import")
def fetch_playlist(link: Link):
    try:
        name, tracks = parse(link.url)
        if not tracks:
            raise ValueError()
        return dict(name=name, tracks=tracks)
    except Exception as e:
        raise HTTPException(
            422,
            "Couldn’t read this playlist. Use the full HTTPS link to a public Spotify, YouTube, Apple Music or SoundCloud playlist.",
        ) from e


def norm(s):
    folded = unicodedata.normalize("NFKD", s.casefold())
    return " ".join(
        re.findall(r"\w+", "".join(c for c in folded if not unicodedata.combining(c)))
    )


def rank(t, tracks):
    def score(x):
        title = norm(t.title)
        artist = norm(re.split(r", | & | feat\.? ", t.artist)[0])
        names = [norm(a["name"]) for a in x["artists"]]
        name = norm(x["name"])
        seconds = 0
        for part in (x.get("duration") or "").split(":"):
            if part.isdigit():
                seconds = seconds * 60 + int(part)
        delta = abs(t.seconds - seconds) if t.seconds and seconds else 0
        exact = bool(
            artist and title and title == name and artist in names and delta <= 6
        )
        ratio = SequenceMatcher(None, title, name).ratio()
        return exact, ratio + 0.55 * (artist in names) - min(delta / 200, 0.3)

    ranked = sorted(tracks, key=score, reverse=True)
    unique = {}
    for x in ranked:
        unique.setdefault(
            (norm(x["name"]), tuple(norm(a["name"]) for a in x["artists"])), x
        )
    return dict(
        exact=bool(ranked and score(ranked[0])[0]), options=list(unique.values())[:4]
    )


def attach(app, search):
    @router.post("/api/match")
    def match(t: Track):
        query = (t.title + " " + t.artist).strip()[:150]
        tracks = search(query, "songs")
        if not tracks and t.artist:
            tracks = search(t.artist[:150], "songs")
        return rank(t, tracks)

    app.include_router(router)
