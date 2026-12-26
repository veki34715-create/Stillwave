//! Independent lyric sources (port of providers.py). Errors return `None` so
//! callers answer `{}` like the Python service.

use base64::Engine;
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct TrackInfo {
    pub text: String,
    pub credit: String,
    pub plain: bool,
}

pub fn http() -> &'static reqwest::Client {
    static C: Lazy<reqwest::Client> = Lazy::new(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(7))
            .connect_timeout(Duration::from_secs(3))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new())
    });
    &C
}

async fn get_json(url: &str, params: &[(&str, String)]) -> Result<Value, String> {
    let mut r = http().get(url).query(params).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(format!("status {}", r.status()));
    }
    const LIMIT: usize = 2_000_000;
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(|e| e.to_string())? {
        if chunk.len() > LIMIT - bytes.len() {
            return Err("Oversized response".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

pub fn normalize(value: &str) -> String {
    value.chars().flat_map(|c| c.to_lowercase()).filter(|c| c.is_alphanumeric()).collect()
}

/// Provider match: duration within 4 s, same normalized title, artist listed.
pub fn matches(song: &str, artists: &[String], ms: f64, title: &str, name: &str, duration: f64) -> bool {
    (ms / 1000.0 - duration).abs() < 4.0
        && normalize(song) == normalize(title)
        && artists.iter().any(|a| normalize(a) == normalize(name))
}

fn split_singers(s: &str) -> Vec<String> {
    static RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"、| & |,").unwrap());
    RE.split(s).map(|x| x.to_string()).collect()
}

/// Parse KuGou/NetEase word-level YRC into `{at, end, text, words}` rows.
pub fn yrc(text: &str) -> Vec<Value> {
    static LINE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\[(\d+),(\d+)\]").unwrap());
    static WORDS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\((\d+),(\d+),\d+\)([^()]*)").unwrap());
    let mut rows = Vec::new();
    for line in text.lines() {
        let Some(m) = LINE.captures(line) else { continue };
        let start: f64 = m[1].parse::<f64>().unwrap_or(0.0);
        let span: f64 = m[2].parse::<f64>().unwrap_or(0.0);
        let mut words = Vec::new();
        for w in WORDS.captures_iter(line) {
            let word = w[3].trim();
            if word.is_empty() {
                continue;
            }
            let at: f64 = w[1].parse::<f64>().unwrap_or(0.0);
            let wspan: f64 = w[2].parse::<f64>().unwrap_or(0.0);
            words.push(json!({"at": at / 1000.0, "end": (at + wspan) / 1000.0, "text": word}));
        }
        if words.is_empty() {
            continue;
        }
        let joined = words
            .iter()
            .filter_map(|w| w["text"].as_str())
            .collect::<Vec<_>>()
            .join(" ");
        rows.push(json!({
            "at": start / 1000.0,
            "end": (start + span) / 1000.0,
            "text": joined,
            "words": words
        }));
    }
    rows
}

async fn better(source: &str, title: &str, name: &str, duration: u64, album: &str) -> Result<Value, String> {
    let url = format!("https://api.betterlyrics.org/{source}/getLyrics");
    let v = get_json(
        &url,
        &[
            ("s", title.to_string()),
            ("a", name.to_string()),
            ("d", duration.to_string()),
            ("al", album.to_string()),
        ],
    )
    .await?;
    Ok(json!({"text": v.get("lyrics").cloned().unwrap_or(Value::Null)}))
}

async fn kugou(title: &str, name: &str, duration: u64, album: &str) -> Value {
    let host = "https://lyrics.kugou.com/";
    let attempt: Result<Option<Value>, String> = async {
        let data = get_json(
            &format!("{host}search"),
            &[
                ("ver", "1".into()),
                ("man", "yes".into()),
                ("client", "pc".into()),
                ("keyword", format!("{name} - {title}")),
                ("duration", (duration * 1000).to_string()),
            ],
        )
        .await?;
        for t in data.get("candidates").and_then(|c| c.as_array()).cloned().unwrap_or_default() {
            let song = t.get("song").and_then(|v| v.as_str()).unwrap_or("");
            let singer = t.get("singer").and_then(|v| v.as_str()).unwrap_or("");
            let ms = t.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if matches(song, &split_singers(singer), ms, title, name, duration as f64) {
                let id = t.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let key = t.get("accesskey").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let d = get_json(
                    &format!("{host}download"),
                    &[
                        ("ver", "1".into()),
                        ("client", "pc".into()),
                        ("id", id),
                        ("accesskey", key),
                        ("fmt", "lrc".into()),
                        ("charset", "utf8".into()),
                    ],
                )
                .await?;
                if let Some(content) = d.get("content").and_then(|c| c.as_str()) {
                    let raw = base64::engine::general_purpose::STANDARD
                        .decode(content)
                        .map_err(|e| e.to_string())?;
                    let text = String::from_utf8_lossy(&raw).trim_start_matches('\u{feff}').to_string();
                    return Ok(Some(json!({"text": text})));
                }
            }
        }
        Ok(None)
    }
    .await;
    if let Ok(Some(v)) = attempt {
        return v;
    }
    better("kugou", title, name, duration, album).await.unwrap_or(Value::Null)
}

async fn netease(title: &str, name: &str, duration: u64) -> Value {
    let host = "https://music.163.com/api/";
    let Ok(results) = get_json(
        &format!("{host}search/get"),
        &[
            ("s", format!("{name} {title}")),
            ("type", "1".into()),
            ("limit", "8".into()),
        ],
    )
    .await
    else {
        return Value::Null;
    };
    let songs = results
        .get("result")
        .and_then(|r| r.get("songs"))
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    for t in songs {
        let song = t.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let artists: Vec<String> = t
            .get("artists")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str()).map(|s| s.to_string())).collect())
            .unwrap_or_default();
        let ms = t.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if !matches(song, &artists, ms, title, name, duration as f64) {
            continue;
        }
        let id = t.get("id").map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        });
        let Some(id) = id else { continue };
        let Ok(data) = get_json(
            &format!("{host}song/lyric"),
            &[("id", id), ("lv", "-1".into()), ("kv", "-1".into()), ("tv", "-1".into()), ("yv", "-1".into())],
        )
        .await
        else {
            return Value::Null;
        };
        let y = data.get("yrc").and_then(|y| y.get("lyric")).and_then(|l| l.as_str()).unwrap_or("");
        let rows = yrc(y);
        let worded = rows
            .iter()
            .filter(|r| r.get("words").and_then(|w| w.as_array()).map(|w| w.len() > 1).unwrap_or(false))
            .count();
        if worded >= 3 {
            if let Some(lines) = data.get("yrc").and_then(|y| y.get("lyric")).and_then(|l| l.as_str()) {
                let _ = lines;
            }
            return json!({"lines": rows});
        }
        let lrc = data.get("lrc").and_then(|l| l.get("lyric")).cloned().unwrap_or(Value::Null);
        return json!({"text": lrc});
    }
    Value::Null
}

/// Dispatch a provider lookup. Returns the JSON body for `/api/provider/...`
/// or None (served as `{}`).
pub async fn lookup(
    provider: &str,
    video: &str,
    title: &str,
    name: &str,
    duration: u64,
    album: &str,
) -> Option<Value> {
    let out = match provider {
        "ttml" | "qq" => better(provider, title, name, duration, album).await,
        "kugou" => Ok(kugou(title, name, duration, album).await),
        "netease" => Ok(netease(title, name, duration).await),
        "youtube" => match crate::ytmusic::lyrics(video).await {
            Ok(Some(info)) => Ok(json!({"text": info.text, "credit": info.credit, "plain": info.plain})),
            Ok(None) => Ok(Value::Null),
            Err(e) => Err(e),
        },
        "ovh" => {
            let url = format!(
                "https://api.lyrics.ovh/v1/{}/{}",
                percent_encoding::utf8_percent_encode(name, percent_encoding::NON_ALPHANUMERIC),
                percent_encoding::utf8_percent_encode(title, percent_encoding::NON_ALPHANUMERIC)
            );
            get_json(&url, &[]).await.map(|v| json!({"text": v.get("lyrics").cloned().unwrap_or(Value::Null), "plain": true}))
        }
        _ => Err("unknown provider".to_string()),
    };
    match out {
        Ok(v) if !v.is_null() => Some(v),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yrc_parses_words_in_seconds() {
        let text = "[1000,3000](1000,500,0)Hello(1500,500,0) (2000,1500,0)world\n[4000,500](4000,500,0)!\nbad line\n";
        let rows = yrc(text);
        // Both timed lines parse (as in Stillwave/providers.py); "bad line" is skipped.
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["at"], 1.0);
        assert_eq!(rows[0]["end"], 4.0);
        assert_eq!(rows[0]["text"], "Hello world");
        assert_eq!(rows[0]["words"].as_array().unwrap().len(), 2);
        assert_eq!(rows[0]["words"][1]["at"], 2.0);
        assert_eq!(rows[0]["words"][1]["end"], 3.5);
        assert_eq!(rows[0]["words"][1]["text"], "world");
        assert_eq!(rows[1]["at"], 4.0);
        assert_eq!(rows[1]["end"], 4.5);
        assert_eq!(rows[1]["text"], "!");
    }

    #[test]
    fn match_rule_matches_python() {
        let artists = vec!["The Weeknd".to_string()];
        assert!(matches("Save Your Tears", &artists, 215_400.0, "Save Your Tears", "The Weeknd", 215.0));
        assert!(!matches("Save Your Tears", &artists, 230_000.0, "Save Your Tears", "The Weeknd", 215.0));
        assert!(!matches("Save Your Tears", &artists, 215_000.0, "Save Your Tears", "Ariana Grande", 215.0));
        assert!(!matches("Save Your Tears (Remix)", &artists, 215_000.0, "Save Your Tears", "The Weeknd", 215.0));
        assert!(matches("save your tears!", &artists, 215_000.0, "Save Your Tears", "the weeknd", 215.0));
    }

    #[test]
    fn split_singers_handles_separators() {
        assert_eq!(split_singers("A、B"), vec!["A", "B"]);
        assert_eq!(split_singers("A & B"), vec!["A", "B"]);
        assert_eq!(split_singers("A,B"), vec!["A", "B"]);
    }

    #[test]
    fn normalize_keeps_only_alphanumerics() {
        assert_eq!(normalize("Don't Stop! (Remix)"), "dontstopremix");
    }

    #[tokio::test]
    async fn unknown_provider_is_none() {
        assert!(lookup("bogus", "dQw4w9WgXcQ", "t", "a", 200, "").await.is_none());
    }
}
