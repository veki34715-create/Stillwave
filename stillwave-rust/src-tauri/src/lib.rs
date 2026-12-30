//! Stillwave desktop shell (Tauri 2) — port of `desktop.cjs` + `island.cjs`
//! and the Python backend. The Rust side owns the local HTTP service, the
//! main window, the island (mini controls) window, the native menu, window
//! state persistence, single-instance behaviour and graceful quit.

pub mod discord;
pub mod imports;
pub mod memo;
pub mod paths;
pub mod playback;
pub mod providers;
pub mod server;
pub mod source;
pub mod state;
pub mod timing;
pub mod ytmusic;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

use state::Rect;

const RELEASES_URL: &str = "https://github.com/veki34715-create/Stillwave/releases/latest";

struct Shell {
    state_path: PathBuf,
    api: Arc<server::AppState>,
    port: u16,
    state: Mutex<state::WindowState>,
    last_rect: Mutex<Option<Rect>>,
    mini_saved: Mutex<Option<(Rect, bool)>>,
    mini: AtomicBool,
    island_payload: Mutex<Option<Value>>,
    island_enabled: AtomicBool,
    island_placed: AtomicBool,
    island_visible: AtomicBool,
    island_pending: AtomicBool,
    low_memory: AtomicBool,
    island_worker: tokio::sync::Mutex<()>,
}

/// Script injected before any page script in both windows:
/// - exposes the local service address + per-launch key,
/// - rewrites same-origin `/api/...` fetch calls to the Rust HTTP service and
///   adds the `x-stillwave` header,
/// - points audio-element sources at the service (with CORS so Web Audio
///   analysis in Studio keeps working).
fn init_script(port: u16, key: &str) -> String {
    format!(
        r#"(function () {{
  var base = "http://127.0.0.1:{port}";
  var key = "{key}";
  window.__STILLWAVE_API = {{ port: {port}, key: key }};
  var of = window.fetch.bind(window);
  window.fetch = function (input, init) {{
    try {{
      var url = typeof input === "string" ? input : (input && input.url) || "";
      if (url.charAt(0) === "/") url = base + url;
      if (url.indexOf(base) === 0) {{
        init = init ? Object.assign({{}}, init) : {{}};
        var h = new Headers(init.headers || (typeof input !== "string" && input && input.headers) || undefined);
        h.set("x-stillwave", key);
        init.headers = h;
        input = typeof input === "string" ? url : new Request(url, input);
      }}
    }} catch (e) {{}}
    return of(input, init);
  }};
  try {{
    var desc = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "src");
    if (desc && desc.set) {{
      Object.defineProperty(HTMLMediaElement.prototype, "src", {{
        configurable: true,
        enumerable: desc.enumerable,
        get: desc.get,
        set: function (v) {{
          if (typeof v === "string" && v.charAt(0) === "/") {{
            try {{ if (!this.crossOrigin) this.crossOrigin = "anonymous"; }} catch (e) {{}}
            v = base + v;
          }}
          return desc.set.call(this, v);
        }}
      }});
    }}
    var sa = Element.prototype.setAttribute;
    Element.prototype.setAttribute = function (name, value) {{
      if (String(name).toLowerCase() === "src" && typeof value === "string" && value.charAt(0) === "/") {{
        if (this instanceof HTMLMediaElement) {{
          try {{ if (!this.crossOrigin) this.crossOrigin = "anonymous"; }} catch (e) {{}}
        }}
        value = base + value;
      }}
      return sa.call(this, name, value);
    }};
  }} catch (e) {{}}
}})();"#
    )
}

fn read_rect(window: &tauri::WebviewWindow) -> Option<Rect> {
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(Rect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

fn remember_island(app: &AppHandle) {
    let shell = app.state::<Shell>();
    if !shell.island_placed.load(Ordering::SeqCst) {
        return;
    }
    if let Some(island) = app.get_webview_window("island") {
        if island.is_visible().unwrap_or(false) {
            if let Some(r) = read_rect(&island) {
                shell.state.lock().unwrap().island = Some(r);
            }
        }
    }
}

fn place_island(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let Some(island) = app.get_webview_window("island") else { return };
    let size = island.outer_size().unwrap_or(PhysicalSize::new(402, 76));
    let monitor = app
        .get_webview_window("main")
        .and_then(|m| m.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let (ax, ay, aw, ah) = match monitor {
        Some(m) => {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width as i32, s.height as i32)
        }
        None => (0, 0, 1920, 1080),
    };
    let (w, h) = (size.width as i32, size.height as i32);
    let saved = shell.state.lock().unwrap().island;
    let (mut x, mut y) = match saved {
        Some(r) => (r.x, r.y),
        None => (ax + (aw - w) / 2, ay + 14),
    };
    if saved.is_some() {
        // Only reuse the remembered spot when it still sits on a monitor.
        let off = x + w < ax || x > ax + aw || y + h < ay || y > ay + ah;
        if off {
            x = ax + (aw - w) / 2;
            y = ay + 14;
        }
    }
    x = x.max(ax).min(ax + aw - w);
    y = y.max(ay).min(ay + ah - h);
    let _ = island.set_position(PhysicalPosition::new(x, y));
    shell.island_placed.store(true, Ordering::SeqCst);
}

/// WebView2 flags shared by every Stillwave window: the wry defaults plus a
/// capped JS heap so the renderer collects garbage early instead of growing,
/// and no Chromium background services (updates, telemetry) while idle.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI --disable-background-networking --js-flags=\"--optimize-for-size --max-old-space-size=192\"";

fn island_wanted(app: &AppHandle) -> Option<Value> {
    let shell = app.state::<Shell>();
    let main = app.get_webview_window("main")?;
    let minimized = main.is_minimized().unwrap_or(false);
    if !(minimized && shell.island_enabled.load(Ordering::SeqCst)) {
        return None;
    }
    let payload = shell.island_payload.lock().unwrap().clone();
    payload
}

/// Build the island window on demand. It is only created while the main
/// window is minimized, so its WebView2 process does not exist otherwise.
fn build_island(app: &AppHandle, port: u16, key: &str, webview_data: Option<&PathBuf>) -> tauri::Result<()> {
    let script = format!(
        "window.__STILLWAVE_API = {{ port: {}, key: \"{}\" }};",
        port, key
    );
    let handle = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, "island", WebviewUrl::App("island.html".into()))
        .title("Stillwave Controls")
        .inner_size(402.0, 76.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(&script)
        .on_page_load(move |_window, _payload| reveal_island(&handle));
    if let Some(dir) = webview_data {
        builder = builder.data_directory(dir.join("main"));
    }
    let island = builder.build()?;
    let a = app.clone();
    island.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
        }
        WindowEvent::Moved(_) => remember_island(&a),
        _ => {}
    });
    Ok(())
}

/// Runs once the island page has loaded: send the latest payload and show the
/// window at its remembered spot if the main window is still minimized.
fn reveal_island(app: &AppHandle) {
    let Some(payload) = island_wanted(app) else { return };
    let Some(island) = app.get_webview_window("island") else { return };
    let _ = island.emit("island-render", payload);
    if !island.is_visible().unwrap_or(false) {
        place_island(app);
        let _ = island.show();
        app.state::<Shell>().island_visible.store(true, Ordering::SeqCst);
        let _ = app.emit_to("main", "island-visible", true);
    }
}

// Reduce the hidden renderer's working set without suspending playback,
// party synchronization, timers or the native control bridge.
#[cfg(windows)]
fn memory_target(main: &tauri::WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows_core::Interface;
    let _ = main.with_webview(move |webview| {
        // SAFETY: Tauri runs this callback on the controller's STA thread.
        // QueryInterface lets older runtimes without this API keep working.
        unsafe {
            if let Ok(core) = webview.controller().CoreWebView2() {
                if let Ok(v19) = core.cast::<ICoreWebView2_19>() {
                    let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW }
                        else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                    let _ = v19.SetMemoryUsageTargetLevel(level);
                }
            }
        }
    });
}

fn reconcile_island(app: &AppHandle) {
    let shell = app.state::<Shell>();
    if let Some(main) = app.get_webview_window("main") {
        let minimized = main.is_minimized().unwrap_or(false);
        if shell.low_memory.swap(minimized, Ordering::SeqCst) != minimized {
            #[cfg(windows)]
            memory_target(&main, minimized);
        }
    }
    match island_wanted(app) {
        Some(payload) => {
            if let Some(island) = app.get_webview_window("island") {
                if island.is_visible().unwrap_or(false) {
                    let _ = island.emit("island-render", payload);
                }
            } else {
                let webview_data = std::env::var_os("STILLWAVE_WEBVIEW_DATA")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from);
                if let Err(e) = build_island(app, shell.port, &shell.api.key, webview_data.as_ref()) {
                    eprintln!("Stillwave island failed to start: {e}");
                }
            }
        }
        None => {
            if let Some(island) = app.get_webview_window("island") {
                remember_island(app);
                if island.is_visible().unwrap_or(false) {
                    let _ = island.hide();
                }
                shell.island_visible.store(false, Ordering::SeqCst);
                let _ = app.emit_to("main", "island-visible", false);
                shell.island_placed.store(false, Ordering::SeqCst);
                let _ = island.destroy();
            }
        }
    }
}

fn sync_island(app: &AppHandle) {
    // Defer to the event loop: creating or destroying a WebView2 window inside
    // a window event handler can deadlock on Windows.
    let a = app.clone();
    // run_on_main_thread can execute inline from a resize callback. Build
    // WebViews off the event thread and coalesce repeated move/resize events.
    if app.state::<Shell>().island_pending.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let shell = a.state::<Shell>();
        let _guard = shell.island_worker.blocking_lock();
        shell.island_pending.store(false, Ordering::SeqCst);
        reconcile_island(&a);
    });
}

fn capture_state(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let mut ws = shell.state.lock().unwrap();
    if let Some(main) = app.get_webview_window("main") {
        if shell.mini.load(Ordering::SeqCst) {
            if let Some((rect, max)) = shell.mini_saved.lock().unwrap().clone() {
                ws.main = Some(rect);
                ws.maximized = max;
            }
        } else {
            ws.maximized = main.is_maximized().unwrap_or(false);
            let cur = if main.is_minimized().unwrap_or(false) {
                *shell.last_rect.lock().unwrap()
            } else {
                read_rect(&main)
            };
            if let Some(r) = cur {
                ws.main = Some(r);
            }
        }
    }
    drop(ws);
    remember_island(app);
    let ws = shell.state.lock().unwrap();
    let _ = ws.save(&shell.state_path);
}

fn note_geometry(app: &AppHandle) {
    let shell = app.state::<Shell>();
    let Some(main) = app.get_webview_window("main") else { return };
    if shell.mini.load(Ordering::SeqCst) {
        return;
    }
    if main.is_minimized().unwrap_or(false)
        || main.is_maximized().unwrap_or(false)
        || main.is_fullscreen().unwrap_or(false)
    {
        return;
    }
    if let Some(r) = read_rect(&main) {
        if r.width >= 200 && r.height >= 150 {
            *shell.last_rect.lock().unwrap() = Some(r);
        }
    }
}

fn apply_mini(app: &AppHandle, on: bool) {
    let shell = app.state::<Shell>();
    let Some(main) = app.get_webview_window("main") else { return };
    if on {
        if shell.mini_saved.lock().unwrap().is_some() {
            return;
        }
        let was_max = main.is_maximized().unwrap_or(false);
        if was_max {
            let _ = main.unmaximize();
            std::thread::sleep(Duration::from_millis(80));
        }
        let rect = read_rect(&main)
            .or_else(|| *shell.last_rect.lock().unwrap())
            .unwrap_or(Rect {
                x: 100,
                y: 100,
                width: 1360,
                height: 890,
            });
        *shell.mini_saved.lock().unwrap() = Some((rect, was_max));
        shell.mini.store(true, Ordering::SeqCst);
        let _ = main.set_min_size(Some(LogicalSize::new(360.0, 200.0)));
        let _ = main.set_size(LogicalSize::new(480.0, 260.0));
        let _ = main.set_always_on_top(true);
    } else {
        let saved = shell.mini_saved.lock().unwrap().take();
        shell.mini.store(false, Ordering::SeqCst);
        let _ = main.set_always_on_top(false);
        let _ = main.set_min_size(Some(LogicalSize::new(780.0, 580.0)));
        if let Some((rect, was_max)) = saved {
            let _ = main.set_size(PhysicalSize::new(rect.width, rect.height));
            let _ = main.set_position(PhysicalPosition::new(rect.x, rect.y));
            *shell.last_rect.lock().unwrap() = Some(rect);
            if was_max {
                let _ = main.maximize();
            }
        }
    }
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(0x08000000)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

fn click_main_button(app: &AppHandle, element_js: &str) {
    if let Some(main) = app.get_webview_window("main") {
        let script = format!(
            "(() => {{ try {{ const b = {element_js}; if (b) b.click(); }} catch (e) {{}} }})()"
        );
        let _ = main.eval(&script);
    }
}

#[tauri::command]
fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
fn open_track(id: String) -> Result<(), String> {
    if !playback::valid_id(&id) {
        return Err("Invalid track".into());
    }
    open_url(&format!("https://music.youtube.com/watch?v={id}"))
}

#[tauri::command]
fn open_release() -> Result<(), String> {
    open_url(RELEASES_URL)
}

#[tauri::command]
fn set_mini(app: AppHandle, on: bool) {
    apply_mini(&app, on);
}

#[tauri::command]
fn update_island(app: AppHandle, payload: Value) {
    let shell = app.state::<Shell>();
    let enabled = payload.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    *shell.island_payload.lock().unwrap() = Some(payload);
    shell.island_enabled.store(enabled, Ordering::SeqCst);
    sync_island(&app);
}

#[tauri::command]
fn island_control(app: AppHandle, action: String, value: Option<f64>) -> Result<(), String> {
    let shell = app.state::<Shell>();
    if !shell.island_visible.load(Ordering::SeqCst) {
        return Err("island is hidden".to_string());
    }
    if action == "restore" {
        let _ = shell;
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.unminimize();
            let _ = main.show();
            let _ = main.set_focus();
        }
        sync_island(&app);
        return Ok(());
    }
    let clean: Option<f64> = match action.as_str() {
        "seek" => match value {
            Some(v) if v.is_finite() && (0.0..=1.0).contains(&v) => Some(v),
            _ => return Err("invalid seek value".to_string()),
        },
        "previous" | "toggle" | "next" | "louder" | "quieter" => value.filter(|v| v.is_finite()),
        _ => return Err("unknown action".to_string()),
    };
    if let Some(main) = app.get_webview_window("main") {
        main.emit("island-action", json!({"action": action, "value": clean}))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn run() {
    // Match the Electron layout: %APPDATA%/Stillwave/music-cache.
    let data_dir = paths::data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    if std::env::var_os("STILLWAVE_CACHE").is_none() {
        std::env::set_var("STILLWAVE_CACHE", data_dir.join("music-cache"));
    }
    let cache_dir = paths::cache_dir(&data_dir);
    let _ = std::fs::create_dir_all(&cache_dir);

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));
    let legacy = paths::legacy_cache_candidates(&data_dir, exe_dir.as_deref());
    let _ = paths::migrate_legacy_cache(&cache_dir, &legacy);

    let state_path = state::state_path(&data_dir);
    let mut ws = state::WindowState::load(&state_path);
    if state::migrate_legacy_state(&[data_dir.clone()], &mut ws) {
        let _ = ws.save(&state_path);
    }

    let base_port = paths::default_port();
    let key = std::env::var("STILLWAVE_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let (port, listener, playback) = match tauri::async_runtime::block_on(async {
        let mut last_err: Option<std::io::Error> = None;
        let mut bound = None;
        for offset in 0..10u16 {
            let p = base_port.saturating_add(offset);
            match tokio::net::TcpListener::bind(("127.0.0.1", p)).await {
                Ok(l) => {
                    bound = Some((p, l));
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let (port, listener) = bound.ok_or_else(|| last_err.unwrap_or_else(|| std::io::Error::other("no free port")))?;
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .read_timeout(Duration::from_secs(9))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36")
            .build()
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        let playback = playback::Playback::new(
            cache_dir.clone(),
            true,
            client.clone(),
            source::default_resolve(),
            source::default_download(client),
        );
        Ok::<_, std::io::Error>((port, listener, playback))
    }) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Stillwave couldn't start: {e}");
            return;
        }
    };
    let api = Arc::new(server::AppState {
        playback,
        cache: cache_dir.clone(),
        key: key.clone(),
        desktop: true,
    });
    let router = server::router(api.clone());
    tauri::async_runtime::spawn(async move {
        source::prime_resolver();
        if let Err(e) = axum::serve(listener, router).await {
            eprintln!("Stillwave service stopped: {e}");
        }
    });

    let main_script = init_script(port, &key);

    let shell = Shell {
        state_path: state_path.clone(),
        api: api.clone(),
        port,
        last_rect: Mutex::new(ws.main),
        state: Mutex::new(ws.clone()),
        mini_saved: Mutex::new(None),
        mini: AtomicBool::new(false),
        island_payload: Mutex::new(None),
        island_enabled: AtomicBool::new(false),
        island_placed: AtomicBool::new(false),
        island_visible: AtomicBool::new(false),
        island_pending: AtomicBool::new(false),
        low_memory: AtomicBool::new(false),
        island_worker: tokio::sync::Mutex::new(()),
    };
    let _ = shell.port;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.unminimize();
                let _ = main.show();
                let _ = main.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(shell)
        .invoke_handler(tauri::generate_handler![
            app_version,
            open_release,
            open_track,
            set_mini,
            update_island,
            island_control
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Sidecar lookup: the bundled yt-dlp sits next to the exe
            // (externalBin) or under resources/binaries in some layouts.
            if std::env::var_os("STILLWAVE_YTDLP").is_none() {
                let mut candidates: Vec<PathBuf> = Vec::new();
                if let Ok(res) = app.path().resource_dir() {
                    candidates.push(res.join("yt-dlp.exe"));
                    candidates.push(res.join("binaries").join("yt-dlp-x86_64-pc-windows-msvc.exe"));
                }
                if let Some(dir) = exe_dir.clone() {
                    candidates.push(dir.join("yt-dlp.exe"));
                }
                if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
                    std::env::set_var("STILLWAVE_YTDLP", found);
                }
            }

            // ---- native menu
            let import_item = MenuItemBuilder::with_id("import", "Import playlist\u{2026}")
                .accelerator("CmdOrCtrl+O")
                .build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "Quit Stillwave")
                .accelerator("CmdOrCtrl+Q")
                .build(app)?;
            let reload_item = MenuItemBuilder::with_id("reload", "Reload")
                .accelerator("CmdOrCtrl+R")
                .build(app)?;
            let fullscreen_item = MenuItemBuilder::with_id("fullscreen", "Toggle Full Screen")
                .accelerator("F11")
                .build(app)?;
            let updates_item = MenuItemBuilder::with_id("updates", "Check for Updates\u{2026}").build(app)?;
            let about_item = MenuItemBuilder::with_id("about", "About Stillwave").build(app)?;

            let file_menu = SubmenuBuilder::new(app, "Stillwave")
                .item(&import_item)
                .separator()
                .item(&quit_item)
                .build()?;
            let edit_menu = SubmenuBuilder::new(app, "Edit")
                .cut()
                .copy()
                .paste()
                .select_all()
                .build()?;
            let view_menu = SubmenuBuilder::new(app, "View")
                .item(&reload_item)
                .item(&fullscreen_item)
                .build()?;
            let help_menu = SubmenuBuilder::new(app, "Help")
                .item(&updates_item)
                .item(&about_item)
                .build()?;
            let menu = MenuBuilder::new(app)
                .items(&[&file_menu, &edit_menu, &view_menu, &help_menu])
                .build()?;
            app.set_menu(menu)?;

            // ---- main window
            // Optional relocation of the WebView2 profile folder
            // (STILLWAVE_WEBVIEW_DATA); by default Tauri uses
            // %LOCALAPPDATA%\com.stillwave.desktop.
            let webview_data = std::env::var_os("STILLWAVE_WEBVIEW_DATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from);
            let mut main_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Stillwave")
                .inner_size(1360.0, 890.0)
                .min_inner_size(780.0, 580.0)
                .background_color(Color(250, 250, 250, 255))
                .center()
                .visible(false)
                .additional_browser_args(BROWSER_ARGS)
                .initialization_script(&main_script);
            if let Some(dir) = &webview_data {
                main_builder = main_builder.data_directory(dir.join("main"));
            }
            let main = main_builder.build()?;
            {
                let monitors = main.available_monitors().unwrap_or_default();
                let screens: Vec<(i32, i32, u32, u32)> = monitors
                    .iter()
                    .map(|m| {
                        let p = m.position();
                        let s = m.size();
                        (p.x, p.y, s.width, s.height)
                    })
                    .collect();
                let shell = handle.state::<Shell>();
                let ws = shell.state.lock().unwrap().clone();
                if let Some(r) = ws.usable_main(&screens) {
                    let _ = main.set_size(PhysicalSize::new(r.width, r.height));
                    let _ = main.set_position(PhysicalPosition::new(r.x, r.y));
                }
                let _ = main.show();
                if ws.maximized {
                    let _ = main.maximize();
                }
            }

            // The island window is created on demand by `reconcile_island`
            // when the main window is minimized, and closed again on restore.

            let a = handle.clone();
            main.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { .. } => {
                    capture_state(&a);
                    a.exit(0);
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    note_geometry(&a);
                    sync_island(&a);
                }
                WindowEvent::Destroyed => capture_state(&a),
                _ => {}
            });

            Ok(())
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "import" => {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.unminimize();
                    let _ = main.show();
                    let _ = main.set_focus();
                }
                // Click the renderer's own "Import playlist" button.
                click_main_button(
                    app,
                    "([...document.querySelectorAll('button')].find(b => (b.textContent || '').trim() === 'Import playlist') || null)",
                );
            }
            "quit" => {
                capture_state(app);
                app.exit(0);
            }
            "reload" => {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.eval("window.location.reload()");
                }
            }
            "fullscreen" => {
                if let Some(main) = app.get_webview_window("main") {
                    let on = main.is_fullscreen().unwrap_or(false);
                    let _ = main.set_fullscreen(!on);
                }
            }
            "updates" => {
                let _ = open_url(RELEASES_URL);
            }
            "about" => {
                use tauri_plugin_dialog::DialogExt;
                let version = app.package_info().version.to_string();
                app.dialog()
                    .message(format!(
                        "Stillwave {version}\nA quiet desktop music player with synced lyrics.\n\nRust + Tauri 2 build. Playback is powered by yt-dlp and the local Stillwave service on 127.0.0.1."
                    ))
                    .title("About Stillwave")
                    .show(|_| {});
            }
            _ => {}
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Stillwave failed to start: {e}");
            return;
        }
    };

    app.run(|handle, event| match event {
        RunEvent::ExitRequested { .. } | RunEvent::Exit => {
            capture_state(handle);
        }
        _ => {}
    });
}
