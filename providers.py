"""Independent lyric sources. Never wait for these on the audio path."""

import base64
import re
from urllib.parse import quote

import requests
from ytmusicapi import YTMusic


def get(url, **params):
    r = requests.get(url, params=params, timeout=(3, 7))
    r.raise_for_status()
    if len(r.content) > 2_000_000:
        raise ValueError("Oversized response")
    return r.json()


def normalize(value):
    return "".join(c for c in value.casefold() if c.isalnum())


def matches(song, artists, ms, title, name, duration):
    return (
        abs(int(ms) / 1000 - duration) < 4
        and normalize(song) == normalize(title)
        and normalize(name) in [normalize(a) for a in artists]
    )


def better(source, title, name, duration, album):
    result = get(
        "https://api.betterlyrics.org/" + source + "/getLyrics",
        s=title,
        a=name,
        d=duration,
        al=album,
    )
    return dict(text=result.get("lyrics"))


def kugou(title, name, duration, album):
    host = "https://lyrics.kugou.com/"
    try:
        data = get(
            host + "search",
            ver=1,
            man="yes",
            client="pc",
            keyword=name + " - " + title,
            duration=duration * 1000,
        )
        for t in data.get("candidates", []):
            if matches(
                t["song"],
                re.split(r"、| & |,", t["singer"]),
                t["duration"],
                title,
                name,
                duration,
            ):
                data = get(
                    host + "download",
                    ver=1,
                    client="pc",
                    id=t["id"],
                    accesskey=t["accesskey"],
                    fmt="lrc",
                    charset="utf8",
                )
                if data.get("content"):
                    return dict(
                        text=base64.b64decode(data["content"]).decode("utf-8-sig")
                    )
    except (requests.RequestException, ValueError, KeyError):
        pass
    return better("kugou", title, name, duration, album)


def yrc(text):
    rows = []
    for line in text.splitlines():
        m = re.match(r"^\[(\d+),(\d+)\]", line)
        if not m:
            continue
        words = []
        for at, span, word in re.findall(r"\((\d+),(\d+),\d+\)([^()]*)", line):
            if not word.strip():
                continue
            words.append(
                dict(
                    at=int(at) / 1000,
                    end=(int(at) + int(span)) / 1000,
                    text=word.strip(),
                )
            )
        if words:
            rows.append(
                dict(
                    at=int(m[1]) / 1000,
                    end=(int(m[1]) + int(m[2])) / 1000,
                    text=" ".join(w["text"] for w in words),
                    words=words,
                )
            )
    return rows


def netease(title, name, duration):
    host = "https://music.163.com/api/"
    results = get(host + "search/get", s=name + " " + title, type=1, limit=8)
    for t in results["result"].get("songs", []):
        if matches(
            t["name"],
            [a["name"] for a in t["artists"]],
            t["duration"],
            title,
            name,
            duration,
        ):
            data = get(host + "song/lyric", id=t["id"], lv=-1, kv=-1, tv=-1, yv=-1)
            rows = yrc((data.get("yrc") or {}).get("lyric") or "")
            if sum(len(r["words"]) > 1 for r in rows) >= 3:
                return dict(lines=rows)
            return dict(text=(data.get("lrc") or {}).get("lyric"))


def lookup(provider, video, title, name, duration, album):
    if provider in ("ttml", "qq"):
        return better(provider, title, name, duration, album)
    if provider == "kugou":
        return kugou(title, name, duration, album)
    if provider == "netease":
        return netease(title, name, duration)
    if provider == "youtube":
        client = YTMusic()
        key = client.get_watch_playlist(videoId=video, limit=1).get("lyrics")
        result = client.get_lyrics(key, timestamps=True) if key else None
        if result:
            source = result.get("source", "").removeprefix("Source: ")
            if result["hasTimestamps"]:
                return dict(
                    credit=source,
                    lines=[
                        dict(at=x.start_time / 1000, end=x.end_time / 1000, text=x.text)
                        for x in result["lyrics"]
                    ],
                )
            return dict(text=result["lyrics"], credit=source, plain=True)
    if provider == "ovh":
        data = get(
            "https://api.lyrics.ovh/v1/"
            + quote(name, safe="")
            + "/"
            + quote(title, safe="")
        )
        return dict(text=data.get("lyrics"), plain=True)
