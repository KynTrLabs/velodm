#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! VeloDM Native Messaging Host for Chrome / Edge / Brave / Firefox / Zen Browser.
//! Speaks the standard Native Messaging protocol (4-byte LE uint32 length + UTF-8 JSON)
//! over stdin/stdout, wakes up VeloDM cleanly outside the browser's Windows Job Object,
//! and relays messages to VeloDM's local token-authenticated HTTP bridge.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Deserialize)]
struct BridgeInfo {
    port: u16,
    token: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct NativeRequest {
    action: String, // "ping" | "download" | "media"
    #[serde(default)]
    payload: Value,
}

fn read_bridge_info() -> Option<BridgeInfo> {
    let path = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VeloDM")
        .join("bridge.json");
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn find_velodm_exe() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(self_exe) = std::env::current_exe() {
        if let Some(dir) = self_exe.parent() {
            candidates.push(dir.join("velodm.exe"));
        }
    }
    if let Some(local_app_data) = dirs::data_local_dir() {
        candidates.push(local_app_data.join("VeloDM").join("velodm.exe"));
        candidates.push(local_app_data.join("Programs").join("VeloDM").join("velodm.exe"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(PathBuf::from(program_files).join("VeloDM").join("velodm.exe"));
    }
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

async fn is_bridge_alive(client: &reqwest::Client, info: &BridgeInfo) -> bool {
    let url = format!("http://127.0.0.1:{}/health", info.port);
    matches!(client.get(url).send().await, Ok(r) if r.status().is_success())
}

/// Launch `velodm.exe` completely detached from Firefox/Zen/Chrome's Windows Job Object
/// so closing the native host never terminates VeloDM.
fn spawn_velodm_isolated(exe: &PathBuf) -> bool {
    let work_dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x01000000;
        const DETACHED_PROCESS: u32 = 0x00000008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        // 1. Try launching via Windows Desktop Shell (`explorer.exe`), which delegates
        //    execution to the already-running desktop explorer outside the browser's Job Object!
        if std::process::Command::new("explorer.exe")
            .arg(exe)
            .current_dir(&work_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
        {
            return true;
        }

        // 2. Fallback: Direct launch with CREATE_BREAKAWAY_FROM_JOB | DETACHED_PROCESS
        if std::process::Command::new(exe)
            .current_dir(&work_dir)
            .creation_flags(
                CREATE_BREAKAWAY_FROM_JOB | DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
            )
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
        {
            return true;
        }

        // 3. Last resort: Detached without breakaway
        std::process::Command::new(exe)
            .current_dir(&work_dir)
            .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new(exe)
            .current_dir(&work_dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }
}

/// Wake up VeloDM if it is not currently running and wait up to 8 seconds for its HTTP bridge.
async fn ensure_velodm_running(client: &reqwest::Client) -> Option<(BridgeInfo, bool)> {
    if let Some(info) = read_bridge_info() {
        if is_bridge_alive(client, &info).await {
            return Some((info, false));
        }
    }

    let exe = find_velodm_exe()?;
    if !spawn_velodm_isolated(&exe) {
        return None;
    }

    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if let Some(info) = read_bridge_info() {
            if is_bridge_alive(client, &info).await {
                return Some((info, true));
            }
        }
    }
    None
}

fn read_native_message() -> io::Result<Option<Value>> {
    let mut len_buf = [0u8; 4];
    match io::stdin().read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > 10 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid native message length",
        ));
    }
    let mut buf = vec![0u8; len];
    io::stdin().read_exact(&mut buf)?;
    let val: Value = serde_json::from_slice(&buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(val))
}

fn write_native_message(val: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(val)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let len = (bytes.len() as u32).to_le_bytes();
    let mut stdout = io::stdout().lock();
    stdout.write_all(&len)?;
    stdout.write_all(&bytes)?;
    stdout.flush()
}

fn main() {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    else {
        return;
    };

    while let Ok(Some(raw)) = read_native_message() {
        let resp = match serde_json::from_value::<NativeRequest>(raw) {
            Ok(req) => rt.block_on(handle_request(&client, req)),
            Err(e) => json!({ "ok": false, "error": format!("Malformed request: {}", e) }),
        };
        if write_native_message(&resp).is_err() {
            break;
        }
    }
}

async fn handle_request(client: &reqwest::Client, req: NativeRequest) -> Value {
    match req.action.as_str() {
        "ping" => {
            let Some(info) = read_bridge_info() else {
                return json!({ "ok": false, "connected": false });
            };
            let base = format!("http://127.0.0.1:{}", info.port);
            match client.get(format!("{}/health", base)).send().await {
                Ok(r) if r.status().is_success() => {
                    let body = r.json::<Value>().await.unwrap_or_else(|_| json!({}));
                    json!({ "ok": true, "connected": true, "port": info.port, "health": body })
                }
                _ => json!({ "ok": false, "connected": false }),
            }
        }
        "download" | "media" => {
            let Some((info, woke_up)) = ensure_velodm_running(client).await else {
                return json!({
                    "ok": false,
                    "connected": false,
                    "error": "VeloDM could not be started or bridge did not respond."
                });
            };
            let endpoint = if req.action == "media" {
                "/api/media"
            } else {
                "/api/download"
            };
            let url = format!("http://127.0.0.1:{}{}", info.port, endpoint);
            match client
                .post(url)
                .header("X-VeloDM-Token", &info.token)
                .json(&req.payload)
                .send()
                .await
            {
                Ok(r) => {
                    let ok = r.status().is_success();
                    let body = r.json::<Value>().await.unwrap_or_else(|_| json!({}));
                    json!({ "ok": ok, "woke_up": woke_up, "response": body })
                }
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            }
        }
        other => json!({ "ok": false, "error": format!("Unknown action: {}", other) }),
    }
}
