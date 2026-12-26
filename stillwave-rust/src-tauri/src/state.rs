use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Screen rectangle in physical pixels for window state persistence.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Persisted desktop shell state (`window-state.json`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct WindowState {
    #[serde(default)]
    pub main: Option<Rect>,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub mini: bool,
    #[serde(default)]
    pub island: Option<Rect>,
}

impl WindowState {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Atomic write: temp file next to the target, then rename. Keeps the previous
    /// file untouched when serialization or the write fails.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, data)?;
        fs::rename(&tmp, path)
    }

    /// A saved rectangle is only used when it still overlaps a visible work area
    /// (monitor layout can change between runs).
    pub fn usable_main(&self, screens: &[(i32, i32, u32, u32)]) -> Option<Rect> {
        let r = self.main?;
        if r.width < 480 || r.height < 360 {
            return None;
        }
        let intersects = screens.iter().any(|&(sx, sy, sw, sh)| {
            let right = r.x.saturating_add(r.width as i32);
            let bottom = r.y.saturating_add(r.height as i32);
            r.x < sx.saturating_add(sw as i32)
                && right > sx
                && r.y < sy.saturating_add(sh as i32)
                && bottom > sy
        });
        if intersects {
            Some(r)
        } else {
            None
        }
    }
}

pub fn state_path(data_dir: &Path) -> PathBuf {
    data_dir.join("window-state.json")
}

/// Pick up the island position written by the legacy Electron build, if any.
pub fn migrate_legacy_state(legacy_dirs: &[PathBuf], state: &mut WindowState) -> bool {
    if state.island.is_some() {
        return false;
    }
    for dir in legacy_dirs {
        for name in ["island-position.json", "island.json", "island-state.json"] {
            let Ok(bytes) = fs::read(dir.join(name)) else { continue };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                continue;
            };
            let src = v.get("island").unwrap_or(&v);
            let (Some(x), Some(y)) = (src.get("x").and_then(|n| n.as_i64()), src.get("y").and_then(|n| n.as_i64()))
            else {
                continue;
            };
            let width = src.get("width").and_then(|n| n.as_u64()).unwrap_or(402) as u32;
            let height = src.get("height").and_then(|n| n.as_u64()).unwrap_or(76) as u32;
            state.island = Some(Rect {
                x: x as i32,
                y: y as i32,
                width: width.clamp(240, 900),
                height: height.clamp(56, 300),
            });
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("nested").join("window-state.json");
        let mut s = WindowState::default();
        s.main = Some(Rect { x: 100, y: 80, width: 1180, height: 760 });
        s.island = Some(Rect { x: 1500, y: 900, width: 402, height: 76 });
        s.maximized = true;
        s.save(&file).unwrap();
        let back = WindowState::load(&file);
        assert_eq!(back, s);
        assert!(!file.with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_state_falls_back_to_default() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("window-state.json");
        fs::write(&file, b"{not json").unwrap();
        assert_eq!(WindowState::load(&file), WindowState::default());
        assert_eq!(WindowState::load(&tmp.path().join("missing.json")), WindowState::default());
    }

    #[test]
    fn offscreen_rect_is_rejected() {
        let mut s = WindowState::default();
        s.main = Some(Rect { x: 9000, y: 9000, width: 1180, height: 760 });
        let screens = [(0, 0, 1920, 1080)];
        assert!(s.usable_main(&screens).is_none());
        s.main = Some(Rect { x: 40, y: 40, width: 900, height: 600 });
        assert_eq!(s.usable_main(&screens), s.main);
        s.main = Some(Rect { x: 0, y: 0, width: 100, height: 100 });
        assert!(s.usable_main(&screens).is_none());
    }

    #[test]
    fn legacy_island_position_is_migrated() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("island-position.json"), br#"{"x":1200,"y":40}"#).unwrap();
        let mut state = WindowState::default();
        assert!(migrate_legacy_state(&[tmp.path().to_path_buf()], &mut state));
        assert_eq!(
            state.island,
            Some(Rect { x: 1200, y: 40, width: 402, height: 76 })
        );
        // Never overrides an existing value.
        let mut existing = WindowState {
            island: Some(Rect { x: 1, y: 2, width: 402, height: 76 }),
            ..Default::default()
        };
        assert!(!migrate_legacy_state(&[tmp.path().to_path_buf()], &mut existing));
        assert_eq!(existing.island.unwrap().x, 1);
    }
}
