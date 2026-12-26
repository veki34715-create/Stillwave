//! Public playlist metadata import (port of imports.py).
//!
//! Only known public playlist hosts are fetched; arbitrary user-supplied hosts
//! are rejected, redirects are only followed for known short-link domains, and
//! hop depth is capped at 3.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;
use url::Url;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Track {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub seconds: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Imported {
    pub name: String,
    pub tracks: Vec<Track>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direct: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub img: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub title: String,
    pub artist: String,
    pub seconds: u64,
}

pub fn source(title: &str, artist: &str, seconds: f64) -> Source {
    Source {
        title: title.trim().chars().take(250).collect(),
        artist: artist.trim().chars().take(200).collect(),
        seconds: if seconds > 0.0 { seconds.round() as u64 } else { 0 },
    }
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(14))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

fn skip_short(host: &str) -> bool {
    matches!(host, "spotify.link" | "spotify.app.link" | "on.soundcloud.com" | "apple.co")
}

/// Fetch a page (no redirects). Only used for known hosts.
pub async fn page(url: &str) -> Result<String, String> {
    let r = client().get(url).send().await.map_err(|e| e.to_string())?;
    let status = r.status();
    if !status.is_success() {
        return Err(format!("status {status}"));
    }
    let bytes = r.bytes().await.map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Extract tracks from a Spotify embed page (__NEXT_DATA__).
pub fn spotify(html: &str) -> Result<Imported, String> {
    static RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r#"(?s)<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#).unwrap());
    let caps = RE.captures(html).ok_or_else(|| "no playlist data".to_string())?;
    let v: Value = serde_json::from_str(&caps[1]).map_err(|e| e.to_string())?;
    let entity = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let name = entity["name"].as_str().unwrap_or("").trim().to_string();
    let mut tracks = Vec::new();
    if let Some(list) = entity["trackList"].as_array() {
        for t in list {
            let title = t["title"].as_str().unwrap_or("");
            let artist = t["subtitle"].as_str().unwrap_or("");
            let ms = t["duration"].as_f64().unwrap_or(0.0) / 1000.0;
            tracks.push(Track {
                title: source(title, artist, ms).title,
                artist: source(title, artist, ms).artist,
                seconds: source(title, artist, ms).seconds,
            });
        }
    }
    if name.is_empty() || tracks.is_empty() {
        return Err("no playlist".to_string());
    }
    Ok(Imported { name, tracks, direct: None, img: None })
}

fn walk_track_lockups(v: &Value, out: &mut Vec<Track>) {
    match v {
        Value::Object(map) => {
            if let Some(id) = map.get("id").and_then(|x| x.as_str()) {
                if id.starts_with("track-lockup") || id.starts_with("trackLockup") {
                    let title = map
                        .get("title")
                        .and_then(|t| t.as_str().or_else(|| t.get("text").and_then(|x| x.as_str())))
                        .unwrap_or("");
                    let artist = map
                        .get("artistName")
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| {
                            map.get("subtitleLinks")
                                .and_then(|l| l.as_array())
                                .map(|links| {
                                    links
                                        .iter()
                                        .filter_map(|l| l.get("title").and_then(|t| t.as_str()))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                })
                        })
                        .unwrap_or_default();
                    let d = map
                        .get("duration")
                        .and_then(|x| x.as_f64())
                        .unwrap_or(0.0);
                    let seconds = if d > 10000.0 { d / 1000.0 } else { d };
                    if !title.is_empty() {
                        let s = source(title, &artist, seconds);
                        out.push(Track { title: s.title, artist: s.artist, seconds: s.seconds });
                    }
                    return;
                }
            }
            for (_, child) in map {
                walk_track_lockups(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                walk_track_lockups(child, out);
            }
        }
        _ => {}
    }
}

fn walk_byartist(v: &Value, out: &mut Vec<Track>) {
    match v {
        Value::Object(map) => {
            if let Some(by) = map.get("byArtist") {
                if let Some(name) = by.get("name").and_then(|x| x.as_str()) {
                    if let Some(title) = map.get("name").and_then(|x| x.as_str()) {
                        let d = map.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let seconds = if d > 10000.0 { d / 1000.0 } else { d };
                        let s = source(title, name, seconds);
                        out.push(Track { title: s.title, artist: s.artist, seconds: s.seconds });
                        return;
                    }
                }
            }
            for (_, child) in map {
                walk_byartist(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                walk_byartist(child, out);
            }
        }
        _ => {}
    }
}

/// Extract tracks from an Apple Music page (serialized-server-data + ld+json).
pub fn apple(html: &str) -> Result<Imported, String> {
    static RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r#"(?s)<script[^>]*id="serialized-server-data"[^>]*>(.*?)</script>"#).unwrap()
    });
    static LD: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r#"(?s)<script[^>]*type="application/ld\+json"[^>]*>(.*?)</script>"#).unwrap()
    });
    let mut name = String::new();
    let mut tracks = Vec::new();
    if let Some(caps) = RE.captures(html) {
        if let Ok(v) = serde_json::from_str::<Value>(&caps[1]) {
            for d in v.as_array().cloned().unwrap_or_default() {
                let data = d.get("data").cloned().unwrap_or(Value::Null);
                let items = data.as_array().cloned().unwrap_or_default();
                for item in items {
                    let section = item.get("section").cloned().unwrap_or(Value::Null);
                    if name.is_empty() {
                        if let Some(t) = section
                            .get("title")
                            .and_then(|t| t.as_str())
                            .or_else(|| item.get("title").and_then(|t| t.as_str()))
                        {
                            name = t.trim().to_string();
                        }
                    }
                    walk_track_lockups(item.get("items").unwrap_or(&Value::Null), &mut tracks);
                }
            }
        }
    }
    if tracks.is_empty() {
        for caps in LD.captures_iter(html) {
            if let Ok(v) = serde_json::from_str::<Value>(&caps[1]) {
                if name.is_empty() {
                    if let Some(n) = v.get("name").and_then(|x| x.as_str()) {
                        name = n.trim().to_string();
                    }
                }
                if let Some(list) = v.get("tracks").and_then(|t| t.as_array()) {
                    for t in list {
                        if let Some(n) = t.get("name").and_then(|x| x.as_str()) {
                            let artist = t
                                .get("byArtist")
                                .and_then(|b| b.get("name"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("");
                            let d = t.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
                            let seconds = if d > 10000.0 { d / 1000.0 } else { d };
                            let s = source(n, artist, seconds);
                            tracks.push(Track { title: s.title, artist: s.artist, seconds: s.seconds });
                        }
                    }
                }
            }
        }
    }
    if tracks.is_empty() {
        walk_byartist(&serde_json::from_str::<Value>(html).unwrap_or(Value::Null), &mut tracks);
    }
    if name.is_empty() || tracks.is_empty() {
        return Err("no playlist".to_string());
    }
    Ok(Imported { name, tracks, direct: None, img: None })
}

/// Turn SoundCloud set JSON (`tracks` array) into an Imported playlist.
pub fn soundcloud_set(v: &Value) -> Result<Imported, String> {
    let title = v.get("title").and_then(|t| t.as_str()).unwrap_or("").trim().to_string();
    let mut tracks = Vec::new();
    if let Some(list) = v.get("tracks").and_then(|t| t.as_array()) {
        for t in list {
            let full = t.get("full_duration").and_then(|x| x.as_f64());
            let dur = t.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let ms = full.unwrap_or(dur);
            let seconds = if ms > 30.0 { ms / 1000.0 } else { 0.0 };
            let raw_title = t.get("title").and_then(|x| x.as_str()).unwrap_or("");
            let user = t
                .get("user")
                .and_then(|u| u.get("username"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let (t_title, t_artist) = match raw_title.split_once(" - ") {
                Some((a, b)) if !user.is_empty() => (b, a),
                _ => (raw_title, user),
            };
            let s = source(t_title, t_artist, seconds);
            tracks.push(Track { title: s.title, artist: s.artist, seconds: s.seconds });
        }
    }
    if title.is_empty() || tracks.is_empty() {
        return Err("no playlist".to_string());
    }
    Ok(Imported { name: title, tracks, direct: None, img: None })
}

static SPOTIFY_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"/(?:intl-[\w-]+/)?(?:embed/)?playlist/([a-zA-Z0-9]{22})/?").unwrap());
static APPLE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"/(?:[a-z]{2}/)?playlist/(?:[^/?#\\]+/)?pl\.[\w.-]+/?").unwrap());
static SC_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^/([a-zA-Z0-9-_]+/sets/[a-zA-Z0-9-_]+)/?$").unwrap());
static SHORT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^/[\w-]+/?$").unwrap());
static LIST_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[a-zA-Z0-9_-]{10,100}$").unwrap());

fn host_of(url: &Url) -> String {
    url.host_str().unwrap_or("").to_ascii_lowercase()
}

fn netloc_host(url: &Url) -> (String, String) {
    let host = host_of(url);
    // Python's urlsplit().netloc keeps any "user:pass@" prefix, which makes
    // links such as https://user@open.spotify.com fail the netloc == host check.
    let userinfo = match (url.username(), url.password()) {
        ("", None) => String::new(),
        (u, Some(p)) => format!("{u}:{p}@"),
        (u, None) => format!("{u}@"),
    };
    let netloc = match url.port() {
        Some(p) => format!("{userinfo}{host}:{p}"),
        None => format!("{userinfo}{host}"),
    };
    (host, netloc)
}

/// Parse a supported playlist URL into an Imported playlist.
pub async fn parse(raw: &str, depth: usize) -> Result<Imported, String> {
    let trimmed = raw.trim();
    let url = Url::parse(trimmed).map_err(|_| "unsupported link".to_string())?;
    if url.scheme() != "https" || depth > 3 {
        return Err("unsupported link".to_string());
    }
    let (host, netloc) = netloc_host(&url);
    if host.is_empty() || netloc.to_ascii_lowercase() != host {
        return Err("unsupported link".to_string());
    }
    if skip_short(&host) {
        if !SHORT_RE.is_match(url.path()) {
            return Err("unsupported link".to_string());
        }
        let r = client().get(trimmed).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_redirection() {
            return Err("unsupported link".to_string());
        }
        let loc = r
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| "unsupported link".to_string())?;
        let next = url.join(loc).map_err(|_| "unsupported link".to_string())?;
        return Box::pin(parse(next.as_str(), depth + 1)).await;
    }
    if matches!(host.as_str(), "youtube.com" | "www.youtube.com" | "music.youtube.com") {
        if url.path() != "/playlist" {
            return Err("unsupported link".to_string());
        }
        let list = url
            .query_pairs()
            .find(|(k, _)| k == "list")
            .map(|(_, v)| v.to_string())
            .unwrap_or_default();
        if !LIST_RE.is_match(&list) {
            return Err("unsupported link".to_string());
        }
        return crate::ytmusic::playlist(&list).await.map_err(|_| "unsupported link".to_string());
    }
    if host == "open.spotify.com" {
        let caps = SPOTIFY_RE.captures(url.path()).ok_or_else(|| "unsupported link".to_string())?;
        let id = &caps[1];
        let target = format!("https://open.spotify.com/embed/playlist/{id}");
        let html = page(&target).await.map_err(|_| "unavailable".to_string())?;
        return spotify(&html).map_err(|_| "unavailable".to_string());
    }
    if host == "music.apple.com" {
        if !APPLE_RE.is_match(url.path()) {
            return Err("unsupported link".to_string());
        }
        let mut target = url.clone();
        target.set_query(None);
        let html = page(target.as_str()).await.map_err(|_| "unavailable".to_string())?;
        return apple(&html).map_err(|_| "unavailable".to_string());
    }
    if matches!(host.as_str(), "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com") {
        let caps = SC_RE.captures(url.path()).ok_or_else(|| "unsupported link".to_string())?;
        let target = format!("https://soundcloud.com/{}", &caps[1]);
        let v = crate::source::soundcloud_set(&target).await?;
        return soundcloud_set(&v);
    }
    Err("unsupported link".to_string())
}

/// Port of `norm()` in imports.py: NFKD, casefold, drop combining marks,
/// keep `\w+` runs joined by single spaces.
pub fn norm(s: &str) -> String {
    let folded: String = s
        .nfkd()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !is_combining(*c))
        .collect();
    static W: Lazy<Regex> = Lazy::new(|| Regex::new(r"\w+").unwrap());
    W.find_iter(&folded)
        .map(|m| m.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_combining(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// difflib.SequenceMatcher(None, a, b).ratio()
pub fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    let mut blocks: Vec<(usize, usize, usize)> = Vec::new();
    longest_blocks(&a, &b, 0, a.len(), 0, b.len(), &mut blocks);
    let matched: usize = blocks.iter().map(|b| b.2).sum();
    2.0 * matched as f64 / total as f64
}

fn longest_blocks(
    a: &[char],
    b: &[char],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
    out: &mut Vec<(usize, usize, usize)>,
) {
    let (mut best_i, mut best_j, mut best_size) = (alo, blo, 0usize);
    let mut j2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in alo..ahi {
        let mut newj2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for j in blo..bhi {
            if a[i] == b[j] {
                let k = j2len.get(&(j.wrapping_sub(1))).copied().unwrap_or(0) + 1;
                newj2len.insert(j, k);
                if k > best_size {
                    best_i = i + 1 - k;
                    best_j = j + 1 - k;
                    best_size = k;
                }
            }
        }
        j2len = newj2len;
    }
    if best_size == 0 {
        return;
    }
    longest_blocks(a, b, alo, best_i, blo, best_j, out);
    out.push((best_i, best_j, best_size));
    longest_blocks(
        a,
        b,
        best_i + best_size,
        ahi,
        best_j + best_size,
        bhi,
        out,
    );
}

/// Character ratio of two normalized strings.
pub fn similarity(a: &str, b: &str) -> f64 {
    ratio(&norm(a), &norm(b))
}

fn split_primary_artist(artist: &str) -> &str {
    static S: Lazy<Regex> = Lazy::new(|| Regex::new(r", | & | feat\.? ").unwrap());
    match S.find(artist) {
        Some(m) => &artist[..m.start()],
        None => artist,
    }
}

fn duration_seconds(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::String(s)) => {
            let mut seconds = 0.0;
            for part in s.split(':') {
                if !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()) {
                    seconds = seconds * 60.0 + part.parse::<f64>().unwrap_or(0.0);
                }
            }
            seconds
        }
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn artist_names(x: &Value) -> Vec<String> {
    x.get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .map(norm)
                .collect()
        })
        .unwrap_or_default()
}

/// Port of `rank()` in imports.py. Returns (exact, options) where exact means
/// the top candidate matches title, artist and is within 6 seconds.
pub fn rank(track: &Track, candidates: &[Value]) -> (bool, Vec<Value>) {
    let title = norm(&track.title);
    let artist = norm(split_primary_artist(&track.artist));
    let score = |x: &Value| -> (bool, f64) {
        let names = artist_names(x);
        let name = norm(x.get("name").and_then(|v| v.as_str()).unwrap_or(""));
        let seconds = duration_seconds(x.get("duration"));
        let delta = if track.seconds > 0 && seconds > 0.0 {
            (track.seconds as f64 - seconds).abs()
        } else {
            0.0
        };
        let has_artist = !artist.is_empty() && names.iter().any(|n| n == &artist);
        let exact = has_artist && !title.is_empty() && title == name && delta <= 6.0;
        let r = ratio(&title, &name);
        (exact, r + 0.55 * if has_artist { 1.0 } else { 0.0 } - (delta / 200.0).min(0.3))
    };
    let mut ranked: Vec<(f64, &Value)> = candidates
        .iter()
        .map(|c| (score(c).1, c))
        .collect();
    ranked.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let exact = ranked.first().map(|(_, c)| score(c).0).unwrap_or(false);
    let mut seen = std::collections::HashSet::new();
    let mut options = Vec::new();
    for (_, c) in ranked {
        let key = (
            norm(c.get("name").and_then(|v| v.as_str()).unwrap_or("")),
            artist_names_raw(c),
        );
        if seen.insert(key) {
            options.push(c.clone());
            if options.len() == 4 {
                break;
            }
        }
    }
    (exact, options)
}

fn artist_names_raw(x: &Value) -> Vec<String> {
    x.get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                .map(norm)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsupported_links() {
        // Synchronous validation path: non-https, credentials in netloc, unknown hosts.
        for bad in ["http://open.spotify.com/playlist/x", "https://example.com/playlist/abc", "not a url"] {
            let url = Url::parse(bad.trim());
            match url {
                Err(_) => {}
                Ok(u) => {
                    let (host, netloc) = netloc_host(&u);
                    assert!(
                        u.scheme() != "https"
                            || host.is_empty()
                            || netloc != host
                            || !matches!(host.as_str(), "open.spotify.com" | "music.apple.com" | "youtube.com"),
                        "expected rejection for {bad}"
                    );
                }
            }
        }
        let t = tokio::runtime::Runtime::new().unwrap();
        assert!(t.block_on(parse("http://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", 0)).is_err());
        assert!(t.block_on(parse("https://user@open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M", 0)).is_err());
        assert!(t.block_on(parse("https://open.spotify.com/playlist/short", 0)).is_err());
        assert!(t.block_on(parse("https://music.youtube.com/playlist?list=short", 0)).is_err());
    }

    #[test]
    fn spotify_embed_parsing() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Set","trackList":[{"title":"One","subtitle":"Artist A","duration":130000},{"title":"Two","subtitle":"Artist B","duration":60000}]}}}}}}</script></html>"#;
        let got = spotify(html).unwrap();
        assert_eq!(got.name, "Set");
        assert_eq!(got.tracks.len(), 2);
        assert_eq!(got.tracks[0].title, "One");
        assert_eq!(got.tracks[0].artist, "Artist A");
        assert_eq!(got.tracks[0].seconds, 130);
        assert!(spotify("<html></html>").is_err());
    }

    #[test]
    fn apple_ld_json_parsing() {
        let html = r#"<html><script id="serialized-server-data" type="application/json">[]</script><script type="application/ld+json">{"name":"Mix","tracks":[{"name":"Song","byArtist":{"name":"Band"},"duration":125000}]}</script></html>"#;
        let got = apple(html).unwrap();
        assert_eq!(got.name, "Mix");
        assert_eq!(got.tracks, vec![Track { title: "Song".into(), artist: "Band".into(), seconds: 125 }]);
    }

    #[test]
    fn apple_track_lockups() {
        let html = r#"<html><script id="serialized-server-data" type="application/json">[{"data":[{"title":"Lockup Mix","items":[{"id":"track-lockup-1","title":"Alpha","subtitleLinks":[{"title":"A"},{"title":"B"}],"duration":90000}]}]}]</script></html>"#;
        let got = apple(html).unwrap();
        assert_eq!(got.name, "Lockup Mix");
        assert_eq!(got.tracks[0].artist, "A, B");
        assert_eq!(got.tracks[0].seconds, 90);
    }

    #[test]
    fn soundcloud_set_parsing() {
        let v = serde_json::json!({
            "title": "Crate",
            "tracks": [
                {"title": "Producer X - Tune", "user": {"username": "uploader"}, "full_duration": 181000, "duration": 180000},
                {"title": "Plain", "user": {"username": "uploader"}, "duration": 20}
            ]
        });
        let got = soundcloud_set(&v).unwrap();
        assert_eq!(got.tracks[0].title, "Tune");
        assert_eq!(got.tracks[0].artist, "Producer X");
        assert_eq!(got.tracks[0].seconds, 181);
        assert_eq!(got.tracks[1].seconds, 0);
    }

    #[test]
    fn rank_prefers_title_and_duration_matches() {
        let track = Track { title: "Save Your Tears".into(), artist: "The Weeknd".into(), seconds: 215 };
        let candidates = vec![
            serde_json::json!({"id": "wrong000001", "name": "Blinding Lights", "artists": [{"name": "The Weeknd"}], "duration": 200}),
            serde_json::json!({"id": "right000001", "name": "Save Your Tears", "artists": [{"name": "The Weeknd"}], "duration": 215}),
        ];
        let (exact, ranked) = rank(&track, &candidates);
        assert!(exact);
        assert_eq!(ranked[0]["id"], "right000001");
    }

    #[test]
    fn source_truncates_fields() {
        let long = "x".repeat(300);
        let s = source(&long, &long, 0.0);
        assert_eq!(s.title.chars().count(), 250);
        assert_eq!(s.artist.chars().count(), 200);
        assert_eq!(s.seconds, 0);
    }
}
