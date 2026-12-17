use crate::engine::DownloadManager;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle, mgr: DownloadManager) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, "tray_open", "Aç (VeloDM)", true, None::<&str>)?;
    let pause_all_item =
        MenuItem::with_id(app, "tray_pause_all", "Tümünü Duraklat", true, None::<&str>)?;
    let resume_all_item =
        MenuItem::with_id(app, "tray_resume_all", "Tümünü Devam Et", true, None::<&str>)?;

    let lim_unlimited =
        MenuItem::with_id(app, "limit_0", "Sınırsız", true, None::<&str>)?;
    let lim_1m = MenuItem::with_id(app, "limit_1", "1 MB/s", true, None::<&str>)?;
    let lim_2m = MenuItem::with_id(app, "limit_2", "2 MB/s", true, None::<&str>)?;
    let lim_5m = MenuItem::with_id(app, "limit_5", "5 MB/s", true, None::<&str>)?;
    let lim_10m = MenuItem::with_id(app, "limit_10", "10 MB/s", true, None::<&str>)?;

    let speed_submenu = Submenu::with_items(
        app,
        "Hız Sınırı",
        true,
        &[&lim_unlimited, &lim_1m, &lim_2m, &lim_5m, &lim_10m],
    )?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Çıkış", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &open_item,
            &sep1,
            &pause_all_item,
            &resume_all_item,
            &speed_submenu,
            &sep2,
            &quit_item,
        ],
    )?;

    let mgr_menu = mgr.clone();

    let mut builder = TrayIconBuilder::with_id("velodm-tray")
        .menu(&menu)
        .tooltip("VeloDM — Download Manager")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            match id {
                "tray_open" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.unminimize();
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
                "tray_pause_all" => {
                    let m = mgr_menu.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = m.pause_all().await;
                    });
                }
                "tray_resume_all" => {
                    let m = mgr_menu.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = m.resume_all().await;
                    });
                }
                "limit_0" | "limit_1" | "limit_2" | "limit_5" | "limit_10" => {
                    let mb: u64 = match id {
                        "limit_1" => 1,
                        "limit_2" => 2,
                        "limit_5" => 5,
                        "limit_10" => 10,
                        _ => 0,
                    };
                    let bps = mb * 1024 * 1024;
                    let m = mgr_menu.clone();
                    let app_c = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Ok(settings) = m.set_global_speed_limit(bps).await {
                            let _ = app_c.emit("settings-updated", &settings);
                        }
                    });
                }
                "tray_quit" => {
                    let m = mgr_menu.clone();
                    let app_c = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = m.pause_all().await;
                        tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
                        app_c.exit(0);
                    });
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
