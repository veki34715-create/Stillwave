//! Audio source: resolves a video id to a direct audio URL with the bundled
//! yt-dlp sidecar and streams it to disk with Range resume.

use crate::playback::{DownloadFn, DownloadJob, ResolveFn, Resolved};
use futures_util::future::BoxFuture;
use futures_util::StreamExt;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn ytdlp_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STILLWAVE_YTDLP") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["yt-dlp.exe", "yt-dlp", "binaries/yt-dlp.exe"] {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    Some(PathBuf::from(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }))
}

fn command(program: &PathBuf) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(program);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

async fn run_json(url: &str, args: &[&str], timeout: Duration) -> Result<Value, String> {
    let program = ytdlp_path().ok_or_else(|| "yt-dlp unavailable".to_string())?;
    let mut cmd = command(&program);
    cmd.args(args).arg(url);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    let fut = cmd.output();
    let out = match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(format!("yt-dlp failed to start: {e}")),
        Err(_) => return Err("yt-dlp timed out".to_string()),
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("yt-dlp failed: {}", err.lines().last().unwrap_or("")));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("yt-dlp output: {e}"))
}

fn headers_from(v: &Value) -> Vec<(String, String)> {
    v.get("http_headers")
        .and_then(|h| h.as_object())
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}

/// Resolve a YouTube Music video id to a direct audio stream URL.
pub async fn resolve_video(id: &str) -> Result<Resolved, String> {
    let url = format!("https://music.youtube.com/watch?v={id}");
    let args = [
        "--ignore-config",
        "-J",
        "--no-warnings",
        "--no-playlist",
        "--skip-download",
        "--socket-timeout",
        "12",
        "--retries",
        "2",
        "--extractor-retries",
        "1",
        "--js-runtimes",
        "node",
        "--extractor-args",
        "youtube:skip=hls,dash,translated_subs",
        "-f",
        "ba[ext=webm][protocol=https]/ba[ext=m4a][protocol=https]",
    ];
    let v = run_json(&url, &args, Duration::from_secs(14)).await?;
    let direct = v.get("url").and_then(|u| u.as_str()).ok_or_else(|| "No audio".to_string())?;
    let filesize = v
        .get("filesize")
        .and_then(|x| x.as_u64());
    // The provider sets a separate not-before time for the selected format.
    // Upload and publication dates are unrelated to stream readiness.
    let available_at = v.get("available_at").and_then(Value::as_u64);
    Ok(Resolved {
        url: direct.to_string(),
        filesize,
        headers: headers_from(&v),
        available_at,
    })
}

pub fn default_resolve() -> ResolveFn {
    std::sync::Arc::new(|id: String| -> BoxFuture<'static, Result<Resolved, String>> {
        Box::pin(async move { resolve_video(&id).await })
    })
}

/// Stream the resolved URL into `<path>.part`, resuming from the prefetched
/// prefix when present, and rename to `<path>` once complete.
pub fn default_download(client: reqwest::Client) -> DownloadFn {
    std::sync::Arc::new(move |job: DownloadJob| -> BoxFuture<'static, Result<(), String>> {
        let client = client.clone();
        Box::pin(async move { download_to_file(&client, job).await })
    })
}

async fn download_to_file(client: &reqwest::Client, job: DownloadJob) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = job.part.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut have: u64 = 0;
    if let Some(seed) = &job.seed {
        std::fs::write(&job.part, seed).map_err(|e| e.to_string())?;
        have = seed.len() as u64;
    } else {
        std::fs::write(&job.part, b"").map_err(|e| e.to_string())?;
    }
    let mut req = client.get(&job.url);
    for (k, v) in &job.headers {
        if k.eq_ignore_ascii_case("range") {
            continue;
        }
        req = req.header(k.as_str(), v.as_str());
    }
    if have > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let mut total = job.total;
    if have > 0 && status.as_u16() == 200 {
        // Server ignored the range: start again from zero.
        have = 0;
        std::fs::write(&job.part, b"").map_err(|e| e.to_string())?;
    } else if status.as_u16() == 206 {
        let range = resp.headers().get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("bytes "))
            .and_then(|v| v.split_once('/'))
            .ok_or("Missing audio range")?;
        let size = range.1.parse::<u64>().map_err(|_| "Invalid audio size")?;
        if size <= have || range.0 != format!("{have}-{}", size - 1) {
            return Err("Unexpected audio range".into());
        }
        total = Some(size);
    } else if status.as_u16() != 200 {
        return Err(format!("audio status {status}"));
    }
    if status.as_u16() == 200 || total.is_none() {
        if let Some(len) = resp.content_length() {
            total = Some(have + len);
        }
    }
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&job.part)
        .map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    // A trickle of bytes can keep the socket read timeout alive indefinitely.
    let window = Duration::from_secs(8);
    let mut deadline = tokio::time::Instant::now() + window;
    let mut checkpoint = have;
    while let Some(chunk) = tokio::time::timeout_at(deadline, stream.next()).await
        .map_err(|_| "Audio transfer timed out")? {

        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        have += chunk.len() as u64;
        if have - checkpoint >= crate::playback::READY_BYTES {
            checkpoint = have;
            deadline = tokio::time::Instant::now() + window;
            (job.progress)(have, total);
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let len = std::fs::metadata(&job.part).map(|m| m.len()).unwrap_or(0);
    if len == 0 {
        return Err("No audio".to_string());
    }
    if let Some(expected) = total {
        if len < expected {
            return Err("Incomplete audio".to_string());
        }
    }
    std::fs::rename(&job.part, &job.path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Fetch a public SoundCloud set as yt-dlp JSON shaped for `imports::soundcloud_set`.
pub async fn soundcloud_set(url: &str) -> Result<Value, String> {
    let args = ["-J", "--no-warnings", "--skip-download", "--socket-timeout", "12", "--flat-playlist"];
    let v = run_json(url, &args, Duration::from_secs(20)).await?;
    let entries = v.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let tracks: Vec<Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "title": e.get("title").and_then(|x| x.as_str()).unwrap_or(""),
                "user": {"username": e.get("uploader").and_then(|x| x.as_str()).or_else(|| e.get("channel").and_then(|x| x.as_str())).unwrap_or("")},
                "duration": e.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0) * 1000.0
            })
        })
        .collect();
    Ok(serde_json::json!({
        "title": v.get("title").and_then(|x| x.as_str()).unwrap_or(""),
        "tracks": tracks
    }))
}
