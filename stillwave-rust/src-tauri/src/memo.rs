//! Disk memoisation ported from `server.py::memo`: JSON results cached for 24 h
//! under the cache folder; a failing refresh falls back to the stale entry.

use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const TTL: Duration = Duration::from_secs(86_400);

/// Build a cache key from a function name and its arguments (NUL separated).
pub fn key(name: &str, args: &[&str]) -> String {
    let mut k = String::from(name);
    for a in args {
        k.push('\0');
        k.push_str(a);
    }
    k
}

pub fn path_for(cache: &Path, key: &str) -> PathBuf {
    let mut h = Sha256::new();
    h.update(key.as_bytes());
    cache.join(format!("{:x}.json", h.finalize()))
}

pub fn read_fresh<T: DeserializeOwned>(path: &Path, ttl: Duration) -> Option<T> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let age = SystemTime::now().duration_since(modified).unwrap_or_default();
    if age >= ttl {
        return None;
    }
    read_any(path)
}

pub fn read_any<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    use std::io::{BufWriter, Write};
    let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut writer = BufWriter::new(std::fs::File::create(&tmp)?);
        serde_json::to_writer(&mut writer, value)?;
        writer.flush()?;
        drop(writer);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result.map_err(|e| e.to_string())
}

/// Return the fresh cached value, otherwise run `fetch` and store it. On fetch
/// error a stale cached value is returned when present, otherwise the error.
pub async fn memo_json<T, F, Fut>(cache: &Path, key: &str, ttl: Duration, fetch: F) -> Result<T, String>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let path = path_for(cache, key);
    if let Some(v) = read_fresh::<T>(&path, ttl) {
        return Ok(v);
    }
    match fetch().await {
        Ok(v) => {
            let _ = write(&path, &v);
            Ok(v)
        }
        Err(e) => read_any::<T>(&path).ok_or(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_and_path_are_stable() {
        let a = key("search", &["hello", "songs"]);
        let b = key("search", &["hello", "songs"]);
        let c = key("search", &["hello", "albums"]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        let dir = std::env::temp_dir().join("stillwave-memo-test");
        let pa = path_for(&dir, &a);
        assert_eq!(pa.extension().and_then(|e| e.to_str()), Some("json"));
        assert_ne!(pa, path_for(&dir, &c));
    }

    #[tokio::test]
    async fn memo_caches_and_falls_back_to_stale() {
        let dir = tempfile::tempdir().unwrap();
        let k = key("f", &["a"]);
        let first: Result<String, String> = memo_json(dir.path(), &k, TTL, || async { Ok("v1".to_string()) }).await;
        assert_eq!(first.unwrap(), "v1");
        // Fresh hit: fetch must not be called.
        let second: Result<String, String> = memo_json(dir.path(), &k, TTL, || async {
            panic!("fetch should not run for a fresh entry");
        })
        .await;
        assert_eq!(second.unwrap(), "v1");
        // Expired entry: failing refresh returns stale.
        let path = path_for(dir.path(), &k);
        let old = std::time::SystemTime::now() - Duration::from_secs(90_000);
        let f = std::fs::File::options().write(true).open(&path).unwrap();
        f.set_modified(old).unwrap();
        drop(f);
        let third: Result<String, String> =
            memo_json(dir.path(), &k, TTL, || async { Err("down".to_string()) }).await;
        assert_eq!(third.unwrap(), "v1");
        // Expired with no stale entry: the error surfaces.
        let k2 = key("g", &["b"]);
        let missing: Result<String, String> =
            memo_json(dir.path(), &k2, TTL, || async { Err("down".to_string()) }).await;
        assert!(missing.is_err());
    }
}
