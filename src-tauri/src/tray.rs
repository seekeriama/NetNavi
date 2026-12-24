//! Khay hệ thống trên Windows: đóng cửa sổ thì navi vẫn chờ ở đây. Kèm tùy chọn mở cùng Windows.

/// Tham số khi Windows tự mở app: chạy ẩn trong khay.
#[cfg(windows)]
pub const HIDDEN: &str = "--hidden";

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};

    use tauri::{
        AppHandle, Emitter, Manager, Window, WindowEvent,
        menu::{CheckMenuItem, Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    use tauri_plugin_autostart::ManagerExt;
    use tauri_plugin_notification::NotificationExt;

    const ID: &str = "navi";
    static TOLD: AtomicBool = AtomicBool::new(false);

    pub fn build(app: &AppHandle) -> tauri::Result<()> {
        let open = MenuItem::with_id(app, "open", "Mở NetNavi", true, None::<&str>)?;
        let pause = CheckMenuItem::with_id(app, "pause", "Tạm dừng nghe", true, false, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
        let mut tray = TrayIconBuilder::with_id(ID)
            .tooltip("NetNavi")
            .menu(&Menu::with_items(app, &[&open, &pause, &quit])?)
            .show_menu_on_left_click(false)
            .on_menu_event(move |app, event| match event.id.as_ref() {
                "open" => show(app),
                "pause" => crate::wake::pause(app, pause.is_checked().unwrap_or(false)),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    show(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app)?;
        Ok(())
    }

    /// Hiện cửa sổ lên trên cùng một nhịp nhưng không giành bàn phím, để không cắt ngang việc đang gõ.
    pub fn show(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_always_on_top(true);
            let _ = w.set_always_on_top(false);
            let _ = app.emit("navi-shown", true);
        }
    }

    /// Dòng chữ khi rê chuột vào biểu tượng luôn nói đúng micro đang làm gì.
    pub fn tell(app: &AppHandle, state: &str) {
        let text = match state {
            "waiting" => "NetNavi: đang chờ \"OK Navi\"",
            "listening" => "NetNavi: đang nghe câu lệnh",
            "paused" => "NetNavi: tạm dừng, micro đã tắt",
            "off" => "NetNavi: micro đã tắt",
            _ => "NetNavi: chưa nghe được, mở Cài đặt để xem",
        };
        if let Some(tray) = app.tray_by_id(ID) {
            let _ = tray.set_tooltip(Some(text));
        }
    }

    /// Bấm X chỉ thu xuống khay. Muốn tắt hẳn thì chọn Thoát trong khay.
    pub fn on_window(window: &Window, event: &WindowEvent) {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window.hide();
            let _ = window.app_handle().emit("navi-shown", false);
            if !TOLD.swap(true, Ordering::Relaxed) {
                let _ = window.app_handle().notification().builder().title("NetNavi vẫn chạy ở khay hệ thống")
                    .body("Bấm chuột phải vào biểu tượng để tạm dừng nghe hoặc thoát.").show();
            }
        }
    }

    pub fn shown(app: &AppHandle) -> bool {
        app.get_webview_window("main").is_none_or(|w| w.is_visible().unwrap_or(true))
    }

    pub fn autostart(app: &AppHandle) -> bool {
        app.autolaunch().is_enabled().unwrap_or(false)
    }

    pub fn set_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
        if on == autostart(app) {
            return Ok(());
        }
        let auto = app.autolaunch();
        if on { auto.enable() } else { auto.disable() }.map_err(|e| format!("Không đổi được mục mở cùng Windows: {e}"))
    }
}

#[cfg(windows)]
pub use imp::{build, on_window, show, tell};

#[cfg(not(windows))]
mod imp {
    use tauri::AppHandle;

    pub fn shown(_: &AppHandle) -> bool { true }
    pub fn autostart(_: &AppHandle) -> bool { false }
    pub fn set_autostart(_: &AppHandle, _: bool) -> Result<(), String> { Ok(()) }
}

/// Cửa sổ đang hiện hay nằm trong khay. Thay đổi được báo qua sự kiện `navi-shown`.
#[tauri::command(async)]
pub fn window_shown(app: tauri::AppHandle) -> bool {
    imp::shown(&app)
}

#[tauri::command(async)]
pub fn autostart(app: tauri::AppHandle) -> bool {
    imp::autostart(&app)
}

#[tauri::command(async)]
pub fn set_autostart(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    imp::set_autostart(&app, on)
}
