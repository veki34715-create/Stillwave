//! Local HTTP service — port of `server.py` and the `playback.py` routes.
//! Binds to 127.0.0.1 only. The Tauri webview reaches it through a fetch shim
//! that adds the per-launch `x-stillwave` key.

use axum::body::Body;
use axum::extract::{Path as AxPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use bytes::Bytes;
use futures_util::future::join_all;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::memo;
use crate::playback::Playback;
use crate::providers;
use crate::ytmusic;

pub struct AppState {
    pub playback: Arc<Playback>,
    pub cache: PathBuf,
    pub key: String,
    pub desktop: bool,
}

pub type Shared = Arc<AppState>;

pub fn router(state: Shared) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/api/home", get(home_api))
        .route("/api/search", get(search_api))
        .route("/api/detail/{kind}/{id}", get(detail_api))
        .route("/api/radio/{id}", get(radio_api))
        .route("/api/lyrics/{id}", get(lyrics_api))
        .route("/api/provider/{provider}/{video}", get(provider_api))
        .route("/api/score", get(score_api))
        .route("/api/version", get(version_api))
        .route("/api/storage", get(storage_api))
        .route("/api/storage/clear", post(storage_clear_api))
        .route("/api/import", post(import_api))
        .route("/api/match", post(match_api))
        .route("/api/presence", post(presence_api))
        .route("/api/prime", get(prime_api))
        .route("/api/prepare/{id}", get(prepare_api))
        .route("/api/warm/{id}", get(warm_api))
        .route("/api/next/{id}", get(next_api))
        .route("/api/audio/{id}", get(audio_api).head(audio_api))
        .layer(middleware::from_fn_with_state(state.clone(), auth))
        .layer(middleware::from_fn(cors))
        .with_state(state)
}

async fn root() -> Json<Value> {
    Json(json!({"ok": true, "service": "stillwave", "version": env!("CARGO_PKG_VERSION")}))
}

fn json_err(status: StatusCode, detail: &str) -> Response {
    (status, Json(json!({"detail": detail}))).into_response()
}

fn empty_err(status: StatusCode) -> Response {
    (status, Json(json!({}))).into_response()
}

fn add_cors(headers: &mut HeaderMap) {
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, HEAD, OPTIONS"),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("x-stillwave, content-type, range"),
    );
    headers.insert(
        header::ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static("content-range, content-length, accept-ranges"),
    );
    headers.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
}

async fn cors(req: Request<Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        let mut res = StatusCode::NO_CONTENT.into_response();
        add_cors(res.headers_mut());
        return res;
    }
    let mut res = next.run(req).await;
    add_cors(res.headers_mut());
    res
}

async fn auth(State(st): State<Shared>, req: Request<Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }
    let path = req.uri().path().to_string();
    if !st.key.is_empty() {
        // Media elements cannot attach custom headers, so audio GET/HEAD is
        // gated by the unguessable 11-char video id instead of the key.
        let audio = path.starts_with("/api/audio/")
            && matches!(*req.method(), Method::GET | Method::HEAD);
        if !audio {
            let ok = req
                .headers()
                .get("x-stillwave")
                .and_then(|v| v.to_str().ok())
                .map(|v| v == st.key)
                .unwrap_or(false);
            if !ok {
                return empty_err(StatusCode::FORBIDDEN);
            }
        }
    }
    let mut res = next.run(req).await;
    // Baseline desktop waits for this header on GET / before showing the window.
    if path == "/" && !st.key.is_empty() && res.status().is_success() {
        if let Ok(v) = HeaderValue::from_str(&st.key) {
            res.headers_mut().insert("x-stillwave-ready", v);
        }
    }
    res
}

// ---------------------------------------------------------------- helpers

static ID_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\w-]{3,100}$").unwrap());
static PHOTO_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"=w\d+-h\d+").unwrap());
static LRC_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\]([^\r\n]*)").unwrap());
static ENGLISH_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:the|and|you|your|it|my|in|to|is|of|me|that|for|with|on|this|we|are|what|but|like|can)\b").unwrap()
});
static CLIENT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[0-9]{16,22}$").unwrap());
static TTML_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\w-]+\.ttml$").unwrap());

const AMLL: &str = "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/main/";
const IMPORT_ERROR: &str = "Couldn\u{2019}t read this playlist. Use the full HTTPS link to a public Spotify, YouTube, Apple Music or SoundCloud playlist.";

const NAMES: [&str; 12] = [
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
];
const PICKS: [&str; 12] = [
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
];

pub fn photo(url: &str, size: u32) -> String {
    let repl = format!("=w{size}-h{size}");
    PHOTO_RE.replace_all(url, repl.as_str()).into_owned()
}

/// Display duration ("3:35" / "1:02:03") from seconds or an existing string.
pub fn fmt_duration(v: &Value) -> String {
    let secs = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => return s.clone(),
        _ => return String::new(),
    };
    let t = secs.max(0.0).round() as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, (t % 3600) / 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}

fn shape_song(
    s: &Value,
    parent_artists: Option<&[Value]>,
    parent_album: Option<&Value>,
    parent_img: Option<&str>,
) -> Option<Value> {
    let id = s
        .get("videoId")
        .or_else(|| s.get("id"))
        .and_then(|v| v.as_str())?;
    if !crate::playback::valid_id(id) {
        return None;
    }
    let artists = s
        .get("artists")
        .and_then(|a| a.as_array())
        .filter(|a| !a.is_empty())
        .map(Vec::as_slice)
        .or(parent_artists)
        .unwrap_or_default();
    let img_raw = s
        .get("img")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or(parent_img)
        .unwrap_or("");
    let album = s
        .get("album")
        .filter(|a| !a.is_null())
        .or(parent_album)
        .unwrap_or(&Value::Null);
    Some(json!({
        "id": id,
        "name": s.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        "artists": artists,
        "img": photo(img_raw, 480),
        "duration": fmt_duration(s.get("duration").unwrap_or(&Value::Null)),
        "album": album,
    }))
}

fn shape_songs(items: &[Value]) -> Vec<Value> {
    items.iter().filter_map(|s| shape_song(s, None, None, None)).collect()
}

fn shape_artist(x: &Value) -> Value {
    json!({
        "id": x.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        "name": x.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        "img": photo(x.get("img").and_then(|v| v.as_str()).unwrap_or(""), 480),
        "sub": x.get("sub").and_then(|v| v.as_str()).unwrap_or(""),
    })
}

fn shape_album(x: &Value) -> Value {
    json!({
        "id": x.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        "name": x.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        "img": photo(x.get("img").and_then(|v| v.as_str()).unwrap_or(""), 480),
        "sub": x.get("sub").cloned().unwrap_or(Value::Null),
    })
}

fn query_map(Query(m): Query<HashMap<String, String>>) -> HashMap<String, String> {
    m
}

fn parse_range(raw: Option<&str>, size: u64) -> (u64, u64, bool) {
    if let Some(h) = raw {
        if let Some(rest) = h.strip_prefix("bytes=") {
            if let Some((a, b)) = rest.split_once('-') {
                if !a.is_empty()
                    && a.chars().all(|c| c.is_ascii_digit())
                    && b.chars().all(|c| c.is_ascii_digit())
                {
                    let start = a.parse::<u64>().unwrap_or(0);
                    let end = if b.is_empty() {
                        size.saturating_sub(1)
                    } else {
                        b.parse::<u64>().unwrap_or(0).min(size.saturating_sub(1))
                    };
                    return (start, end, true);
                }
            }
        }
    }
    (0, size.saturating_sub(1), false)
}

pub fn parse_lrc(raw: &str) -> Vec<Value> {
    LRC_RE
        .captures_iter(raw)
        .map(|c| {
            let m: f64 = c[1].parse().unwrap_or(0.0);
            let s: f64 = c[2].parse().unwrap_or(0.0);
            let at = ((m * 60.0 + s) * 1000.0).round() / 1000.0;
            json!({"at": at, "text": c[3].trim()})
        })
        .collect()
}

pub fn canonical(value: &str) -> String {
    value
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_alphanumeric())
        .collect()
}

// ---------------------------------------------------------------- catalog

async fn search_cached(st: &Shared, q: &str, kind: &str) -> Result<Vec<Value>, String> {
    let key = memo::key("search", &[q, kind]);
    let mut raw: Vec<Value> = memo::memo_json(&st.cache, &key, memo::TTL, || async {
        ytmusic::search(q, kind).await
    })
    .await?;
    if raw.is_empty() {
        // An empty list is not worth keeping: earlier builds cached these
        // while the parser was broken. Ask YouTube Music again and replace it.
        raw = ytmusic::search(q, kind).await?;
        if !raw.is_empty() {
            let _ = memo::write(&memo::path_for(&st.cache, &key), &raw);
        }
    }
    Ok(match kind {
        "songs" => shape_songs(&raw),
        "artists" => raw.iter().filter(|x| x["id"].as_str().map(|s| !s.is_empty()).unwrap_or(false)).map(shape_artist).collect(),
        _ => raw.iter().filter(|x| x["id"].as_str().map(|s| !s.is_empty()).unwrap_or(false)).map(shape_album).collect(),
    })
}

async fn search_api(State(st): State<Shared>, q: Query<HashMap<String, String>>) -> Response {
    let qm = query_map(q);
    let Some(q) = qm.get("q").cloned() else {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "q is required");
    };
    if q.is_empty() || q.chars().count() > 150 {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "q must be 1..150 characters");
    }
    let (songs, artists, albums) = tokio::join!(
        search_cached(&st, &q, "songs"),
        search_cached(&st, &q, "artists"),
        search_cached(&st, &q, "albums")
    );
    let songs = match songs {
        Ok(v) => v,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    for s in songs.iter().take(1) {
        if let Some(id) = s["id"].as_str() {
            st.playback.preload(id, false, false);
        }
    }
    Json(json!({
        "songs": songs,
        "artists": artists.unwrap_or_default(),
        "albums": albums.unwrap_or_default(),
    }))
    .into_response()
}

async fn home_api(State(st): State<Shared>) -> Response {
    let artist_futs = NAMES.iter().map(|q| search_cached(&st, q, "artists"));
    let song_futs = PICKS.iter().map(|q| search_cached(&st, q, "songs"));
    let (artists, songs) = tokio::join!(join_all(artist_futs), join_all(song_futs));
    let first = |group: Vec<Result<Vec<Value>, String>>| -> Vec<Value> {
        group
            .into_iter()
            .filter_map(|r| r.ok().and_then(|v| v.into_iter().next()))
            .collect()
    };
    Json(json!({"artists": first(artists), "songs": first(songs)})).into_response()
}

async fn catalog(kind: &str, id: &str) -> Result<Value, String> {
    let d = ytmusic::detail(kind, id).await?;
    let name = d["name"].as_str().unwrap_or("").to_string();
    if kind == "album" {
        let album_ref = json!({"id": id, "name": name});
        let artists = d["artists"].as_array().map(Vec::as_slice).unwrap_or_default();
        let parent_artists = if artists.is_empty() { None } else { Some(artists) };
        let src = d["tracks"].as_array().map(Vec::as_slice).unwrap_or_default();
        let songs: Vec<Value> = src
            .iter()
            .filter_map(|s| shape_song(s, parent_artists, Some(&album_ref), d["img"].as_str()))
            .collect();
        let sub = d["year"]
            .as_u64()
            .map(|y| json!(y.to_string()))
            .unwrap_or_else(|| d["sub"].clone());
        Ok(json!({
            "id": id, "name": name, "img": photo(d["img"].as_str().unwrap_or(""), 720),
            "sub": sub, "artists": artists, "songs": songs
        }))
    } else {
        let parent = vec![json!({"id": id, "name": name})];
        let src = d["songs"].as_array().map(Vec::as_slice).unwrap_or_default();
        let songs: Vec<Value> = src
            .iter()
            .filter_map(|s| shape_song(s, Some(&parent), None, None))
            .collect();
        let albums: Vec<Value> = d["albums"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(shape_album).collect();
        let related: Vec<Value> = d["artists"].as_array().map(Vec::as_slice).unwrap_or_default().iter().map(shape_artist).collect();
        let sub_raw = d["sub"].as_str().unwrap_or("");
        let sub_l = sub_raw.to_lowercase();
        let sub = if sub_l.contains("monthly audience") {
            sub_raw.split(" monthly audience").next().unwrap_or("").trim()
        } else if sub_l.contains("subscriber") {
            sub_raw
        } else {
            ""
        };
        Ok(json!({
            "id": id, "name": name, "img": photo(d["img"].as_str().unwrap_or(""), 480),
            "bio": Value::Null, "sub": sub, "songs": songs, "albums": albums, "artists": related
        }))
    }
}

async fn detail_api(State(st): State<Shared>, AxPath((kind, id)): AxPath<(String, String)>) -> Response {
    if (kind != "artist" && kind != "album") || !ID_RE.is_match(&id) {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    let key = memo::key("catalog", &[&kind, &id]);
    let mut res: Result<Value, String> = memo::memo_json(&st.cache, &key, memo::TTL, || catalog(&kind, &id)).await;
    let empty = res
        .as_ref()
        .map(|v| {
            let songs = v["songs"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            let albums = v["albums"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            let tracks = v["tracks"].as_array().map(|a| a.is_empty()).unwrap_or(true);
            songs && albums && tracks
        })
        .unwrap_or(false);
    if empty {
        match catalog(&kind, &id).await {
            Ok(fresh) => {
                if !fresh["songs"].as_array().map(|a| a.is_empty()).unwrap_or(true) {
                    let _ = memo::write(&memo::path_for(&st.cache, &key), &fresh);
                }
                res = Ok(fresh);
            }
            Err(e) => res = Err(e),
        }
    }
    match res {
        Ok(v) => Json(v).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}

async fn radio_api(State(st): State<Shared>, AxPath(id): AxPath<String>) -> Response {
    if st.playback.media(&id).is_none() {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    match ytmusic::radio(&id, 30).await {
        Ok(items) => Json(Value::Array(shape_songs(&items))).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}

// ---------------------------------------------------------------- lyrics

async fn lyrics_lrc(st: &Shared, title: &str, name: &str, duration: i64) -> Vec<Value> {
    let key = memo::key("lyrics", &[title, name, &duration.to_string()]);
    let res: Result<Vec<Value>, String> = memo::memo_json(&st.cache, &key, memo::TTL, || async {
        let r = providers::http()
            .get("https://lrclib.net/api/search")
            .query(&[("track_name", title), ("artist_name", name)])
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("lrclib {}", r.status()));
        }
        let arr: Vec<Value> = r.json().await.map_err(|e| e.to_string())?;
        let mut best: Option<(f64, String)> = None;
        for x in &arr {
            let Some(dur) = x.get("duration").and_then(|d| d.as_f64()) else { continue };
            let Some(synced) = x.get("syncedLyrics").and_then(|s| s.as_str()) else { continue };
            if synced.is_empty() {
                continue;
            }
            let delta = (dur - duration as f64).abs();
            if delta < 5.0 && best.as_ref().map(|(d, _)| delta < *d).unwrap_or(true) {
                best = Some((delta, synced.to_string()));
            }
        }
        Ok(match best {
            Some((_, raw)) => parse_lrc(&raw),
            None => Vec::new(),
        })
    })
    .await;
    res.unwrap_or_default()
}

async fn lyrics_api(
    State(st): State<Shared>,
    AxPath(id): AxPath<String>,
    q: Query<HashMap<String, String>>,
) -> Response {
    if st.playback.media(&id).is_none() {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    let qm = query_map(q);
    let (Some(title), Some(name)) = (qm.get("title"), qm.get("name")) else {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "title and name are required");
    };
    let duration: i64 = match qm.get("duration").and_then(|d| d.parse().ok()) {
        Some(d) if d > 0 && d < 43200 => d,
        _ => return json_err(StatusCode::UNPROCESSABLE_ENTITY, "duration out of range"),
    };
    if title.chars().count() > 250 || name.chars().count() > 150 {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "query too long");
    }
    let dest = st.cache.join(format!("{id}.v2.words"));
    if let Ok(bytes) = std::fs::read(&dest) {
        if let Ok(lines) = serde_json::from_slice::<Value>(&bytes) {
            return Json(json!({"lines": lines})).into_response();
        }
    }
    let lines = lyrics_lrc(&st, title, name, duration).await;
    // Word-level timing (timing::align) needs the ONNX acoustic model, which is
    // not bundled in this build, so `pending` is always false.
    Json(json!({"lines": lines, "pending": false})).into_response()
}

#[allow(dead_code)]
fn english_word_count(lines: &[Value]) -> usize {
    let text = lines
        .iter()
        .filter_map(|l| l.get("text").and_then(|t| t.as_str()))
        .collect::<Vec<_>>()
        .join(" ");
    ENGLISH_RE.find_iter(&text).count()
}

async fn provider_api(
    State(st): State<Shared>,
    AxPath((provider, video)): AxPath<(String, String)>,
    q: Query<HashMap<String, String>>,
) -> Response {
    if st.playback.media(&video).is_none() {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    if !matches!(provider.as_str(), "ttml" | "qq" | "netease" | "youtube" | "ovh" | "kugou") {
        return empty_err(StatusCode::NOT_FOUND);
    }
    let qm = query_map(q);
    let title = qm.get("title").cloned().unwrap_or_default();
    let name = qm.get("name").cloned().unwrap_or_default();
    let album = qm.get("album").cloned().unwrap_or_default();
    let duration: i64 = match qm.get("duration").and_then(|d| d.parse().ok()) {
        Some(d) if d > 0 && d < 43200 => d,
        _ => return json_err(StatusCode::UNPROCESSABLE_ENTITY, "duration out of range"),
    };
    if title.chars().count() > 250 || name.chars().count() > 150 || album.chars().count() > 250 {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "query too long");
    }
    let dstr = duration.to_string();
    let key = memo::key("lookup", &[&provider, &video, &title, &name, &dstr, &album]);
    let res: Result<Option<Value>, String> = memo::memo_json(&st.cache, &key, memo::TTL, || async {
        Ok(providers::lookup(&provider, &video, &title, &name, duration as u64, &album).await)
    })
    .await;
    Json(res.ok().flatten().unwrap_or_else(|| json!({}))).into_response()
}

// ---------------------------------------------------------------- score

fn index_record(index: &mut HashMap<String, String>, row: &[u8]) {
    let Ok(item) = serde_json::from_slice::<Value>(row) else { return };
    let Some(file) = item["rawLyricFile"].as_str().filter(|f| TTML_RE.is_match(f)) else { return };
    let meta = &item["metadata"];
    let Some(titles) = meta["musicName"].as_array() else { return };
    let Some(artists) = meta["artists"].as_array() else { return };
    for title in titles.iter().filter_map(Value::as_str) {
        let title = canonical(title);
        for artist in artists.iter().filter_map(Value::as_str) {
            index.insert(format!("{title}:{}", canonical(artist)), file.to_owned());
        }
    }
}

// Preserve partial UTF-8 sequences across network chunks and parse one row at a time.
fn index_chunk(index: &mut HashMap<String, String>, tail: &mut Vec<u8>, chunk: &[u8]) {
    for part in chunk.split_inclusive(|&b| b == b'\n') {
        tail.extend_from_slice(part);
        if part.ends_with(b"\n") {
            index_record(index, tail);
            tail.clear();
        }
    }
}

#[test]
fn split_catalog_records() {
    let mut index = HashMap::new();
    let mut tail = Vec::new();
    let record = r#"{"rawLyricFile":"one.ttml","metadata":{"musicName":["Café"],"artists":["A","B"]}}"#;
    for byte in format!("bad row\n{record}\r\n{record}").as_bytes().chunks(1) {
        index_chunk(&mut index, &mut tail, byte);
    }
    assert_eq!(tail, record.as_bytes());
    assert_eq!(index.len(), 2);
    assert_eq!(index[&format!("{}:{}", canonical("Café"), canonical("A"))], "one.ttml");
}

async fn songbook(st: &Shared) -> Option<HashMap<String, String>> {
    let res: Result<HashMap<String, String>, String> =
        memo::memo_json(&st.cache, "songbook", memo::TTL, || async {
            let mut r = providers::http()
                .get(format!("{AMLL}metadata/raw-lyrics-index.jsonl"))
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("songbook {}", r.status()));
            }
            let mut index = HashMap::new();
            let mut tail = Vec::new();
            while let Some(chunk) = r.chunk().await.map_err(|e| e.to_string())? {
                index_chunk(&mut index, &mut tail, &chunk);
            }
            if !tail.is_empty() {
                index_record(&mut index, &tail);
            }
            Ok(index)
        })
        .await;
    res.ok()
}

async fn score_ttml(st: &Shared, title: &str, artist: &str) -> Option<String> {
    let key = memo::key("score", &[title, artist]);
    let res: Result<Option<String>, String> = memo::memo_json(&st.cache, &key, memo::TTL, || async {
        let Some(book) = songbook(st).await else { return Ok(None) };
        let lookup = format!("{}:{}", canonical(title), canonical(artist));
        let Some(filename) = book.get(&lookup).cloned() else { return Ok(None) };
        drop(book);
        let r = providers::http()
            .get(format!("{AMLL}raw-lyrics/{filename}"))
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("score {}", r.status()));
        }
        let bytes = r.bytes().await.map_err(|e| e.to_string())?;
        if bytes.len() > 512_000 {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    })
    .await;
    res.unwrap_or(None)
}

async fn score_api(State(st): State<Shared>, q: Query<HashMap<String, String>>) -> Response {
    let qm = query_map(q);
    let title = qm.get("title").cloned().unwrap_or_default();
    let name = qm.get("name").cloned().unwrap_or_default();
    if title.chars().count() > 250 || name.chars().count() > 150 {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, "query too long");
    }
    let text = score_ttml(&st, &title, &name).await;
    Json(json!({"text": text})).into_response()
}

// ---------------------------------------------------------------- misc

async fn version_api(State(st): State<Shared>) -> Response {
    let res: Result<Value, String> = memo::memo_json(&st.cache, "latest_release", memo::TTL, || async {
        let r = providers::http()
            .get("https://api.github.com/repos/veki34715-create/Stillwave/releases/latest")
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("github {}", r.status()));
        }
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        let tag = v.get("tag_name").and_then(|t| t.as_str()).unwrap_or("");
        Ok(json!({"version": tag.trim_start_matches('v')}))
    })
    .await;
    match res {
        Ok(v) => Json(v).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &e),
    }
}

fn storage_snapshot(cache: &Path) -> Value {
    let mut bytes = 0u64;
    let mut songs = 0u64;
    if let Ok(rd) = std::fs::read_dir(cache) {
        for entry in rd.flatten() {
            let p = entry.path();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext == "webm" || ext == "m4a" {
                songs += 1;
                bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    json!({"bytes": bytes, "songs": songs})
}

async fn storage_api(State(st): State<Shared>) -> Json<Value> {
    Json(storage_snapshot(&st.cache))
}

async fn storage_clear_api(
    State(st): State<Shared>,
    q: Query<HashMap<String, String>>,
) -> Json<Value> {
    let keep = query_map(q).get("keep").cloned().unwrap_or_default();
    if let Ok(rd) = std::fs::read_dir(&st.cache) {
        for entry in rd.flatten() {
            let p = entry.path();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext != "webm" && ext != "m4a" {
                continue;
            }
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if stem == keep || st.playback.transfer(stem).is_some() {
                continue;
            }
            let _ = std::fs::remove_file(&p);
        }
    }
    Json(storage_snapshot(&st.cache))
}

// ---------------------------------------------------------------- import / match

#[derive(Deserialize)]
struct ImportBody {
    url: Option<String>,
}

async fn import_api(State(_st): State<Shared>, Json(body): Json<ImportBody>) -> Response {
    let Some(url) = body.url else {
        return json_err(StatusCode::UNPROCESSABLE_ENTITY, IMPORT_ERROR);
    };
    let _ = &_st;
    match crate::imports::parse(url.trim(), 0).await {
        Ok(imp) => Json(serde_json::to_value(&imp).unwrap_or_else(|_| json!({}))).into_response(),
        Err(_) => json_err(StatusCode::UNPROCESSABLE_ENTITY, IMPORT_ERROR),
    }
}

async fn match_api(State(st): State<Shared>, Json(track): Json<crate::imports::Track>) -> Response {
    let query: String = format!("{} {}", track.title, track.artist).trim().chars().take(150).collect();
    let mut found = match search_cached(&st, &query, "songs").await {
        Ok(v) => v,
        Err(e) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    if found.is_empty() && !track.artist.trim().is_empty() {
        let artist: String = track.artist.trim().chars().take(150).collect();
        found = search_cached(&st, &artist, "songs").await.unwrap_or_default();
    }
    let (exact, options) = crate::imports::rank(&track, &found);
    Json(json!({"exact": exact, "options": options})).into_response()
}

// ---------------------------------------------------------------- presence

#[derive(Deserialize)]
struct PresenceBody {
    #[serde(default)]
    client: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
}

async fn presence_api(State(st): State<Shared>, Json(body): Json<PresenceBody>) -> Response {
    if !st.desktop {
        return empty_err(StatusCode::NOT_FOUND);
    }
    if !body.client.is_empty() && !CLIENT_RE.is_match(&body.client) {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    let title = if body.client.is_empty() { String::new() } else { body.title };
    let pid = std::process::id();
    let fut = crate::discord::set_activity(&body.client, &title, &body.artist, pid);
    match tokio::time::timeout(Duration::from_secs(12), fut).await {
        Ok(Ok(())) => Json(json!({"ok": true})).into_response(),
        _ => json_err(StatusCode::SERVICE_UNAVAILABLE, "Discord unavailable"),
    }
}

// ---------------------------------------------------------------- playback routes

async fn prime_api() -> StatusCode {
    crate::source::prime_resolver();
    StatusCode::NO_CONTENT
}

// HTMLMediaElement hides HTTP errors. Return only a safe failure category,
 // never the provider URL, query parameters, or resolver output.
async fn prepare_api(State(st): State<Shared>, AxPath(id): AxPath<String>) -> Json<Value> {
    let failure = if !crate::playback::valid_id(&id) {
        Some("invalid")
    } else if let Some(task) = st.playback.prepare(&id).await {
        if task.wait_ready(Duration::from_secs(30)).await {
            task.failure()
        } else {
            Some("timeout")
        }
    } else {
        None
    };
    Json(json!({"failure": failure}))
}

async fn warm_api(
    State(st): State<Shared>,
    AxPath(id): AxPath<String>,
    q: Query<HashMap<String, String>>,
) -> Response {
    if st.playback.media(&id).is_none() {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    let params = query_map(q);
    let urgent = params
        .get("urgent")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false);
    let accepted = if params.get("metadata").is_some_and(|v| v == "1") {
        st.playback.preload(&id, urgent, true)
    } else {
        st.playback.warm(&id, urgent).await
    };
    Json(json!({"accepted": accepted})).into_response()
}

async fn next_api(State(st): State<Shared>, AxPath(id): AxPath<String>) -> Response {
    if st.playback.media(&id).is_none() {
        return json_err(StatusCode::BAD_REQUEST, "");
    }
    st.playback.next(&id).await;
    StatusCode::NO_CONTENT.into_response()
}

fn file_stream(path: PathBuf, start: u64, len: u64) -> Body {
    let end = start + len;
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    // Open once and seek once, then keep reading sequentially from the same
    // handle instead of reopening the file for every 128 KiB chunk.
    let stream = futures_util::stream::unfold(
        (path, start, end, None::<tokio::fs::File>),
        |(path, pos, end, file)| async move {
            if pos >= end {
                return None;
            }
            let want = (end - pos).min(131_072) as usize;
            let res: Result<(Bytes, tokio::fs::File), std::io::Error> = async {
                let mut f = match file {
                    Some(f) => f,
                    None => {
                        let mut f = tokio::fs::File::open(&path).await?;
                        f.seek(std::io::SeekFrom::Start(pos)).await?;
                        f
                    }
                };
                let mut buf = vec![0u8; want];
                let n = f.read(&mut buf).await?;
                buf.truncate(n);
                Ok((Bytes::from(buf), f))
            }
            .await;
            match res {
                Ok((b, _f)) if b.is_empty() => None,
                Ok((b, f)) => {
                    let got = b.len() as u64;
                    Some((Ok::<Bytes, std::io::Error>(b), (path, pos + got, end, Some(f))))
                }
                Err(e) => Some((Err(e), (path, end, end, None))),
            }
        },
    );
    Body::from_stream(stream)
}

// Older cache names always end in .webm, including MP4 fallback streams.
fn media_type(path: &Path, fallback: &'static str) -> &'static str {
    use std::io::Read;
    let mut header = [0; 8];
    if std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut header)).is_ok() {
        if &header[4..] == b"ftyp" {
            return "audio/mp4";
        }
        if header.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
            return "audio/webm";
        }
    }
    fallback
}

#[test]
fn detect_mp4_in_webm_cache() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.webm");
    std::fs::write(&path, b"0000ftypM4A ").unwrap();
    assert_eq!(media_type(&path, "audio/webm"), "audio/mp4");
}

async fn audio_api(
    State(st): State<Shared>,
    AxPath(id): AxPath<String>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    let Some(path) = st.playback.media(&id) else {
        return json_err(StatusCode::BAD_REQUEST, "");
    };
    let raw_range = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let mime = st.playback.mime();
    let is_head = method == Method::HEAD;

    if let Some(task) = st.playback.prepare(&id).await {
        if !task.wait_ready(Duration::from_secs(30)).await {
            return json_err(StatusCode::GATEWAY_TIMEOUT, "");
        }
        if !task.is_done() {
            let mime = media_type(&task.part, mime);
            let Some(size) = task.total() else {
                return json_err(StatusCode::GATEWAY_TIMEOUT, "");
            };
            let (start, end, ranged) = parse_range(raw_range.as_deref(), size);
            if start > end {
                let mut res = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
                if let Ok(v) = HeaderValue::from_str(&format!("bytes */{size}")) {
                    res.headers_mut().insert(header::CONTENT_RANGE, v);
                }
                return res;
            }
            let mut res = Response::builder()
                .status(if ranged { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK })
                .header(header::CONTENT_TYPE, mime)
                .header(header::CONTENT_LENGTH, (end - start + 1).to_string())
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CACHE_CONTROL, "no-store");
            if ranged {
                res = res.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
            }
            let body = if is_head {
                Body::empty()
            } else {
                Body::from_stream(task.read_range(start, Some(end)))
            };
            return match res.body(body) {
                Ok(r) => r,
                Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, ""),
            };
        }
    }

    if !st.playback.has_file(&id) {
        return json_err(StatusCode::BAD_GATEWAY, "Audio unavailable");
    }
    let mime = media_type(&path, mime);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let (start, end, ranged) = parse_range(raw_range.as_deref(), size);
    if size > 0 && start > end {
        let mut res = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        if let Ok(v) = HeaderValue::from_str(&format!("bytes */{size}")) {
            res.headers_mut().insert(header::CONTENT_RANGE, v);
        }
        return res;
    }
    let len = if size == 0 { 0 } else { end - start + 1 };
    let mut res = Response::builder()
        .status(if ranged { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK })
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, len.to_string())
        .header(header::ACCEPT_RANGES, "bytes");
    if ranged {
        res = res.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
    }
    let body = if is_head || len == 0 {
        Body::empty()
    } else {
        file_stream(path, start, len)
    };
    match res.body(body) {
        Ok(r) => r,
        Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_parsing() {
        let rows = parse_lrc("[00:12.50] Hello world\n[01:02.25]  Second line \nnoise");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["at"], json!(12.5));
        assert_eq!(rows[0]["text"], json!("Hello world"));
        assert_eq!(rows[1]["at"], json!(62.25));
        assert_eq!(rows[1]["text"], json!("Second line"));
    }

    #[test]
    fn range_parsing() {
        assert_eq!(parse_range(Some("bytes=0-"), 1000), (0, 999, true));
        assert_eq!(parse_range(Some("bytes=100-199"), 1000), (100, 199, true));
        assert_eq!(parse_range(Some("bytes=100-5000"), 1000), (100, 999, true));
        assert_eq!(parse_range(Some("bytes=5000-"), 1000), (5000, 999, true));
        assert_eq!(parse_range(None, 1000), (0, 999, false));
        assert_eq!(parse_range(Some("items=0-1"), 1000), (0, 999, false));
        assert_eq!(parse_range(Some("bytes=10-20"), 0), (10, 0, true));
    }

    #[test]
    fn duration_formatting() {
        assert_eq!(fmt_duration(&json!(215.0)), "3:35");
        assert_eq!(fmt_duration(&json!(0.0)), "0:00");
        assert_eq!(fmt_duration(&json!(3723.0)), "1:02:03");
        assert_eq!(fmt_duration(&json!("4:01")), "4:01");
        assert_eq!(fmt_duration(&Value::Null), "");
    }

    #[test]
    fn photo_resize_and_canonical() {
        assert_eq!(
            photo("https://lh3.googleusercontent.com/abc=w60-h60-l90-rj", 480),
            "https://lh3.googleusercontent.com/abc=w480-h480-l90-rj"
        );
        assert_eq!(photo("https://i.ytimg.com/vi/x/hqdefault.jpg", 480), "https://i.ytimg.com/vi/x/hqdefault.jpg");
        assert_eq!(canonical("Save Your Tears!"), "saveyourtears");
        assert_eq!(canonical("The Weeknd"), "theweeknd");
    }

    #[test]
    fn song_shaping() {
        let raw = json!({"videoId": "dQw4w9WgXcQ", "name": "Song", "artists": [{"id": "UC1", "name": "A"}], "duration": 215.0, "img": "https://x/i=w60-h60", "album": null});
        let s = shape_song(&raw, None, None, None).unwrap();
        assert_eq!(s["id"], "dQw4w9WgXcQ");
        assert_eq!(s["duration"], "3:35");
        assert_eq!(s["img"], "https://x/i=w480-h480");
        assert!(shape_song(&json!({"videoId": "bad id"}), None, None, None).is_none());
        // Parent album/artists fill missing fields.
        let parent_artists = vec![json!({"id": "UC2", "name": "Artist"})];
        let parent_album = json!({"id": "MPREb_1", "name": "Album"});
        let s2 = shape_song(&json!({"videoId": "dQw4w9WgXcQ", "name": "T", "duration": "3:35"}), Some(&parent_artists), Some(&parent_album), Some("https://x/p=w60-h60")).unwrap();
        assert_eq!(s2["artists"], json!(parent_artists));
        assert_eq!(s2["album"]["name"], "Album");
        assert_eq!(s2["img"], "https://x/p=w480-h480");
        assert_eq!(s2["duration"], "3:35");
    }
}
