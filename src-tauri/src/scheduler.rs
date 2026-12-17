use crate::engine::DownloadManager;
use chrono::Local;
use tokio::time::Duration;

fn parse_hhmm(s: &str) -> Option<u32> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let h: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    if h < 24 && m < 60 {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn is_within_window(now_min: u32, start_min: u32, stop_min: u32) -> bool {
    if start_min == stop_min {
        return true;
    }
    if start_min < stop_min {
        now_min >= start_min && now_min < stop_min
    } else {
        // Overnight window (e.g. 23:00 -> 07:00)
        now_min >= start_min || now_min < stop_min
    }
}

/// Background scheduler that automatically starts/pauses downloads according to QueueConfig.
pub fn start_scheduler(mgr: DownloadManager) {
    tauri::async_runtime::spawn(async move {
        let mut last_in_window: Option<bool> = None;
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let cfg = mgr.get_queue_config().await;
            if !cfg.schedule_enabled {
                last_in_window = None;
                continue;
            }

            let (Some(start_m), Some(stop_m)) =
                (parse_hhmm(&cfg.start_time), parse_hhmm(&cfg.stop_time))
            else {
                continue;
            };

            let now = Local::now();
            let now_m = now.format("%H").to_string().parse::<u32>().unwrap_or(0) * 60
                + now.format("%M").to_string().parse::<u32>().unwrap_or(0);

            let in_window = is_within_window(now_m, start_m, stop_m);
            if last_in_window != Some(in_window) {
                last_in_window = Some(in_window);
                if in_window {
                    let _ = mgr.resume_all().await;
                } else {
                    let _ = mgr.pause_all().await;
                }
            }
        }
    });
}
