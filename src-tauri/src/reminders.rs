//! Trên Android hệ thống giữ lịch nhắc, nên vẫn báo khi ứng dụng đã đóng.

use chrono::{Local, NaiveDateTime, TimeZone};
use tauri::AppHandle;
use tauri_plugin_notification::{NotificationExt, PermissionState, Schedule};

use crate::store::{DUE_FORMAT, State};

/// Đặt lại toàn bộ lịch theo danh sách nhiệm vụ. Chạy ở luồng riêng vì hỏi quyền sẽ chờ người dùng.
pub fn sync(app: &AppHandle, state: &State) {
    let (app, state) = (app.clone(), state.clone());
    std::thread::spawn(move || {
        if let Err(e) = apply(&app, &state) {
            eprintln!("Không đặt được lịch nhắc: {e}");
        }
    });
}

fn apply(app: &AppHandle, state: &State) -> tauri_plugin_notification::Result<()> {
    // Hai lần đồng bộ chồng nhau có thể đặt lại lịch của việc vừa xong.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let notes = app.notification();
    let finished: Vec<i32> = state.tasks.iter().filter(|t| t.done && t.due.is_some()).map(|t| t.id as i32).collect();
    if !finished.is_empty() {
        notes.cancel(finished)?;
    }
    let now = Local::now();
    let waiting: Vec<_> = state.tasks.iter().filter(|t| !t.done && !t.notified).filter_map(|t| {
        let due = NaiveDateTime::parse_from_str(t.due.as_deref()?, DUE_FORMAT).ok()?;
        Some((t, Local.from_local_datetime(&due).earliest().filter(|d| *d > now)?))
    }).collect();
    if waiting.is_empty() {
        return Ok(());
    }
    if notes.permission_state()? != PermissionState::Granted {
        notes.request_permission()?;
    }
    for (task, due) in waiting {
        let Ok(date) = time::OffsetDateTime::from_unix_timestamp(due.timestamp()) else { continue };
        notes.builder().id(task.id as i32).title(&state.settings.navi_name).body(&task.title).auto_cancel()
            .schedule(Schedule::At { date, repeating: false, allow_while_idle: true }).show()?;
    }
    Ok(())
}
