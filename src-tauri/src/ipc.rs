use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener as StdUnixListener, UnixStream as StdUnixStream};
use std::path::PathBuf;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as TokioBufReader};
use tokio::net::UnixListener;

pub const CMD_TOGGLE: &str = "toggle";
pub const CMD_START: &str = "start";
pub const CMD_STOP: &str = "stop";
pub const CMD_CANCEL: &str = "cancel";
pub const CMD_STATUS: &str = "status";

pub fn socket_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(runtime_dir).join("voxl.sock");
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    PathBuf::from(format!("/tmp/voxl-{user}.sock"))
}

/// Sends a single command synchronously to the running VoxL daemon.
/// Called from `main.rs` BEFORE initializing Tauri/WebView for near-instant CLI execution.
pub fn send_cli_command(cmd: &str) -> Result<String, String> {
    let path = socket_path();
    let mut stream = StdUnixStream::connect(&path).map_err(|e| {
        format!(
            "VoxL is not running or socket '{}' is unavailable: {e}",
            path.display()
        )
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    stream
        .write_all(format!("{cmd}\n").as_bytes())
        .map_err(|e| format!("Failed to send command: {e}"))?;
    stream
        .flush()
        .map_err(|e| format!("Failed to flush command: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader
        .read_line(&mut response)
        .map_err(|e| format!("Failed to read response: {e}"))?;
    Ok(response.trim().to_string())
}

pub fn cleanup_socket() {
    let path = socket_path();
    if path.exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn start_server<F, Fut>(handler: F) -> Result<(), String>
where
    F: Fn(String) -> Fut + Send + Sync + Clone + 'static,
    Fut: std::future::Future<Output = String> + Send + 'static,
{
    let path = socket_path();
    if path.exists() {
        // If another instance is actively listening, do not clobber its socket.
        if StdUnixStream::connect(&path).is_ok() {
            return Err(format!("Another VoxL instance is already listening on {}", path.display()));
        }
        let _ = fs::remove_file(&path);
    }

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let std_listener = StdUnixListener::bind(&path)
        .map_err(|e| format!("Failed to bind {}: {e}", path.display()))?;
    std_listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to set socket non-blocking: {e}"))?;

    tauri::async_runtime::spawn(async move {
        let listener = match UnixListener::from_std(std_listener) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[VoxL IPC] Failed to register socket with async runtime: {e}");
                return;
            }
        };
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let handler = handler.clone();
                    tokio::spawn(async move {
                        let (reader, mut writer) = stream.into_split();
                        let mut lines = TokioBufReader::new(reader).lines();
                        if let Ok(Some(line)) = lines.next_line().await {
                            let cmd = line.trim().to_lowercase();
                            let reply = handler(cmd).await;
                            let _ = writer.write_all(format!("{reply}\n").as_bytes()).await;
                        }
                    });
                }
                Err(e) => {
                    eprintln!("[VoxL IPC] Accept error: {e}");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    });

    Ok(())
}
