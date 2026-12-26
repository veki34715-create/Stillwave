//! Minimal Discord RPC "Listening" presence over the local IPC named pipe
//! (port of the pypresence usage in `server.py::activity`).

use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Duration;
use tokio::sync::Mutex;

struct Conn {
    client: String,
    #[cfg(windows)]
    pipe: tokio::net::windows::named_pipe::NamedPipeClient,
}

static CONN: OnceLock<Mutex<Option<Conn>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<Conn>> {
    CONN.get_or_init(|| Mutex::new(None))
}

/// Drop the current Discord connection (clears the activity).
pub async fn clear() {
    let mut guard = slot().lock().await;
    guard.take();
}

/// Show "Listening to <title> — <artist>" in Discord. `title` empty clears.
pub async fn set_activity(client: &str, title: &str, artist: &str, pid: u32) -> Result<(), String> {
    if client.is_empty() || title.is_empty() {
        clear().await;
        return Ok(());
    }
    let conn = connect(client).await?;
    send_activity(conn, title, artist, pid).await
}

#[cfg(windows)]
mod ipc {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

    async fn write_frame(pipe: &mut NamedPipeClient, op: u32, payload: &Value) -> Result<(), String> {
        let data = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let mut frame = Vec::with_capacity(8 + data.len());
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(data.len() as u32).to_le_bytes());
        frame.extend_from_slice(&data);
        pipe.write_all(&frame).await.map_err(|e| e.to_string())?;
        pipe.flush().await.map_err(|e| e.to_string())
    }

    async fn read_frame(pipe: &mut NamedPipeClient) -> Result<(u32, Value), String> {
        let mut head = [0u8; 8];
        pipe.read_exact(&mut head).await.map_err(|e| e.to_string())?;
        let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if len > 4 * 1024 * 1024 {
            return Err("Discord frame too large".to_string());
        }
        let mut body = vec![0u8; len];
        pipe.read_exact(&mut body).await.map_err(|e| e.to_string())?;
        let value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        Ok((op, value))
    }

    pub async fn connect(client: &str) -> Result<Conn, String> {
        let mut guard = slot().lock().await;
        if let Some(c) = guard.as_ref() {
            if c.client == client {
                // Re-open per call from the stored pipe is not possible; the
                // stored connection is consumed by the caller below.
            }
        }
        if let Some(conn) = guard.take() {
            if conn.client == client {
                return Ok(conn);
            }
        }
        let mut pipe = None;
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            if let Ok(Ok(p)) = tokio::time::timeout(
                Duration::from_secs(3),
                async { ClientOptions::new().open(&path) },
            )
            .await
            {
                pipe = Some(p);
                break;
            }
        }
        let mut pipe = pipe.ok_or_else(|| "Discord is not running".to_string())?;
        write_frame(&mut pipe, 0, &json!({"v": 1, "client_id": client})).await?;
        let (op, frame) = tokio::time::timeout(Duration::from_secs(5), read_frame(&mut pipe))
            .await
            .map_err(|_| "Discord handshake timed out".to_string())??;
        if op == 3 {
            return Err(format!("Discord rejected the client id: {frame}"));
        }
        Ok(Conn {
            client: client.to_string(),
            pipe,
        })
    }

    pub async fn send_activity(
        mut conn: Conn,
        title: &str,
        artist: &str,
        pid: u32,
    ) -> Result<(), String> {
        let short = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        let mut activity = json!({"type": 2, "details": short(title, 100)});
        if !artist.is_empty() {
            activity["state"] = json!(short(artist, 100));
        }
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {"pid": pid, "activity": activity},
            "nonce": uuid::Uuid::new_v4().to_string(),
        });
        match tokio::time::timeout(Duration::from_secs(6), write_frame(&mut conn.pipe, 1, &payload)).await {
            Ok(Ok(())) => {
                *slot().lock().await = Some(conn);
                Ok(())
            }
            _ => Err("Discord unavailable".to_string()),
        }
    }
}

#[cfg(windows)]
use ipc::{connect, send_activity};

#[cfg(not(windows))]
async fn connect(_client: &str) -> Result<Conn, String> {
    Err("Discord is only supported on Windows".to_string())
}

#[cfg(not(windows))]
async fn send_activity(_conn: Conn, _title: &str, _artist: &str, _pid: u32) -> Result<(), String> {
    Err("Discord is only supported on Windows".to_string())
}
