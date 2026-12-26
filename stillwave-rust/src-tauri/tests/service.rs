use stillwave_lib::playback::{DownloadFn, Playback, ResolveFn};
use stillwave_lib::server::{self, AppState};
use std::sync::Arc;

const KEY: &str = "integration-key-123";
const SONG: &str = "ABC12345678";

fn stub_resolver() -> ResolveFn {
    Arc::new(|_id| Box::pin(async { Err("offline".to_string()) }))
}

fn stub_downloader() -> DownloadFn {
    Arc::new(|_job| Box::pin(async { Err("offline".to_string()) }))
}

async fn start(desktop: bool) -> (String, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().to_path_buf();
    let pb = Playback::new(
        cache.clone(),
        desktop,
        reqwest::Client::new(),
        stub_resolver(),
        stub_downloader(),
    );
    let state: server::Shared = Arc::new(AppState {
        playback: pb,
        cache,
        key: KEY.to_string(),
        desktop,
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = server::router(state);
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), dir)
}

#[tokio::test]
async fn root_requires_key_and_reports_readiness() {
    let (base, _dir) = start(false).await;
    let client = reqwest::Client::new();

    let denied = client.get(format!("{base}/")).send().await.unwrap();
    assert_eq!(denied.status(), 403);
    assert_eq!(denied.headers()["access-control-allow-origin"], "*");
    assert_eq!(denied.json::<serde_json::Value>().await.unwrap(), serde_json::json!({}));

    let ok = client
        .get(format!("{base}/"))
        .header("x-stillwave", KEY)
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
    assert_eq!(ok.headers()["x-stillwave-ready"], KEY);
    let body: serde_json::Value = ok.json().await.unwrap();
    assert_eq!(body["ok"], true);
    assert_eq!(body["service"], "stillwave");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn storage_snapshot_and_clear_keep_current_song() {
    let (base, dir) = start(false).await;
    std::fs::write(dir.path().join(format!("{SONG}.webm")), b"12345").unwrap();
    let client = reqwest::Client::new();

    let snap = client
        .get(format!("{base}/api/storage"))
        .header("x-stillwave", KEY)
        .send()
        .await
        .unwrap();
    assert_eq!(snap.status(), 200);
    let body: serde_json::Value = snap.json().await.unwrap();
    assert_eq!(body["songs"], 1);
    assert_eq!(body["bytes"], 5);

    let cleared = client
        .post(format!("{base}/api/storage/clear?keep={SONG}"))
        .header("x-stillwave", KEY)
        .send()
        .await
        .unwrap();
    assert_eq!(cleared.status(), 200);
    let body: serde_json::Value = cleared.json().await.unwrap();
    assert_eq!(body["songs"], 1);
    assert!(dir.path().join(format!("{SONG}.webm")).exists());
}

#[tokio::test]
async fn validation_errors_match_contract() {
    let (base, _dir) = start(false).await;
    let client = reqwest::Client::new();
    let get = |path: &str| {
        client
            .get(format!("{base}{path}"))
            .header("x-stillwave", KEY)
            .send()
    };

    let res = get("/api/search?q=").await.unwrap();
    assert_eq!(res.status(), 422);
    let body: serde_json::Value = res.json().await.unwrap();
    assert_eq!(body["detail"], "q must be 1..150 characters");

    let res = get("/api/detail/nope/xyz").await.unwrap();
    assert_eq!(res.status(), 400);
    assert_eq!(
        res.json::<serde_json::Value>().await.unwrap(),
        serde_json::json!({"detail": ""})
    );

    let res = get("/api/detail/artist/bad%20id").await.unwrap();
    assert_eq!(res.status(), 400);

    let res = get("/api/warm/abc").await.unwrap();
    assert_eq!(res.status(), 400);

    let res = get("/api/audio/abc").await.unwrap();
    assert_eq!(res.status(), 400);

    let res = client
        .post(format!("{base}/api/import"))
        .header("x-stillwave", KEY)
        .json(&serde_json::json!({"url": "not a link"}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 422);
    let body: serde_json::Value = res.json().await.unwrap();
    assert_eq!(
        body["detail"],
        "Couldn\u{2019}t read this playlist. Use the full HTTPS link to a public Spotify, YouTube, Apple Music or SoundCloud playlist."
    );

    let res = client
        .post(format!("{base}/api/presence"))
        .header("x-stillwave", KEY)
        .json(&serde_json::json!({"client": "", "title": "", "artist": ""}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);
    assert_eq!(res.json::<serde_json::Value>().await.unwrap(), serde_json::json!({}));
}

#[tokio::test]
async fn audio_streams_full_and_partial_without_key() {
    let (base, dir) = start(true).await;
    std::fs::write(dir.path().join(format!("{SONG}.webm")), b"0123456789").unwrap();
    let client = reqwest::Client::new();
    let url = format!("{base}/api/audio/{SONG}");

    let full = client.get(&url).send().await.unwrap();
    assert_eq!(full.status(), 200);
    assert_eq!(full.headers()["content-type"], "audio/webm");
    assert_eq!(full.headers()["accept-ranges"], "bytes");
    assert_eq!(full.headers()["content-length"], "10");
    assert_eq!(full.bytes().await.unwrap().as_ref(), b"0123456789");

    let part = client
        .get(&url)
        .header("range", "bytes=2-5")
        .send()
        .await
        .unwrap();
    assert_eq!(part.status(), 206);
    assert_eq!(part.headers()["content-range"], "bytes 2-5/10");
    assert_eq!(part.headers()["content-length"], "4");
    assert_eq!(part.bytes().await.unwrap().as_ref(), b"2345");

    let open = client
        .get(&url)
        .header("range", "bytes=7-")
        .send()
        .await
        .unwrap();
    assert_eq!(open.status(), 206);
    assert_eq!(open.headers()["content-range"], "bytes 7-9/10");
    assert_eq!(open.bytes().await.unwrap().as_ref(), b"789");

    let beyond = client
        .get(&url)
        .header("range", "bytes=50-60")
        .send()
        .await
        .unwrap();
    assert_eq!(beyond.status(), 416);
    assert_eq!(beyond.headers()["content-range"], "bytes */10");

    let head = client.head(&url).send().await.unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["content-length"], "10");
    assert!(head.bytes().await.unwrap().is_empty());
}
