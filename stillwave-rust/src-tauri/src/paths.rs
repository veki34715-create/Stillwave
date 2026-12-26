use std::fs;
use std::path::{Path, PathBuf};

/// Persistent data directory for Stillwave (cache, window state, settings).
pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("STILLWAVE_DATA") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    if std::env::var("STILLWAVE_TEST_PROFILE").map(|v| v == "1").unwrap_or(false) {
        return std::env::temp_dir().join("stillwave-test-profile");
    }
    if cfg!(windows) {
        if let Ok(p) = std::env::var("APPDATA") {
            if !p.trim().is_empty() {
                return PathBuf::from(p).join("Stillwave");
            }
        }
    }
    if let Ok(p) = std::env::var("XDG_DATA_HOME") {
        if !p.trim().is_empty() {
            return PathBuf::from(p).join("Stillwave");
        }
    }
    if let Ok(p) = std::env::var("HOME") {
        if !p.trim().is_empty() {
            return PathBuf::from(p).join(".local/share/Stillwave");
        }
    }
    std::env::temp_dir().join("Stillwave")
}

/// Audio + lyric cache directory (`STILLWAVE_CACHE` overrides the default).
pub fn cache_dir(data: &Path) -> PathBuf {
    if let Ok(p) = std::env::var("STILLWAVE_CACHE") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    data.join("cache")
}

/// Default port mirrors the Electron build: 48723, or 48724 for the isolated test profile.
pub fn default_port() -> u16 {
    if let Ok(p) = std::env::var("STILLWAVE_PORT") {
        if let Ok(v) = p.trim().parse::<u16>() {
            return v;
        }
    }
    if std::env::var("STILLWAVE_TEST_PROFILE").map(|v| v == "1").unwrap_or(false) {
        48724
    } else {
        48723
    }
}

/// Candidate legacy cache folders from earlier Stillwave installs.
pub fn legacy_cache_candidates(data: &Path, exe_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(windows) {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            out.push(PathBuf::from(&local).join("Stillwave").join("cache"));
            out.push(PathBuf::from(&local).join("Programs").join("Stillwave").join("resources").join("runtime").join(".cache"));
        }
        if let Ok(app) = std::env::var("APPDATA") {
            out.push(PathBuf::from(&app).join("stillwave").join("cache"));
        }
    }
    if let Some(dir) = exe_dir {
        out.push(dir.join("runtime").join(".cache"));
        out.push(dir.join(".cache"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        out.push(cwd.join("runtime").join(".cache"));
        out.push(cwd.join(".cache"));
    }
    out.push(data.join("legacy-cache"));
    out
}

/// Copy regular files from `legacy` into `dest` without overwriting anything that
/// already exists. Returns the number of files copied.
pub fn migrate_dir(legacy: &Path, dest: &Path) -> usize {
    if !legacy.is_dir() || same_dir(legacy, dest) {
        return 0;
    }
    let Ok(entries) = fs::read_dir(legacy) else {
        return 0;
    };
    let mut copied = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let Some(name) = path.file_name() else { continue };
        let target = dest.join(name);
        if target.exists() {
            continue;
        }
        if fs::create_dir_all(dest).is_err() {
            return copied;
        }
        if fs::copy(&path, &target).is_ok() {
            copied += 1;
        }
    }
    copied
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Migrate cached audio/lyrics from any legacy cache folders found on this machine.
pub fn migrate_legacy_cache(cache: &Path, candidates: &[PathBuf]) -> usize {
    let mut total = 0;
    for legacy in candidates {
        total += migrate_dir(legacy, cache);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_files_once_without_overwriting() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy = tmp.path().join("legacy");
        let dest = tmp.path().join("cache");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("dQw4w9WgXcQ.webm"), b"audio").unwrap();
        fs::write(legacy.join("dQw4w9WgXcQ.v2.words"), b"words").unwrap();
        fs::write(legacy.join("empty.webm"), b"").unwrap();
        fs::create_dir_all(legacy.join("nested")).unwrap();

        assert_eq!(migrate_dir(&legacy, &dest), 2);
        assert_eq!(fs::read(dest.join("dQw4w9WgXcQ.webm")).unwrap(), b"audio");
        assert!(!dest.join("empty.webm").exists());

        fs::write(legacy.join("dQw4w9WgXcQ.webm"), b"newer").unwrap();
        fs::write(legacy.join("fresh.webm"), b"fresh").unwrap();
        assert_eq!(migrate_dir(&legacy, &dest), 1);
        assert_eq!(fs::read(dest.join("dQw4w9WgXcQ.webm")).unwrap(), b"audio");
        assert_eq!(fs::read(dest.join("fresh.webm")).unwrap(), b"fresh");
    }

    #[test]
    fn cache_dir_uses_data_dir_by_default() {
        let data = PathBuf::from("C:/data/Stillwave");
        // STILLWAVE_CACHE is unset in unit tests.
        if std::env::var("STILLWAVE_CACHE").is_err() {
            assert_eq!(cache_dir(&data), data.join("cache"));
        }
    }
}
