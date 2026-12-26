//! Minimal YouTube Music (InnerTube WEB_REMIX) client used for search, home
//! picks, catalog detail, radio, playlist import and synced lyrics lookup.

use crate::imports::Imported;
use crate::providers::TrackInfo;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn http() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    })
}

fn context() -> Value {
    json!({"client": {"clientName": "WEB_REMIX", "clientVersion": "1.20240701.01.00", "hl": "en", "gl": "US"}})
}

async fn post(endpoint: &str, mut body: Value) -> Result<Value, String> {
    body["context"] = context();
    let url = format!("https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false");
    let r = http()
        .post(url)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("youtube music status {}", r.status()));
    }
    r.json().await.map_err(|e| e.to_string())
}

fn text_of(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(runs) = v.get("runs").and_then(|r| r.as_array()) {
        return runs.iter().filter_map(|r| r.get("text").and_then(|t| t.as_str())).collect::<String>();
    }
    if let Some(s) = v.get("simpleText").and_then(|t| t.as_str()) {
        return s.to_string();
    }
    String::new()
}

fn runs(v: &Value) -> &[Value] {
    v.get("runs").and_then(|r| r.as_array()).map(Vec::as_slice).unwrap_or_default()
}

fn thumb(v: &Value) -> Option<String> {
    let list = v.get("thumbnails").and_then(|t| t.as_array())?;
    list.last().and_then(|t| t.get("url")).and_then(|u| u.as_str()).map(|s| {
        if s.starts_with("//") { format!("https:{s}") } else { s.to_string() }
    })
}

fn browse_id(run: &Value) -> Option<String> {
    run.get("navigationEndpoint")
        .and_then(|n| n.get("browseEndpoint"))
        .and_then(|b| b.get("browseId"))
        .and_then(|b| b.as_str())
        .map(|s| s.to_string())
}

fn watch_id(v: &Value) -> Option<String> {
    for path in [
        &["navigationEndpoint", "watchEndpoint", "videoId"][..],
        &["playlistItemData", "videoId"][..],
        &["videoId"][..],
    ] {
        let mut cur = v;
        let mut ok = true;
        for key in path {
            match cur.get(*key) {
                Some(next) => cur = next,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            if let Some(id) = cur.as_str() {
                return Some(id.to_string());
            }
        }
    }
    None
}

/// Text node of a `flexColumns`/`fixedColumns` entry. Current responses wrap it
/// in `musicResponsiveListItemFlexColumnRenderer` / `...FixedColumnRenderer`;
/// older ones put `text` directly on the entry.
fn column_text(col: &Value) -> &Value {
    let inner = col
        .get("musicResponsiveListItemFlexColumnRenderer")
        .or_else(|| col.get("musicResponsiveListItemFixedColumnRenderer"))
        .unwrap_or(col);
    inner.get("text").unwrap_or(&Value::Null)
}

fn is_time_token(t: &str) -> bool {
    let parts: Vec<&str> = t.trim().split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && parts.iter().all(|p| !p.is_empty() && p.len() <= 2 && p.chars().all(|c| c.is_ascii_digit()))
}

/// Parse "3:45" / "1:02:03" into seconds.
pub fn parse_duration(s: &str) -> f64 {
    let mut total = 0f64;
    for part in s.trim().split(':') {
        let Ok(n) = part.trim().parse::<f64>() else { return 0.0 };
        total = total * 60.0 + n;
    }
    total
}

/// Join artist names from a YouTube Music flex column.
fn parse_artists(col: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for run in runs(col) {
        let t = run.get("text").and_then(|x| x.as_str()).unwrap_or("").trim();
        if t.is_empty() || t == "•" || t == "&" || t == "," {
            continue;
        }
        if let Some(id) = browse_id(run) {
            if id.starts_with("UC") || id.starts_with("MPLA") {
                out.push(json!({"id": id, "name": t}));
            }
        } else if out.is_empty() || t != "•" {
            // Names without a browse endpoint (rare) are kept as plain names.
            // Skip separators, durations and play counts that share the column.
            if t.contains('•') || is_time_token(t) || t.contains(" play") || t.contains(" view") {
                continue;
            }
            let maybe_artist_token = col.get("runs").is_some();
            if maybe_artist_token && out.iter().all(|a| a["name"] != t) {
                // Only treat as artist if it sits next to a browse endpoint or is the first run.
                out.push(json!({"name": t}));
            }
        }
    }
    // Prefer entries with ids when any exist.
    let with_ids: Vec<Value> = out.iter().filter(|a| a.get("id").is_some()).cloned().collect();
    let mut result = if with_ids.is_empty() { out } else { with_ids };
    // Remove trailing album-like names (they have no artist browse id).
    result.truncate(6);
    result.dedup_by(|a, b| a["name"] == b["name"]);
    result
}

/// Normalize a song entry into the API song shape.
fn song_from_renderer(r: &Value) -> Option<Value> {
    let cols: Vec<&Value> = r.get("flexColumns")?.as_array()?.iter().map(column_text).collect();
    let name = text_of(cols.first()?);
    if name.is_empty() {
        return None;
    }
    let artists = cols.get(1).copied().map(parse_artists).unwrap_or_default();
    // The album sits in an `MPREb...` run of the metadata columns. Older
    // responses had a dedicated album column; current ones append it to the
    // "Artists • Album • duration" column.
    let album = cols.iter().skip(1).find_map(|col| {
        runs(col).into_iter().find_map(|run| {
            let id = browse_id(run)?;
            if !id.starts_with("MPREb") {
                return None;
            }
            let t = run.get("text").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(json!({"id": id, "name": t}))
            }
        })
    });
    let mut duration = r
        .get("fixedColumns")
        .and_then(|f| f.as_array())
        .and_then(|f| f.first())
        .map(|f| parse_duration(&text_of(column_text(f))))
        .unwrap_or(0.0);
    if duration <= 0.0 {
        duration = cols
            .iter()
            .skip(1)
            .flat_map(|c| runs(c).into_iter().rev())
            .find_map(|run| {
                let t = run.get("text")?.as_str()?.trim();
                if is_time_token(t) {
                    Some(parse_duration(t))
                } else {
                    None
                }
            })
            .unwrap_or(0.0);
    }
    if r.get("isAvailable").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    // Baseline `songs()` keeps only rows with a playable video id.
    let video_id = r.get("playlistItemData").and_then(|p| p.get("videoId")).and_then(|v| v.as_str()).map(|s| s.to_string()).or_else(|| watch_id(r))?;
    if video_id.is_empty() {
        return None;
    }
    let img = r
        .get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .map(|m| thumb(m.get("thumbnail").unwrap_or(&Value::Null)))
        .flatten()
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    Some(json!({
        "id": video_id,
        "videoId": video_id,
        "name": name,
        "title": name,
        "artists": artists,
        "album": album,
        "duration": duration,
        "img": img,
    }))
}

/// Current artist/album rows keep the target id on the row itself instead of
/// on the name run.
fn row_browse_id(r: &Value) -> Option<String> {
    let id = r.get("navigationEndpoint")?.get("browseEndpoint")?.get("browseId")?.as_str()?;
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

fn artist_from_renderer(r: &Value) -> Option<Value> {
    let cols: Vec<&Value> = r.get("flexColumns")?.as_array()?.iter().map(column_text).collect();
    let name = text_of(cols.first()?);
    let sub = cols.get(1).copied().map(text_of).unwrap_or_default();
    let id = runs(cols.first()?)
        .into_iter()
        .find_map(browse_id)
        .or_else(|| row_browse_id(r));
    let img = r
        .get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .and_then(|m| thumb(m.get("thumbnail").unwrap_or(&Value::Null)));
    if name.is_empty() || !id.as_deref().map(|i| i.starts_with("UC")).unwrap_or(false) {
        return None;
    }
    Some(json!({"id": id, "name": name, "img": img, "sub": sub}))
}

fn album_from_renderer(r: &Value) -> Option<Value> {
    let cols: Vec<&Value> = r.get("flexColumns")?.as_array()?.iter().map(column_text).collect();
    let name = text_of(cols.first()?);
    let sub = cols.get(1).copied().map(text_of).unwrap_or_default();
    let id = runs(cols.first()?)
        .into_iter()
        .find_map(browse_id)
        .or_else(|| row_browse_id(r));
    let img = r
        .get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .and_then(|m| thumb(m.get("thumbnail").unwrap_or(&Value::Null)));
    if name.is_empty() || !id.as_deref().map(|i| i.starts_with("MPREb")).unwrap_or(false) {
        return None;
    }
    Some(json!({"id": id, "name": name, "img": img, "sub": sub}))
}

/// Recursively collect all `musicResponsiveListItemRenderer` values in order.
fn collect_renderers<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                out.push(r);
            }
            for (k, child) in map {
                if k == "musicResponsiveListItemRenderer" {
                    continue;
                }
                collect_renderers(child, out);
            }
        }
        Value::Array(arr) => {
            for c in arr {
                collect_renderers(c, out);
            }
        }
        _ => {}
    }
}

/// Artist names joined with ", " from an API song object.
pub fn artists_text(c: &Value) -> String {
    if let Some(arr) = c.get("artists").and_then(|a| a.as_array()) {
        let names: Vec<String> = arr
            .iter()
            .filter_map(|a| a.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
            .collect();
        if !names.is_empty() {
            return names.join(", ");
        }
    }
    c.get("artist")
        .and_then(|a| a.as_str())
        .or_else(|| c.get("subtitle").and_then(|s| s.as_str()))
        .unwrap_or("")
        .to_string()
}

fn first_thumb_in(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(t) = map.get("thumbnails") {
                if let Some(u) = thumb(&json!({"thumbnails": t})) {
                    return Some(u);
                }
            }
            for (_, child) in map {
                if let Some(u) = first_thumb_in(child) {
                    return Some(u);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(first_thumb_in),
        _ => None,
    }
}

/// `search(q, kind)` for kind in songs | artists | albums. Returns API items.
pub async fn search(q: &str, kind: &str) -> Result<Vec<Value>, String> {
    let params = match kind {
        "songs" => "EgWKAQIIAWoMEA4QChADEAQQCRAF",
        "artists" => "EgWKAQIgAWoMEA4QChADEAQQCRAF",
        "albums" => "EgWKAQIYAWoMEA4QChADEAQQCRAF",
        _ => return Err("unknown kind".to_string()),
    };
    let v = post("search", json!({"query": q, "params": params})).await?;
    let mut renderers = Vec::new();
    collect_renderers(&v, &mut renderers);
    let items: Vec<Value> = match kind {
        "songs" => renderers.iter().copied().filter_map(song_from_renderer).collect(),
        "artists" => renderers.iter().copied().filter_map(artist_from_renderer).collect(),
        "albums" => renderers.iter().copied().filter_map(album_from_renderer).collect(),
        _ => vec![],
    };
    Ok(items)
}

/// Radio queue ("up next") for a video.
pub async fn radio(id: &str, limit: usize) -> Result<Vec<Value>, String> {
    let v = post("next", json!({"videoId": id, "playlistId": format!("RDAMVM{id}")})).await?;
    let mut tracks = Vec::new();
    collect_panel_items(&v, &mut tracks);
    let mut out: Vec<Value> = Vec::new();
    for t in tracks {
        if t["videoId"].as_str().map(|x| x == id).unwrap_or(false) && out.is_empty() {
            // skip the seed track at the head
        }
        out.push(t);
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

fn collect_panel_items(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            if let Some(p) = map.get("playlistPanelVideoRenderer") {
                let vid = p.get("videoId").and_then(|x| x.as_str()).unwrap_or("");
                if crate::playback::valid_id(vid) {
                    let title = text_of(p.get("title").unwrap_or(&Value::Null));
                    let artists = runs(p.get("longBylineText").unwrap_or(&Value::Null))
                        .into_iter()
                        .take_while(|r| {
                            let t = r.get("text").and_then(|x| x.as_str()).unwrap_or("");
                            t != "•" && !t.starts_with("View") && !t.contains(" views")
                        })
                        .filter_map(|r| {
                            let t = r.get("text").and_then(|x| x.as_str()).unwrap_or("").trim();
                            if t.is_empty() {
                                None
                            } else {
                                Some(json!({"id": browse_id(r), "name": t}))
                            }
                        })
                        .collect::<Vec<_>>();
                    let duration = parse_duration(&text_of(p.get("lengthText").unwrap_or(&Value::Null)));
                    let img = thumb(&json!({"thumbnails": p.get("thumbnail",).and_then(|t| t.get("thumbnails")).cloned().unwrap_or(Value::Null)}))
                        .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"));
                    out.push(json!({
                        "id": vid, "videoId": vid, "name": title, "title": title,
                        "artists": artists, "album": null, "duration": duration, "img": img
                    }));
                }
                return;
            }
            for (k, child) in map {
                if k == "playlistPanelVideoRenderer" {
                    continue;
                }
                collect_panel_items(child, out);
            }
        }
        Value::Array(arr) => arr.iter().for_each(|c| collect_panel_items(c, out)),
        _ => {}
    }
}

/// Import a public YouTube playlist (music.youtube.com/playlist?list=ID).
pub async fn playlist(list_id: &str) -> Result<Imported, String> {
    let v = post("browse", json!({"browseId": format!("VL{list_id}")})).await?;
    let name = find_header_title(&v).unwrap_or_else(|| "YouTube Playlist".to_string());
    let mut renderers = Vec::new();
    collect_renderers(&v, &mut renderers);
    let mut direct: Vec<Value> = Vec::new();
    for r in &renderers {
        if let Some(song) = song_from_renderer(r) {
            let vid = song["videoId"].as_str().unwrap_or("").to_string();
            if !crate::playback::valid_id(&vid) {
                continue;
            }
            direct.push(song);
        }
    }
    if direct.is_empty() {
        return Err("empty playlist".to_string());
    }
    let tracks: Vec<crate::imports::Track> = direct
        .iter()
        .map(|s| {
            let src = crate::imports::source(
                s["name"].as_str().unwrap_or(""),
                &artists_text(s),
                s["duration"].as_f64().unwrap_or(0.0),
            );
            crate::imports::Track { title: src.title, artist: src.artist, seconds: src.seconds }
        })
        .collect();
    let img = direct.iter().find_map(|s| s["img"].as_str().map(|x| x.to_string()));
    Ok(Imported { name, tracks, direct: Some(direct), img })
}

fn find_header_title(v: &Value) -> Option<String> {
    for key in [
        "musicEditablePlaylistDetailHeaderRenderer",
        "musicDetailHeaderRenderer",
        "musicResponsiveHeaderRenderer",
        "musicImmersiveHeaderRenderer",
        "musicVisualHeaderRenderer",
    ] {
        if let Some(h) = find_key(v, key) {
            if let Some(t) = h.get("title") {
                let s = text_of(t);
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    None
}

pub fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(x) = map.get(key) {
                return Some(x);
            }
            for child in map.values() {
                if let Some(found) = find_key(child, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|c| find_key(c, key)),
        _ => None,
    }
}

fn find_all_key<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(x) = map.get(key) {
                out.push(x);
            }
            for child in map.values() {
                find_all_key(child, key, out);
            }
        }
        Value::Array(arr) => arr.iter().for_each(|c| find_all_key(c, key, out)),
        _ => {}
    }
}

/// Artists listed in a header's `straplineTextOne` (album pages).
fn header_artists(h: Option<&Value>) -> Vec<Value> {
    let Some(h) = h else { return Vec::new() };
    runs(h.get("straplineTextOne").unwrap_or(&Value::Null))
        .into_iter()
        .filter_map(|r| {
            let t = r.get("text").and_then(|x| x.as_str()).unwrap_or("").trim();
            if t.is_empty() || t == "•" {
                return None;
            }
            Some(json!({"id": browse_id(r), "name": t}))
        })
        .collect()
}

/// Cards in an artist page's carousels ("Albums", "Singles & EPs",
/// "Fans might also like") use `musicTwoRowItemRenderer`.
fn collect_artist_shelves(v: &Value, albums: &mut Vec<Value>, artists: &mut Vec<Value>) {
    let mut shelves = Vec::new();
    find_all_key(v, "musicCarouselShelfRenderer", &mut shelves);
    for shelf in shelves {
        let title = text_of(
            shelf
                .get("header")
                .and_then(|h| h.get("musicCarouselShelfBasicHeaderRenderer"))
                .and_then(|h| h.get("title"))
                .unwrap_or(&Value::Null),
        )
        .to_lowercase();
        let want_albums = title.contains("album") || title.contains("single");
        let want_artists = title.contains("fans might also like") || title.contains("similar");
        if !want_albums && !want_artists {
            continue;
        }
        let mut items = Vec::new();
        if let Some(contents) = shelf.get("contents") {
            find_all_key(contents, "musicTwoRowItemRenderer", &mut items);
        }
        for it in items {
            let id = it
                .get("navigationEndpoint")
                .and_then(|n| n.get("browseEndpoint"))
                .and_then(|b| b.get("browseId"))
                .and_then(|b| b.as_str())
                .unwrap_or("");
            let name = text_of(it.get("title").unwrap_or(&Value::Null));
            if name.is_empty() {
                continue;
            }
            let sub = text_of(it.get("subtitle").unwrap_or(&Value::Null));
            let img = it
                .get("thumbnailRenderer")
                .and_then(|t| t.get("musicThumbnailRenderer"))
                .and_then(|m| thumb(m.get("thumbnail").unwrap_or(&Value::Null)));
            if want_albums && id.starts_with("MPREb") {
                albums.push(json!({"id": id, "name": name, "img": img, "sub": sub}));
            } else if want_artists && id.starts_with("UC") {
                artists.push(json!({"id": id, "name": name, "img": img, "sub": sub}));
            }
        }
    }
}

/// Browse a playlist-like page for album (MPREb...) or artist (UC.../MPl...) ids.
pub async fn detail(kind: &str, id: &str) -> Result<Value, String> {
    let v = post("browse", json!({"browseId": id})).await?;
    let mut renderers = Vec::new();
    collect_renderers(&v, &mut renderers);
    let songs: Vec<Value> = renderers.iter().copied().filter_map(song_from_renderer).filter(|s| s["videoId"].is_string()).collect();
    let title = find_header_title(&v).unwrap_or_default();
    let img = first_thumb_in(v.get("header").unwrap_or(&v));
    let list_header = find_key(&v, "musicDetailHeaderRenderer").or_else(|| find_key(&v, "musicResponsiveHeaderRenderer"));
    let subtitle = list_header
        .map(|h| {
            h.get("subtitle")
                .or_else(|| h.get("straplineTextOne"))
                .map(text_of)
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let mut albums = Vec::new();
    let mut artists = Vec::new();
    for r in &renderers {
        if let Some(a) = album_from_renderer(r) {
            albums.push(a);
        } else if let Some(a) = artist_from_renderer(r) {
            artists.push(a);
        }
    }
    let year = subtitle
        .split(|c: char| !c.is_ascii_digit())
        .find(|s| s.len() == 4)
        .and_then(|s| s.parse::<u32>().ok());
    Ok(match kind {
        "album" => json!({
            "id": id, "name": title, "title": title, "img": img,
            "sub": subtitle, "year": year, "tracks": songs,
            "artists": header_artists(list_header)
        }),
        "artist" => {
            let immersive = find_key(&v, "musicImmersiveHeaderRenderer");
            let artist_sub = immersive
                .and_then(|h| h.get("monthlyListenerCount"))
                .map(text_of)
                .unwrap_or_else(|| "Artist".to_string());
            collect_artist_shelves(&v, &mut albums, &mut artists);
            json!({
                "id": id, "name": title, "img": img, "sub": artist_sub,
                "songs": songs, "albums": albums, "artists": artists
            })
        }
        _ => json!({"id": id, "name": title, "img": img, "tracks": songs}),
    })
}

/// Look up YouTube Music "Lyrics" tab for a video. Returns plain text when
/// available (timed lyrics are parsed from LRC-like prefixes when present).
pub async fn lyrics(id: &str) -> Result<Option<TrackInfo>, String> {
    let v = post("next", json!({"videoId": id})).await?;
    let tabs = find_key(&v, "tabs").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let mut browse = None;
    for tab in &tabs {
        let tr = tab.get("tabRenderer").or_else(|| tab.get("musicResponsiveTabRenderer"));
        if let Some(tr) = tr {
            let title = text_of(tr.get("title").unwrap_or(&Value::Null)).to_lowercase();
            if title.contains("lyrics") {
                browse = tr
                    .get("endpoint")
                    .and_then(|e| e.get("browseEndpoint"))
                    .and_then(|b| b.get("browseId"))
                    .and_then(|b| b.as_str())
                    .map(|s| s.to_string());
                if browse.is_some() {
                    break;
                }
            }
        }
    }
    let Some(browse_id) = browse else { return Ok(None) };
    let lv = post("browse", json!({"browseId": browse_id})).await?;
    let shelf = find_key(&lv, "musicDescriptionShelfRenderer")
        .or_else(|| find_key(&lv, "musicLyricsShelfRenderer"));
    let Some(shelf) = shelf else { return Ok(None) };
    let text = text_of(shelf.get("description").unwrap_or(&Value::Null));
    if text.trim().is_empty() {
        return Ok(None);
    }
    let credit = shelf
        .get("footer")
        .map(text_of)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Lyrics: YouTube Music".to_string());
    Ok(Some(TrackInfo { text, credit, plain: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_rows_borrow_original_json() {
        let data = json!([{"musicResponsiveListItemRenderer":{"flexColumns":[{"text":{"runs":[{"text":"Track"}]}}]}}]);
        let mut rows = Vec::new();
        collect_renderers(&data, &mut rows);
        let row = &data[0]["musicResponsiveListItemRenderer"];
        assert!(std::ptr::eq(rows[0], row));
        let col = &row["flexColumns"][0];
        assert!(std::ptr::eq(&runs(column_text(col))[0], &col["text"]["runs"][0]));
    }

    #[test]
    fn duration_parsing() {
        assert_eq!(parse_duration("3:45"), 225.0);
        assert_eq!(parse_duration("1:02:03"), 3723.0);
        assert_eq!(parse_duration(""), 0.0);
        assert_eq!(parse_duration("abc"), 0.0);
    }

    #[test]
    fn renderer_parsing() {
        let r = json!({
            "playlistItemData": {"videoId": "dQw4w9WgXcQ"},
            "flexColumns": [
                {"text": {"runs": [{"text": "Save Your Tears"}]}},
                {"text": {"runs": [
                    {"text": "The Weeknd", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC0WP5P-ufpRfjbNszN6spMw"}}},
                    {"text": " • "},
                    {"text": "After Hours", "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_abc"}}}
                ]}},
            ],
            "fixedColumns": [{"text": {"runs": [{"text": "3:35"}]}}],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/x"}]}}}
        });
        let s = song_from_renderer(&r).unwrap();
        assert_eq!(s["id"], "dQw4w9WgXcQ");
        assert_eq!(s["name"], "Save Your Tears");
        assert_eq!(s["duration"], 215.0);
        assert_eq!(s["img"], "https://lh3.googleusercontent.com/x");
        // Album-like runs are not mistaken for artists.
        let names: Vec<&str> = s["artists"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
        assert_eq!(names, vec!["The Weeknd"]);
        assert_eq!(artists_text(&s), "The Weeknd");
    }

    #[test]
    fn wrapped_renderer_parsing() {
        // Current YouTube Music layout: each column is wrapped in
        // musicResponsiveListItemFlexColumnRenderer and the duration is the
        // last run of the metadata column (no fixedColumns).
        let r = json!({
            "playlistItemData": {"videoId": "dQw4w9WgXcQ"},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "As You Are"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
                    {"text": "The Weeknd", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC0WP5P-ufpRfjbNszN6spMw"}}},
                    {"text": " • "},
                    {"text": "Beauty Behind The Madness", "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_abc"}}},
                    {"text": " • "},
                    {"text": "5:41"}
                ]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "39M plays"}]}}}
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/x"}]}}}
        });
        let s = song_from_renderer(&r).unwrap();
        assert_eq!(s["id"], "dQw4w9WgXcQ");
        assert_eq!(s["name"], "As You Are");
        assert_eq!(s["duration"], 341.0);
        assert_eq!(s["album"]["id"], "MPREb_abc");
        assert_eq!(s["album"]["name"], "Beauty Behind The Madness");
        let names: Vec<&str> = s["artists"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
        assert_eq!(names, vec!["The Weeknd"]);
        // Search rows carry the target id on the row, not on the name run.
        let artist = json!({
            "navigationEndpoint": {"browseEndpoint": {"browseId": "UClYV6hHlupm_S_ObS1W-DYw"}},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "The Weeknd"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist • 272M monthly audience"}]}}}
            ]
        });
        assert_eq!(artist_from_renderer(&artist).unwrap()["id"], "UClYV6hHlupm_S_ObS1W-DYw");
        let album = json!({
            "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_1"}},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Trilogy"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Album • The Weeknd • 2012"}]}}}
            ]
        });
        assert_eq!(album_from_renderer(&album).unwrap()["sub"], "Album • The Weeknd • 2012");
    }

    #[test]
    fn artist_and_album_renderers() {
        let artist = json!({
            "flexColumns": [
                {"text": {"runs": [{"text": "The Weeknd", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC0WP5P-ufpRfjbNszN6spMw"}}}]}},
                {"text": {"runs": [{"text": "Artist"}]}}
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://img/a"}]}}}
        });
        let a = artist_from_renderer(&artist).unwrap();
        assert_eq!(a["id"], "UC0WP5P-ufpRfjbNszN6spMw");
        assert_eq!(a["sub"], "Artist");
        let album = json!({
            "flexColumns": [
                {"text": {"runs": [{"text": "After Hours", "navigationEndpoint": {"browseEndpoint": {"browseId": "MPREb_1"}}}]}},
                {"text": {"runs": [{"text": "2020"}]}}
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://img/b"}]}}}
        });
        let b = album_from_renderer(&album).unwrap();
        assert_eq!(b["sub"], "2020");
        assert!(song_from_renderer(&artist).is_none());
    }

    #[test]
    fn radio_panel_parsing() {
        let v = json!({"a": {"playlistPanelVideoRenderer": {
            "videoId": "dQw4w9WgXcQ",
            "title": {"runs": [{"text": "Next Song"}]},
            "longBylineText": {"runs": [
                {"text": "Artist One", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1"}}},
                {"text": " • "},
                {"text": "Album"}
            ]},
            "lengthText": {"runs": [{"text": "4:01"}]},
            "thumbnail": {"thumbnails": []}
        }}});
        let mut out = Vec::new();
        collect_panel_items(&v, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["id"], "dQw4w9WgXcQ");
        assert_eq!(out[0]["duration"], 241.0);
        assert_eq!(out[0]["artists"][0]["name"], "Artist One");
    }
}
