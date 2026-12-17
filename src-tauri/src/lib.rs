pub mod autostart;
pub mod bridge;
pub mod clipboard;
pub mod commands;
pub mod db;
pub mod engine;
pub mod media;
pub mod models;
pub mod notify;
pub mod scheduler;
pub mod tray;

use crate::db::Database;
use crate::engine::DownloadManager;
use std::io::Write;
use std::path::PathBuf;
use tauri::{Emitter, Manager, WindowEvent};

pub fn log_file_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VeloDM")
        .join("velodm.log")
}

pub fn append_log(message: &str) {
    let path = log_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "[{}] {}", ts, message);
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        append_log(&format!("PANIC: {}", info));
        default_hook(info);
    }));
}

/// If another VeloDM instance is already running, ask it to show & focus its window and return true.
fn focus_existing_instance_if_running() -> bool {
    let Some(info) = bridge::read_bridge_info() else {
        return false;
    };

    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return false;
    };

    rt.block_on(async move {
        let Ok(client) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(800))
            .build()
        else {
            return false;
        };

        let health_url = format!("http://127.0.0.1:{}/health", info.port);
        let alive = matches!(client.get(&health_url).send().await, Ok(r) if r.status().is_success());
        if !alive {
            return false;
        }

        let focus_url = format!("http://127.0.0.1:{}/api/focus", info.port);
        let _ = client
            .post(&focus_url)
            .header("X-VeloDM-Token", &info.token)
            .send()
            .await;
        true
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();

    // Always anchor working directory to the executable's directory
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = std::env::set_current_dir(dir);
        }
    }

    // Single-instance guard: if VeloDM is already running (including in tray), focus it and exit cleanly
    if focus_existing_instance_if_running() {
        return;
    }

    let _ = tracing_subscriber::fmt()
        .with_env_filter("velodm=info,info")
        .try_init();

    let db_path = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("VeloDM")
        .join("velodm.db");

    let db = match Database::open(&db_path) {
        Ok(d) => d,
        Err(e) => {
            append_log(&format!("FATAL: Failed to open SQLite database: {}", e));
            return;
        }
    };

    let manager = match DownloadManager::new(db) {
        Ok(m) => m,
        Err(e) => {
            append_log(&format!("FATAL: Failed to initialize DownloadManager: {}", e));
            return;
        }
    };

    let mgr_for_setup = manager.clone();
    let mgr_for_close = manager.clone();
    let pending_incoming = bridge::PendingIncoming::default();
    let pending_for_setup = pending_incoming.clone();

    if let Err(e) = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(manager)
        .manage(pending_incoming)
        .setup(move |app| {
            let handle = app.handle().clone();

            // 1. System tray
            if let Err(e) = tray::setup_tray(&handle, mgr_for_setup.clone()) {
                append_log(&format!("Tray setup warning: {}", e));
            }

            // Hide main window immediately when launched silently at Windows startup (`--minimized`)
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            // 2. Forward ProgressEvents to frontend WebView
            let mut rx = mgr_for_setup.subscribe_progress();
            let emit_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(evt) = rx.recv().await {
                    let _ = emit_handle.emit("download-progress", &evt);
                }
            });

            // 3. Start localhost HTTP/WebSocket browser bridge
            bridge::start_bridge_server(mgr_for_setup.clone(), handle.clone(), pending_for_setup.clone());

            // 4. Start queue scheduler
            scheduler::start_scheduler(mgr_for_setup.clone());

            // 5. Start clipboard URL watcher
            clipboard::start_clipboard_watcher(mgr_for_setup.clone(), handle.clone());

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let mgr = mgr_for_close.clone();
                let should_hide = tauri::async_runtime::block_on(async move {
                    mgr.get_settings().await.minimize_to_tray
                });
                if should_hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::frontend_ready,
            commands::list_downloads,
            commands::probe_download_url,
            commands::add_download,
            commands::pause_download,
            commands::resume_download,
            commands::pause_all_downloads,
            commands::resume_all_downloads,
            commands::cancel_download,
            commands::delete_download,
            commands::set_task_speed_limit,
            commands::refresh_download_url,
            commands::get_settings,
            commands::update_settings,
            commands::get_queue_config,
            commands::update_queue_config,
            commands::check_media_sidecars,
            commands::probe_media_url,
            commands::download_media,
            commands::open_downloaded_file,
            commands::open_in_folder,
        ])
        .run(tauri::generate_context!())
    {
        append_log(&format!("FATAL: Tauri runtime exited with error: {}", e));
    }
}
