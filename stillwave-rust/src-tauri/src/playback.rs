//! Progressive shared audio cache (port of playback.py).
//!
//! Audio streams to the player while it downloads: the first 192 KiB are
//! prefetched as a "prefix" and playback starts after ~12 KiB are on disk.

use bytes::Bytes;
use futures_util::future::BoxFuture;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::Notify;

pub const PREFIX_SIZE: usize = 192 * 1024;
pub const MAX_PENDING: usize = 30;
// URL metadata is cheap. Keep a separate, smaller budget for audio openings.
const MAX_PREFIXES: usize = 6;
pub const PENDING_TTL: Duration = Duration::from_secs(1200);
pub const READY_BYTES: u64 = 12288;
const CHUNK: usize = 131072;

pub fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub url: String,
    pub filesize: Option<u64>,
    pub headers: Vec<(String, String)>,
    pub available_at: Option<u64>,
}

impl Resolved {
    async fn wait_until_available(&self) -> Result<(), String> {
        let Some(at) = self.available_at else { return Ok(()) };
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default().as_secs();
        let wait = at.saturating_sub(now);
        // Keep a future release from occupying a worker past the UI deadline.
        if wait > 30 {
            return Err("Not yet available".into());
        }
        if wait > 0 {
            tokio::time::sleep(Duration::from_secs(wait)).await;
        }
        Ok(())
    }
}

pub type ResolveFn = Arc<dyn Fn(String) -> BoxFuture<'static, Result<Resolved, String>> + Send + Sync>;

pub struct DownloadJob {
    pub id: String,
    pub path: PathBuf,
    pub part: PathBuf,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub seed: Option<Bytes>,
    pub total: Option<u64>,
    pub progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync>,
}

pub type DownloadFn = Arc<dyn Fn(DownloadJob) -> BoxFuture<'static, Result<(), String>> + Send + Sync>;

pub struct PendingState {
    result: Mutex<Option<Result<Resolved, String>>>,
    notify: Notify,
}

struct Pending {
    stamp: Instant,
    state: Arc<PendingState>,
}

async fn await_pending(state: &PendingState) -> Result<Resolved, String> {
    loop {
        if let Some(r) = state.result.lock().unwrap().clone() {
            return r;
        }
        let notified = state.notify.notified();
        if let Some(r) = state.result.lock().unwrap().clone() {
            return r;
        }
        notified.await;
    }
}

pub struct Transfer {
    pub id: String,
    pub path: PathBuf,
    pub part: PathBuf,
    total: Mutex<Option<u64>>,
    received: AtomicU64,
    done: AtomicBool,
    failure: Mutex<Option<&'static str>>,
    notify: Notify,
    pending: Mutex<Option<Arc<PendingState>>>,
    prefix: Mutex<Option<Bytes>>,
    download: DownloadFn,
    resolve: ResolveFn,
}

impl Transfer {
    pub fn total(&self) -> Option<u64> {
        *self.total.lock().unwrap()
    }
    pub fn received(&self) -> u64 {
        self.received.load(Ordering::SeqCst)
    }
    pub fn failure(&self) -> Option<&'static str> {
        *self.failure.lock().unwrap()
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::SeqCst)
    }

    fn set_progress(&self, received: u64, total: Option<u64>) {
        if let Some(t) = total {
            *self.total.lock().unwrap() = Some(t);
        }
        self.received.store(received, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    /// Wait until playback can start: done, or at least one prefix slice on disk.
    pub async fn wait_ready(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if self.is_done() {
                return true;
            }
            let ready = self.total().is_some() && self.received() >= READY_BYTES;
            if ready {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return self.is_done();
            }
            let notified = self.notify.notified();
            if self.is_done() || (self.total().is_some() && self.received() >= READY_BYTES) {
                return true;
            }
            if tokio::time::timeout(left, notified).await.is_err() {
                return self.is_done();
            }
        }
    }

    async fn run(self: Arc<Self>) {
        let mut error: Option<String> = None;
        let mut pending = self.pending.lock().unwrap().take();
        let was_prefetched = pending.is_some();
        let prefix = self.prefix.lock().unwrap().take();
        for attempt in 0..2 {
            let resolved = if attempt == 0 {
                match pending.take() {
                    Some(state) => await_pending(&state).await,
                    None => (self.resolve)(self.id.clone()).await,
                }
            } else {
                (self.resolve)(self.id.clone()).await
            };
            let res = match resolved {
                Ok(r) => r,
                Err(e) => {
                    // A second cold start after a resolver timeout cannot fit
                    // into the player's startup budget.
                    let timed_out = e.contains("timed out");
                    error = Some(e);
                    if timed_out {
                        break;
                    }
                    continue;
                }
            };
            if let Err(e) = res.wait_until_available().await {
                error = Some(e);
                break;
            }
            // A prefix belongs to the first URL only. Never reuse it with a new source.
            let seed = if attempt == 0 { prefix.clone() } else { None };
            let me = Arc::clone(&self);
            let progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync> =
                Arc::new(move |received, total| me.set_progress(received, total));
            let job = DownloadJob {
                id: self.id.clone(),
                path: self.path.clone(),
                part: self.part.clone(),
                url: res.url.clone(),
                headers: res.headers.clone(),
                seed: seed.clone(),
                total: res.filesize,
                progress,
            };
            match (self.download)(job).await {
                Ok(()) => {
                    let ok = std::fs::metadata(&self.path)
                        .map(|m| m.len() > 0)
                        .unwrap_or(false);
                    if ok {
                        error = None;
                        break;
                    }
                    error = Some("No audio".to_string());
                }
                Err(e) => {
                    // A fresh denial is definitive. Only refresh a prefetched URL.
                    let denied = e.starts_with("audio status 403") || e.starts_with("audio status 429");
                    error = Some(e);
                    if denied && !was_prefetched {
                        break;
                    }
                    // Never switch sources once readers can see the first response.
                    if attempt == 1 || (self.total().is_some() && self.received() >= READY_BYTES) {
                        break;
                    }
                    self.received.store(0, Ordering::SeqCst);
                    *self.total.lock().unwrap() = None;
                }
            }
        }
        if error.is_none() {
            if let Ok(entries) = std::fs::read_dir(&self.cache_dir()) {
                let now = SystemTime::now();
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p == self.path || !matches!(p.extension().and_then(|s| s.to_str()), Some("webm" | "m4a")) {
                        continue;
                    }
                    let old = entry
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| now.duration_since(t).ok())
                        .map(|d| d.as_secs() > 30 * 86400)
                        .unwrap_or(false);
                    if old {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }
        if let Some(reason) = error {
            let code = if reason.contains("403") || reason.contains("Sign in") {
                "denied"
            } else if reason.contains("429") {
                "limited"
            } else if reason.contains("timed out") {
                "timeout"
            } else if reason.starts_with("yt-dlp") {
                "resolver"
            } else {
                "download"
            };
            *self.failure.lock().unwrap() = Some(code);
        }
        self.done.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    fn cache_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }

    /// Read stream for [start, end] inclusive. `end=None` streams to EOF.
    pub fn read_range(
        self: &Arc<Self>,
        start: u64,
        end: Option<u64>,
    ) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static {
        let remaining = end.map(|e| e.saturating_sub(start).saturating_add(1));
        let initial = (Arc::clone(self), start, remaining, None::<(PathBuf, std::fs::File)>);
        futures_util::stream::unfold(initial, |(t, pos, remaining, mut cached)| async move {
            if let Some(0) = remaining {
                return None;
            }
            // Wait until bytes at `pos` are available (done or received > pos).
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if t.is_done() || t.received() > pos {
                    break;
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return None;
                }
                let notified = t.notify.notified();
                if t.is_done() || t.received() > pos {
                    break;
                }
                if tokio::time::timeout(left, notified).await.is_err() {
                    return None;
                }
            }
            let want = match remaining {
                Some(rem) => (rem as usize).min(CHUNK),
                None => CHUNK,
            };
            if t.is_done() && t.failure().is_some() {
                let error = std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Audio interrupted");
                return Some((Err(error), (t, pos, Some(0), cached)));
            }
            let data = loop {
                let done = t.is_done();
                let file = if done { &t.path } else { &t.part };
                let bytes = read_at_cached(&mut cached, file, pos, want);
                if !bytes.is_empty() {
                    break bytes;
                }
                if done || Instant::now() >= deadline {
                    return None;
                }
                tokio::time::sleep(Duration::from_millis(15)).await;
            };
            let n = data.len() as u64;
            if n == 0 {
                return None;
            }
            let next_remaining = remaining.map(|r| r - n);
            Some((Ok(data), (t, pos + n, next_remaining, cached)))
        })
    }
}

fn read_at_in(file: &mut std::fs::File, pos: u64, want: usize) -> Bytes {
    use std::io::{Read, Seek, SeekFrom};
    if file.seek(SeekFrom::Start(pos)).is_err() {
        return Bytes::new();
    }
    let mut buf = vec![0u8; want];
    let mut filled = 0;
    while filled < want {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => break,
        }
    }
    buf.truncate(filled);
    Bytes::from(buf)
}

/// Reads a chunk from an already-open file handle, reusing it across
/// sequential chunk reads (switching to a new handle when the .part file is
/// renamed).
/// reads (switching to a new handle when the .part file is renamed).
fn read_at_cached(
    cache: &mut Option<(PathBuf, std::fs::File)>,
    path: &Path,
    pos: u64,
    want: usize,
) -> Bytes {
    if cache.as_ref().is_some_and(|(p, _)| p != path) {
        *cache = None;
    }
    if cache.is_none() {
        match std::fs::File::open(path) {
            Ok(f) => *cache = Some((path.to_path_buf(), f)),
            Err(_) => return Bytes::new(),
        }
    }
    match cache.as_mut() {
        Some((_, f)) => read_at_in(f, pos, want),
        None => Bytes::new(),
    }
}

pub struct Playback {
    cache: PathBuf,
    desktop: bool,
    client: reqwest::Client,
    resolve: ResolveFn,
    download: DownloadFn,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    pending: HashMap<String, Pending>,
    active: HashMap<String, Arc<Transfer>>,
    prefixes: HashMap<String, Vec<u8>>,
}

impl Playback {
    pub fn new(
        cache: PathBuf,
        desktop: bool,
        client: reqwest::Client,
        resolve: ResolveFn,
        download: DownloadFn,
    ) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&cache);
        Arc::new(Self {
            cache,
            desktop,
            client,
            resolve,
            download,
            inner: Mutex::new(Inner::default()),
        })
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache
    }
    pub fn desktop(&self) -> bool {
        self.desktop
    }
    pub fn ext(&self) -> &'static str {
        if self.desktop { ".webm" } else { ".m4a" }
    }
    pub fn mime(&self) -> &'static str {
        if self.desktop { "audio/webm" } else { "audio/mp4" }
    }

    /// Validated media id -> cache file path. `None` means invalid id (HTTP 400).
    pub fn media(&self, id: &str) -> Option<PathBuf> {
        if valid_id(id) {
            Some(self.cache.join(format!("{id}{}", self.ext())))
        } else {
            None
        }
    }

    pub fn has_file(&self, id: &str) -> bool {
        self.media(id)
            .map(|p| std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false))
            .unwrap_or(false)
    }

    fn prune_locked(inner: &mut Inner) {
        let stale: Vec<String> = inner
            .pending
            .iter()
            .filter(|(_, p)| {
                let failed = p
                    .state
                    .result
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|r| r.is_err())
                    .unwrap_or(false);
                failed || p.stamp.elapsed() > PENDING_TTL
            })
            .map(|(k, _)| k.clone())
            .collect();
        for id in stale {
            inner.pending.remove(&id);
            inner.prefixes.remove(&id);
        }
    }

    /// Start resolving `id` in the background and register it as pending.
    fn schedule_resolve(self: &Arc<Self>, id: &str, urgent: bool, metadata_only: bool) -> bool {
        let state = Arc::new(PendingState {
            result: Mutex::new(None),
            notify: Notify::new(),
        });
        // Reserve under the same lock as prepare. Only count work in flight:
        // completed lookups used to block all subsequent warmups for 20 minutes.
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.pending.contains_key(id) || inner.active.contains_key(id) {
                return true;
            }
            let running = inner.pending.values()
                .filter(|p| p.state.result.lock().unwrap().is_none()).count();
            if running >= if urgent { 2 } else { 1 } {
                return false;
            }
            if inner.pending.len() >= MAX_PENDING {
                if let Some(oldest) = inner.pending.iter()
                    .filter(|(_, p)| p.state.result.lock().unwrap().is_some())
                    .min_by_key(|(_, p)| p.stamp).map(|(k, _)| k.clone()) {
                    inner.pending.remove(&oldest);
                    inner.prefixes.remove(&oldest);
                }
            }
            inner.pending.insert(id.to_owned(), Pending {
                stamp: Instant::now(), state: Arc::clone(&state),
            });
        }
        let fut = (self.resolve)(id.to_string());
        let st = state;
        let pb = Arc::clone(self);
        let video = id.to_string();
        tokio::spawn(async move {
            let result = fut.await;
            let ok = result.clone().ok();
            *st.result.lock().unwrap() = Some(result);
            st.notify.notify_waiters();
            if metadata_only { return; }
            if let Some(res) = ok {
                if let Some(size) = res.filesize {
                    if size > PREFIX_SIZE as u64 {
                        let pb2 = Arc::clone(&pb);
                        let st2 = Arc::clone(&st);
                        let vid = video.clone();
                        tokio::spawn(async move {
                            if res.wait_until_available().await.is_err() {
                                return;
                            }
                            // The foreground player may have claimed this URL while we waited.
                            if !pb2.inner.lock().unwrap().pending.get(&vid)
                                .is_some_and(|p| Arc::ptr_eq(&p.state, &st2)) {
                                return;
                            }
                            pb2.fetch_prefix(vid, st2, res).await;
                        });
                    }
                }
            }
        });
        true
    }

    async fn fetch_prefix(self: Arc<Self>, id: String, state: Arc<PendingState>, res: Resolved) {
        let mut req = self.client.get(&res.url).header(
            reqwest::header::RANGE,
            format!("bytes=0-{}", PREFIX_SIZE - 1),
        );
        for (k, v) in &res.headers {
            if k.eq_ignore_ascii_case("range") {
                continue;
            }
            req = req.header(k.as_str(), v.as_str());
        }
        let Ok(resp) = req.send().await else { return };
        // Some providers ignore the initial Range. Read a bounded prefix
        // only if the response still identifies the expected representation.
        let full = resp.status().as_u16() == 200 && resp.content_length() == res.filesize;
        if !full && resp.status().as_u16() != 206 {
            return;
        }
        let expected = res
            .filesize
            .map(|sz| format!("bytes 0-{}/{}", PREFIX_SIZE - 1, sz))
            .unwrap_or_default();
        let content_range = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        if !full && content_range.trim() != expected {
            return;
        }
        // Publish each contiguous chunk under the same lock used by prepare.
        // Clicking mid-transfer takes ownership of all bytes received so far.
        let mut stream = resp.bytes_stream();
        while let Some(Ok(chunk)) = stream.next().await {
            let mut inner = self.inner.lock().unwrap();
            if !inner.pending.get(&id).is_some_and(|p| Arc::ptr_eq(&p.state, &state)) {
                return;
            }
            if !inner.prefixes.contains_key(&id) && inner.prefixes.len() >= MAX_PREFIXES {
                let oldest = inner.prefixes.keys()
                    .min_by_key(|key| inner.pending.get(*key).map(|p| p.stamp))
                    .cloned();
                if let Some(oldest) = oldest {
                    inner.prefixes.remove(&oldest);
                }
            }
            let buf = inner.prefixes.entry(id.clone())
                .or_insert_with(|| Vec::with_capacity(PREFIX_SIZE));
            let take = chunk.len().min(PREFIX_SIZE - buf.len());
            buf.extend_from_slice(&chunk[..take]);
            if buf.len() >= 8 && !(buf.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || &buf[4..8] == b"ftyp") {
                inner.prefixes.remove(&id);
                return;
            }
            if buf.len() == PREFIX_SIZE {
                return;
            }
        }
    }

    fn prune(self: &Arc<Self>) {
        let mut inner = self.inner.lock().unwrap();
        Self::prune_locked(&mut inner);
        let _ = self;
    }

    /// `GET /api/warm/{id}` semantics. Returns whether the warm request was accepted.
    pub async fn warm(self: &Arc<Self>, id: &str, urgent: bool) -> bool {
        self.preload(id, urgent, false)
    }

    pub fn preload(self: &Arc<Self>, id: &str, urgent: bool, metadata_only: bool) -> bool {
        if !valid_id(id) {
            return false;
        }
        self.prune();
        self.has_file(id) || self.schedule_resolve(id, urgent, metadata_only)
    }

    /// Ensure a transfer is running for `id`. Returns the transfer task handle
    /// when one was started or already active, None when the file is cached.
    pub async fn prepare(self: &Arc<Self>, id: &str) -> Option<Arc<Transfer>> {
        if self.has_file(id) {
            return None;
        }
        self.prune();
        let path = self.media(id)?;
        // Claim the transfer and its prefetched URL atomically. Never create
        // a pending state with no resolver to wake its waiters.
        let mut inner = self.inner.lock().unwrap();
        if let Some(t) = inner.active.get(id) {
            return Some(Arc::clone(t));
        }
        if self.has_file(id) {
            return None;
        }
        let pending_state = inner.pending.remove(id).map(|p| p.state);
        let prefix = inner.prefixes.remove(id)
            .filter(|buf| buf.len() >= READY_BYTES as usize)
            .map(Bytes::from);
        let part = PathBuf::from(format!("{}.part", path.display()));
        let transfer = Arc::new(Transfer {
            id: id.to_string(),
            path: path.clone(),
            part,
            total: Mutex::new(None),
            received: AtomicU64::new(0),
            done: AtomicBool::new(false),
            failure: Mutex::new(None),
            notify: Notify::new(),
            pending: Mutex::new(pending_state),
            prefix: Mutex::new(prefix),
            download: Arc::clone(&self.download),
            resolve: Arc::clone(&self.resolve),
        });
        inner.active.insert(id.to_string(), Arc::clone(&transfer));
        drop(inner);
        let pb = Arc::clone(self);
        let t = Arc::clone(&transfer);
        let owned = id.to_string();
        tokio::spawn(async move {
            t.run().await;
            let mut inner = pb.inner.lock().unwrap();
            inner.active.remove(&owned);
        });
        Some(transfer)
    }

    pub fn active_len(&self) -> usize {
        self.inner.lock().unwrap().active.len()
    }

    pub fn pending_len(&self) -> usize {
        self.inner.lock().unwrap().pending.len()
    }

    pub fn has_prefix(&self, id: &str) -> bool {
        self.inner.lock().unwrap().prefixes.get(id)
            .is_some_and(|buf| buf.len() >= READY_BYTES as usize)
    }

    pub fn transfer(&self, id: &str) -> Option<Arc<Transfer>> {
        self.inner.lock().unwrap().active.get(id).cloned()
    }

    /// `GET /api/next/{id}`: prefetch the next track when fewer than two are in flight.
    pub async fn next(self: &Arc<Self>, id: &str) {
        if !valid_id(id) {
            return;
        }
        if self.active_len() < 2 {
            let _ = self.prepare(id).await;
        }
    }
}

#[cfg(test)]
pub mod testutil {
    use super::*;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    /// Minimal in-memory byte stream used by fake downloaders.
    pub struct VecStream(pub Vec<u8>, pub usize);
    impl futures_util::Stream for VecStream {
        type Item = Result<Bytes, std::io::Error>;
        fn poll_next(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            if self.1 >= self.0.len() {
                return Poll::Ready(None);
            }
            let end = (self.1 + 64 * 1024).min(self.0.len());
            let chunk = Bytes::copy_from_slice(&self.0[self.1..end]);
            self.1 = end;
            Poll::Ready(Some(Ok(chunk)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::TryStreamExt;

    pub fn ok_resolver(url: &'static str, size: u64) -> ResolveFn {
        Arc::new(move |_id| {
            Box::pin(async move {
                Ok(Resolved {
                    url: url.to_string(),
                    filesize: Some(size),
                    headers: vec![],
                    available_at: None,
                })
            })
        })
    }

    pub fn byte_downloader(data: &'static [u8], delay_ms: u64) -> DownloadFn {
        Arc::new(move |job: DownloadJob| {
            Box::pin(async move {
                std::fs::create_dir_all(job.path.parent().unwrap()).unwrap();
                let mut out = Vec::new();
                if let Some(seed) = &job.seed {
                    out.extend_from_slice(seed);
                }
                let start = out.len();
                let mut pos = start;
                while pos < data.len() {
                    let end = (pos + 4096).min(data.len());
                    out.extend_from_slice(&data[pos..end]);
                    pos = end;
                    if delay_ms > 0 {
                        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    }
                    (job.progress)(pos as u64, Some(data.len() as u64));
                }
                std::fs::write(&job.part, &out).map_err(|e| e.to_string())?;
                std::fs::rename(&job.part, &job.path).map_err(|e| e.to_string())?;
                (job.progress)(out.len() as u64, Some(data.len() as u64));
                Ok(())
            })
        })
    }

    pub fn test_client() -> reqwest::Client {
        reqwest::Client::builder().build().unwrap()
    }

    #[test]
    fn media_validation() {
        let pb = Playback::new(
            tempfile::tempdir().unwrap().path().to_path_buf(),
            true,
            test_client(),
            ok_resolver("http://x", 1),
            byte_downloader(b"x", 0),
        );
        assert!(pb.media("dQw4w9WgXcQ").is_some());
        assert!(pb.media("../etc/passwd").is_none());
        assert!(pb.media("short").is_none());
        assert!(pb.media("dQw4w9WgXcQ1").is_none());
        assert_eq!(pb.media("dQw4w9WgXcQ").unwrap().extension().unwrap(), "webm");
        assert_eq!(pb.mime(), "audio/webm");
    }

    #[test]
    fn browser_mode_uses_m4a() {
        let pb = Playback::new(
            tempfile::tempdir().unwrap().path().to_path_buf(),
            false,
            test_client(),
            ok_resolver("http://x", 1),
            byte_downloader(b"x", 0),
        );
        assert_eq!(pb.media("dQw4w9WgXcQ").unwrap().extension().unwrap(), "m4a");
        assert_eq!(pb.mime(), "audio/mp4");
    }

    #[tokio::test]
    async fn transfer_streams_and_caches_file() {
        static DATA: &[u8] = &[7u8; 600_000];
        let dir = tempfile::tempdir().unwrap();
        let pb = Playback::new(
            dir.path().to_path_buf(),
            true,
            test_client(),
            ok_resolver("http://x", DATA.len() as u64),
            byte_downloader(DATA, 1),
        );
        let t = pb.prepare("dQw4w9WgXcQ").await.expect("transfer");
        assert!(t.wait_ready(Duration::from_secs(10)).await);
        let mut got = Vec::new();
        {
            let mut stream = Box::pin(t.read_range(0, None));
            while let Some(chunk) = stream.try_next().await.unwrap() {
                got.extend_from_slice(&chunk);
            }
        }
        assert_eq!(got.len(), DATA.len());
        assert!(got.iter().all(|&b| b == 7));
        assert!(pb.has_file("dQw4w9WgXcQ"));
        assert!(!PathBuf::from(format!("{}.part", pb.media("dQw4w9WgXcQ").unwrap().display())).exists());
        // Second prepare is a no-op because the file is cached.
        assert!(pb.prepare("dQw4w9WgXcQ").await.is_none());
    }

    #[tokio::test]
    async fn ranged_read_returns_requested_slice() {
        let data: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let leaked: &'static [u8] = Box::leak(data.clone().into_boxed_slice());
        let dir = tempfile::tempdir().unwrap();
        let pb = Playback::new(
            dir.path().to_path_buf(),
            true,
            test_client(),
            ok_resolver("http://x", leaked.len() as u64),
            byte_downloader(leaked, 0),
        );
        let t = pb.prepare("abcDEF12345").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(10)).await);
        let mut stream = Box::pin(t.read_range(1000, Some(1099)));
        let mut got = Vec::new();
        while let Some(chunk) = stream.try_next().await.unwrap() {
            got.extend_from_slice(&chunk);
        }
        assert_eq!(got, data[1000..1100]);
    }

    #[tokio::test]
    async fn rejected_prefix_retries_without_serving_stale_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let id = "abcDEF12345";
        let download: DownloadFn = Arc::new(|job| Box::pin(async move {
            if job.seed.is_some() {
                tokio::time::sleep(Duration::from_millis(100)).await;
                return Err("audio status 416".to_string());
            }
            std::fs::write(&job.path, b"fresh").unwrap();
            Ok(())
        }));
        let pb = Playback::new(dir.path().to_owned(), true, test_client(),
            ok_resolver("http://x", 300000), download);
        pb.inner.lock().unwrap().prefixes.insert(id.into(), vec![0; PREFIX_SIZE]);
        let t = pb.prepare(id).await.unwrap();
        assert!(!t.wait_ready(Duration::from_millis(30)).await);
        assert!(t.wait_ready(Duration::from_secs(2)).await);
        assert_eq!(t.failure(), None);
        let mut stream = Box::pin(t.read_range(0, None));
        assert_eq!(stream.try_next().await.unwrap().unwrap(), &b"fresh"[..]);
    }

    #[tokio::test]
    async fn stalled_download_refreshes_url_and_recovers() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio", listener.local_addr().unwrap());
        let client = reqwest::Client::builder().no_proxy()
            .read_timeout(Duration::from_millis(300)).build().unwrap();
        let resolve: ResolveFn = Arc::new(move |_| {
            let url = url.clone();
            Box::pin(async move { Ok(Resolved { url, filesize: None, headers: vec![], available_at: None }) })
        });
        tokio::spawn(async move {
            let (mut stalled, _) = listener.accept().await.unwrap();
            let mut buf = [0; 1024];
            stalled.read(&mut buf).await.unwrap();
            stalled.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\na").await.unwrap();
            let (mut retry, _) = listener.accept().await.unwrap();
            retry.read(&mut buf).await.unwrap();
            retry.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\naudio").await.unwrap();
        });
        let pb = Playback::new(dir.path().to_owned(), true, client.clone(), resolve, crate::source::default_download(client));
        let id = "abcDEF12345";
        let t = pb.prepare(id).await.unwrap();
        assert!(Arc::ptr_eq(&t, &pb.prepare(id).await.unwrap()));
        assert!(t.wait_ready(Duration::from_secs(4)).await);
        assert_eq!(std::fs::read(pb.media(id).unwrap()).unwrap(), b"audio");
    }

    #[tokio::test]
    async fn failing_resolver_marks_transfer_done_without_file() {
        let dir = tempfile::tempdir().unwrap();
        let resolve: ResolveFn = Arc::new(|_| Box::pin(async { Err("boom".to_string()) }));
        let pb = Playback::new(
            dir.path().to_path_buf(),
            true,
            test_client(),
            resolve,
            byte_downloader(b"x", 0),
        );
        let t = pb.prepare("abcDEF12345").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(10)).await);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(t.is_done());
        assert!(!pb.has_file("abcDEF12345"));
        assert_eq!(pb.active_len(), 0);
        // A failed pending entry is pruned and a new prepare retries.
        tokio::time::sleep(Duration::from_millis(20)).await;
        pb.prune();
        assert_eq!(pb.pending_len(), 0);
    }

    #[tokio::test]
    async fn click_claims_incomplete_opening_without_redownloading_it() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio", listener.local_addr().unwrap());
        let resolve: ResolveFn = Arc::new(move |_| {
            let url = url.clone();
            Box::pin(async move { Ok(Resolved { url, filesize: Some(300000), ..Default::default() }) })
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let pb = Playback::new(dir.path().into(), true, client.clone(), resolve,
            crate::source::default_download(client));
        let id = "abcDEF12345";
        tokio::time::timeout(Duration::from_secs(5), async {
            assert!(pb.warm(id, true).await);
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0; 2048];
            sock.read(&mut buf).await.unwrap();
            let head = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-{}/300000\r\nContent-Length: {PREFIX_SIZE}\r\n\r\n", PREFIX_SIZE - 1);
            sock.write_all(head.as_bytes()).await.unwrap();
            let mut opening = vec![3; 32768];
            opening[..4].copy_from_slice(&[0x1a, 0x45, 0xdf, 0xa3]);
            sock.write_all(&opening).await.unwrap();
            while !pb.has_prefix(id) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let t = pb.prepare(id).await.unwrap();
            assert!(t.wait_ready(Duration::from_secs(1)).await);
            let claimed = t.received();
            assert!((READY_BYTES..=32768).contains(&claimed));
            let (mut tail, _) = listener.accept().await.unwrap();
            let n = tail.read(&mut buf).await.unwrap();
            assert!(String::from_utf8_lossy(&buf[..n]).to_lowercase()
                .contains(&format!("range: bytes={claimed}-299999")));
            let header = format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {claimed}-299999/300000\r\nContent-Length: {}\r\n\r\n", 300000 - claimed);
            tail.write_all(header.as_bytes()).await.unwrap();
            tail.write_all(&vec![3; 300000 - claimed as usize]).await.unwrap();
            while !t.is_done() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            assert!(pb.has_file(id));
        }).await.unwrap();
    }

    #[tokio::test]
    async fn prefix_is_prefetched_and_used_for_resume() {
        static DATA: &[u8] = &{
            let mut data = [3u8; 300_000];
            data[0] = 0x1a;
            data[1] = 0x45;
            data[2] = 0xdf;
            data[3] = 0xa3;
            data
        };
        // Local HTTP server that answers a range request for the first 192 KiB.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let size = DATA.len();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let mut buf = [0u8; 1024];
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let has_range = req.to_lowercase().contains("range: bytes=0-");
                let head = if has_range {
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes 0-{}/{}\r\nConnection: close\r\n\r\n",
                        PREFIX_SIZE, PREFIX_SIZE - 1, size
                    )
                } else {
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", size)
                };
                let _ = sock.write_all(head.as_bytes()).await;
                let body: &[u8] = if has_range { &DATA[..PREFIX_SIZE] } else { DATA };
                let _ = sock.write_all(body).await;
                let _ = sock.shutdown().await;
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let url: &'static str = Box::leak(format!("http://{addr}/audio").into_boxed_str());
        let pb = Playback::new(
            dir.path().to_path_buf(),
            true,
            test_client(),
            ok_resolver(url, size as u64),
            byte_downloader(DATA, 0),
        );
        // Warm schedules resolution + prefix fetch.
        assert!(pb.warm("abcDEF12345", false).await);
        for _ in 0..100 {
            if pb.has_prefix("abcDEF12345") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(pb.has_prefix("abcDEF12345"));
        let t = pb.prepare("abcDEF12345").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(10)).await);
        let mut got = Vec::new();
        let mut stream = Box::pin(t.read_range(0, None));
        while let Some(chunk) = stream.try_next().await.unwrap() {
            got.extend_from_slice(&chunk);
        }
        assert_eq!(got.len(), DATA.len());
        assert!(pb.has_file("abcDEF12345"));
    }

    #[tokio::test]
    async fn ready_lookups_do_not_block_new_tracks_or_restart_on_play() {
        let dir = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicU64::new(0));
        let counter = calls.clone();
        let resolve: ResolveFn = Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(Resolved::default()) })
        });
        let pb = Playback::new(dir.path().into(), true, test_client(), resolve, byte_downloader(b"ok", 0));
        for n in 0..35 {
            let id = format!("{n:011}");
            assert!(pb.preload(&id, false, true));
            let state = pb.inner.lock().unwrap().pending[&id].state.clone();
            await_pending(&state).await.unwrap();
            assert!(pb.pending_len() <= MAX_PENDING);
        }
        let t = pb.prepare("00000000034").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(1)).await);
        assert_eq!(calls.load(Ordering::SeqCst), 35);
    }

    #[tokio::test]
    async fn warm_limits_and_validation() {
        let dir = tempfile::tempdir().unwrap();
        let resolve: ResolveFn = Arc::new(|_| {
            Box::pin(async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                Ok(Resolved { url: "http://127.0.0.1:1/x".into(), filesize: Some(10), headers: vec![], available_at: None })
            })
        });
        let pb = Playback::new(dir.path().to_path_buf(), true, test_client(), resolve, byte_downloader(b"x", 0));
        assert!(!pb.warm("bad", false).await);
        assert!(pb.warm("aaaaaaaaaaa", false).await);
        assert!(pb.warm("aaaaaaaaaaa", false).await);
        assert!(pb.warm("bbbbbbbbbbb", true).await);
        assert_eq!(pb.pending_len(), 2);
    }

    #[tokio::test]
    async fn next_prepares_at_most_two() {
        let dir = tempfile::tempdir().unwrap();
        let resolve: ResolveFn = Arc::new(|_| {
            Box::pin(async {
                tokio::time::sleep(Duration::from_millis(200)).await;
                Err("slow".into())
            })
        });
        let pb = Playback::new(dir.path().to_path_buf(), true, test_client(), resolve, byte_downloader(b"x", 0));
        pb.next("aaaaaaaaaaa").await;
        pb.next("bbbbbbbbbbb").await;
        pb.next("ccccccccccc").await;
        assert_eq!(pb.active_len(), 2);
        assert!(!valid_id("short"));
    }

    #[tokio::test]
    async fn foreground_respects_format_availability() {
        let dir = tempfile::tempdir().unwrap();
        let resolve: ResolveFn = Arc::new(|_| Box::pin(async {
            let at = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() + 2;
            Ok(Resolved { available_at: Some(at), ..Default::default() })
        }));
        let pb = Playback::new(dir.path().into(), true, test_client(), resolve, byte_downloader(b"ready", 0));
        let t = pb.prepare("abcDEF12345").await.unwrap();
        assert!(!t.wait_ready(Duration::from_millis(150)).await);
        assert!(t.wait_ready(Duration::from_secs(4)).await);
        assert!(pb.has_file("abcDEF12345"));
    }

    #[tokio::test]
    async fn provider_denial_is_reported_without_repeating_fresh_requests() {
        let dir = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicU64::new(0));
        let counter = calls.clone();
        let download: DownloadFn = Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Err("audio status 403 Forbidden".to_owned()) })
        });
        let pb = Playback::new(dir.path().into(), true, test_client(), ok_resolver("http://x", 100), download);
        let t = pb.prepare("abcDEF12345").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(3)).await);
        assert_eq!(t.failure(), Some("denied"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn stale_cache_files_are_pruned_after_success() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("oldfile1234.webm");
        std::fs::write(&old, b"old").unwrap();
        let old_time = SystemTime::now() - Duration::from_secs(31 * 86400);
        let f = std::fs::OpenOptions::new().write(true).open(&old).unwrap();
        f.set_modified(old_time).unwrap();
        drop(f);
        static DATA: &[u8] = &[1u8; 20_000];
        let pb = Playback::new(dir.path().to_path_buf(), true, test_client(), ok_resolver("http://x", DATA.len() as u64), byte_downloader(DATA, 0));
        let t = pb.prepare("newfile1234").await.unwrap();
        assert!(t.wait_ready(Duration::from_secs(10)).await);
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(!old.exists());
        assert!(pb.has_file("newfile1234"));
    }
}
