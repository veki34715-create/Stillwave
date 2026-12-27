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

const AUDIO_ARGS: &[&str] = &[
    "--ignore-config",
    "--print",
    "%(.{url,filesize,http_headers,available_at})j",
    "--no-warnings",
    "--no-playlist",
    "--skip-download",
    "--socket-timeout", "12",
    "--retries", "2",
    "--extractor-retries", "1",
    "--js-runtimes", "node",
    "--extractor-args", "youtube:skip=hls,dash,translated_subs",
    "-f", "ba[ext=webm][protocol=https]/ba[ext=m4a][protocol=https]",
];

use std::sync::Mutex;
use std::time::Instant;
use tokio::process::Child;

static READY: Mutex<Option<(Instant, Child)>> = Mutex::new(None);
const IDLE: Duration = Duration::from_secs(30);

/// Start at most one copy while the listener searches. No URL or network
/// request is supplied until a track actually needs a lookup.
pub fn prime_resolver() {
    if std::env::var_os("STILLWAVE_YTDLP").is_some() {
        return;
    }
    let mut slot = READY.lock().unwrap();
    if slot.is_some() {
        return;
    }
    let Some(program) = ytdlp_path() else { return };
    let Ok(child) = command(&program)
        .args(AUDIO_ARGS)
        .args(["--batch-file", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn() else { return };
    let stamp = Instant::now();
    *slot = Some((stamp, child));
    tokio::spawn(async move {
        tokio::time::sleep(IDLE).await;
        let idle = {
            let mut slot = READY.lock().unwrap();
            if slot.as_ref().is_some_and(|(time, _)| *time == stamp) {
                slot.take()
            } else {
                None
            }
        };
        if let Some((_, child)) = idle {
            // Closing stdin lets the bundled helper clean up its temporary files.
            let _ = tokio::time::timeout(Duration::from_secs(3), child.wait_with_output()).await;
        }
    });
}

async fn audio_json(url: &str) -> Result<Value, String> {
    use tokio::io::AsyncWriteExt;
    let prepared = READY.lock().unwrap().take();
    let timeout = Duration::from_secs(23);
    if let Some((_, mut child)) = prepared {
        if let Some(mut input) = child.stdin.take() {
            if input.write_all(format!("{url}\n").as_bytes()).await.is_ok() {
                drop(input);
                let out = tokio::time::timeout(timeout, child.wait_with_output()).await
                    .map_err(|_| "yt-dlp timed out")?
                    .map_err(|_| "yt-dlp worker exited")?;
                if out.status.success() {
                    return serde_json::from_slice(&out.stdout)
                        .map_err(|_| "yt-dlp invalid output".to_string());
                }
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(format!("yt-dlp failed: {}", err.lines().last().unwrap_or("")));
            }
        }
    }
    run_json(url, AUDIO_ARGS, timeout).await
}

/// Resolve a YouTube Music video id to a direct audio stream URL.
pub async fn resolve_video(id: &str) -> Result<Resolved, String> {
    if !crate::playback::valid_id(id) {
        return Err("Invalid video id".into());
    }
    let url = format!("https://music.youtube.com/watch?v={id}");
    let v = audio_json(&url).await?;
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

fn audio_range(value: &str, start: u64) -> Result<(u64, u64), String> {
    let (span, size) = value.trim().strip_prefix("bytes ")
        .and_then(|v| v.split_once('/')).ok_or("Missing audio range")?;
    let (first, last) = span.split_once('-').ok_or("Missing audio offset")?;
    let parse = |s: &str| s.parse::<u64>().map_err(|_| "Invalid audio range");
    let (first, last, size) = (parse(first)?, parse(last)?, parse(size)?);
    if first != start || last < first || last >= size {
        return Err("Unexpected audio range".into());
    }
    Ok((last + 1, size))
}

// If Range was ignored, compare the replay with the bytes already delivered
// before accepting the tail. Never truncate an active player's file.
async fn append_response(
    response: reqwest::Response,
    job: &DownloadJob,
    start: u64,
    have: &mut u64,
    total: Option<u64>,
    end: Option<u64>,
) -> Result<(), String> {
    use std::io::{Read, Write};
    let mut pos = start;
    let mut compare = if pos < *have {
        Some(std::fs::File::open(&job.part).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let mut file = std::fs::OpenOptions::new().append(true).open(&job.part)
        .map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();
    let window = Duration::from_secs(8);
    let mut deadline = tokio::time::Instant::now() + window;
    let mut checkpoint = pos;
    while let Some(chunk) = tokio::time::timeout_at(deadline, stream.next()).await
        .map_err(|_| "Audio transfer timed out")? {
        let chunk = chunk.map_err(|_| "Audio transfer interrupted")?;
        if end.is_some_and(|limit| pos + chunk.len() as u64 > limit) {
            return Err("Audio beyond range".into());
        }
        let skip = (*have - pos).min(chunk.len() as u64) as usize;
        if let Some(reader) = compare.as_mut() {
            let mut old = vec![0; skip];
            reader.read_exact(&mut old).map_err(|e| e.to_string())?;
            if old != chunk[..skip] {
                return Err("Audio changed on resume".into());
            }
            if pos + skip as u64 == *have {
                compare = None;
            }
        }
        file.write_all(&chunk[skip..]).map_err(|e| e.to_string())?;
        *have += (chunk.len() - skip) as u64;
        pos += chunk.len() as u64;
        if pos - checkpoint >= crate::playback::READY_BYTES {
            checkpoint = pos;
            deadline = tokio::time::Instant::now() + window;
            (job.progress)(*have, total);
        }
    }
    if end.is_some_and(|limit| limit != pos) || pos < *have {
        return Err("Audio transfer interrupted".into());
    }
    Ok(())
}

async fn download_to_file(client: &reqwest::Client, job: DownloadJob) -> Result<(), String> {
    if let Some(parent) = job.part.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let seed = job.seed.as_deref().unwrap_or_default();
    let mut have = seed.len() as u64;
    let mut total = job.total;
    std::fs::write(&job.part, seed).map_err(|e| e.to_string())?;
    // Only the validated initial range for this exact resolved URL is supplied
    // as a seed. Let the player read it during the next network round trip.
    if have > 0 && total.is_some_and(|size| have < size) {
        (job.progress)(have, total);
    }
    let mut retries = 0;
    let mut full = false;
    let mut requests = 0;
    loop {
        requests += 1;
        if requests > 128 {
            return Err("Too many partial responses".into());
        }
        let offset = if full { 0 } else { have };
        let mut req = client.get(&job.url);
        for (k, v) in &job.headers {
            if !k.eq_ignore_ascii_case("range") {
                req = req.header(k.as_str(), v.as_str());
            }
        }
        // Request the same short opening on a cold click as on a warmup.
        // Continue in larger blocks so the decoder gets ahead of playback.
        let ranged = !full;
        if ranged {
            let block = if offset < crate::playback::READY_BYTES {
                crate::playback::PREFIX_SIZE as u64
            } else {
                2 * 1024 * 1024
            };
            let end = offset.saturating_add(block).min(total.unwrap_or(u64::MAX));
            if end <= offset {
                return Err("Invalid audio length".into());
            }
            req = req.header(reqwest::header::RANGE, format!("bytes={offset}-{}", end - 1));
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(_) if have > 0 && retries < 2 => {
                retries += 1;
                continue;
            }
            Err(_) => return Err("Audio connection failed".into()),
        };
        let status = resp.status();
        let (start, end, size) = match status.as_u16() {
            200 => (0, resp.content_length().or(total), resp.content_length().or(total)),
            206 => {
                let value = resp.headers().get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok()).unwrap_or_default();
                let (end, size) = audio_range(value, offset)?;
                (offset, Some(end), Some(size))
            }
            416 if ranged => {
                full = true;
                continue;
            }
            500..=599 if have > 0 && retries < 2 => {
                retries += 1;
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
            _ => return Err(format!("audio status {status}")),
        };
        if have > 0 && total.is_some() && size != total {
            return Err("Audio size changed on resume".into());
        }
        total = size;
        let before = have;
        match append_response(resp, &job, start, &mut have, total, end).await {
            Err(e) if have > 0 && retries < 2 && e.starts_with("Audio transfer") => {
                retries += 1;
                continue;
            }
            Err(e) => return Err(e),
            Ok(()) => {}
        }
        if have == 0 || have == before {
            return Err("No audio progress".into());
        }
        if total.is_none_or(|size| have == size) {
            break;
        }
        (job.progress)(have, total);
    }
    std::fs::rename(&job.part, &job.path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn bounded_ranges_require_matching_offsets() {
        assert_eq!(audio_range("bytes 5-7/20", 5).unwrap(), (8, 20));
        for invalid in ["bytes 6-7/20", "bytes 5-4/20", "bytes 5-20/20", "bytes */20"] {
            assert!(audio_range(invalid, 5).is_err());
        }
    }

    #[tokio::test]
    async fn ignored_range_must_match_the_opening_before_append() {
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for body in ["other", "audio"] {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0; 2048];
                sock.read(&mut buf).await.unwrap();
                let response = format!("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n{body}");
                sock.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(3)).build().unwrap();
        let path = dir.path().join("song");
        let job = || DownloadJob {
            id: "test".into(), path: path.clone(), part: path.with_extension("part"),
            url: url.clone(), headers: vec![], seed: Some(bytes::Bytes::from_static(b"au")),
            total: Some(5), progress: Arc::new(|_, _| {}),
        };
        assert!(download_to_file(&client, job()).await.is_err());
        assert!(!path.exists());
        download_to_file(&client, job()).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"audio");
    }

    #[tokio::test]
    async fn initial_bytes_play_before_tail_and_resume_after_interruption() {
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio", listener.local_addr().unwrap());
        let path = dir.path().join("song");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let job = DownloadJob {
            id: "test".into(), path: path.clone(), part: path.with_extension("part"),
            url, headers: vec![], seed: Some(bytes::Bytes::from_static(b"abc")),
            total: Some(12), progress: Arc::new(move |n, _| { let _ = tx.send(n); }),
        };
        let task = tokio::spawn(async move {
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            download_to_file(&client, job).await
        });
        tokio::time::timeout(Duration::from_secs(5), async {
            assert_eq!(rx.recv().await, Some(3));
            assert_eq!(std::fs::read(path.with_extension("part")).unwrap(), b"abc");
            for (offset, last, body) in [(3, 11, "def"), (6, 8, "ghi"), (9, 11, "jkl")] {
                let (mut sock, _) = listener.accept().await.unwrap();
                let mut buf = [0; 2048];
                let n = sock.read(&mut buf).await.unwrap();
                assert!(String::from_utf8_lossy(&buf[..n]).to_lowercase()
                    .contains(&format!("range: bytes={offset}-")));
                let len = last + 1 - offset;
                let reply = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {offset}-{last}/12\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}");
                sock.write_all(reply.as_bytes()).await.unwrap();
            }
            task.await.unwrap().unwrap();
        }).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"abcdefghijkl");
    }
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
