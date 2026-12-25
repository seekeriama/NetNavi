//! Khay hệ thống trên Windows: đóng cửa sổ thì navi vẫn chờ. Kèm tùy chọn mở cùng Windows.

/// Tham số khi Windows tự mở app: chạy ẩn trong khay.
#[cfg(windows)]
pub const HIDDEN: &str = "--hidden";

#[cfg(windows)]
mod imp {
    use std::sync::{Mutex, atomic::{AtomicBool, Ordering}};

    use tauri::{
        AppHandle, Manager, Window, WindowEvent, Wry,
        menu::{CheckMenuItem, Menu, MenuItem, MenuItemKind},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    use tauri_plugin_autostart::ManagerExt;
    use tauri_plugin_notification::NotificationExt;

    use crate::{desk, store::Language};

    const ID: &str = "navi";
    static TOLD: AtomicBool = AtomicBool::new(false);
    /// Giữ riêng ở đây vì `tell` có thể được gọi lúc kho dữ liệu đang bị khóa.
    static ENGLISH: AtomicBool = AtomicBool::new(false);
    /// Trạng thái micro báo gần nhất, để viết lại khi đổi ngôn ngữ.
    static LAST: Mutex<String> = Mutex::new(String::new());
    /// Mở, tạm dừng, hiện navi, thoát.
    const LABELS: [(&str, &str); 4] = [
        ("Mở NetNavi", "Open NetNavi"), ("Tạm dừng nghe", "Pause listening"),
        ("Hiện navi trên màn hình", "Show navi on screen"), ("Thoát", "Quit"),
    ];

    fn tr(text: (&'static str, &'static str)) -> &'static str {
        if ENGLISH.load(Ordering::Relaxed) { text.1 } else { text.0 }
    }

    /// Menu dùng chung cho khay và navi nhỏ, nên các dấu chọn luôn khớp nhau.
    struct Shared(Menu<Wry>);

    pub fn build(app: &AppHandle, language: Language) -> tauri::Result<()> {
        ENGLISH.store(language == Language::En, Ordering::Relaxed);
        let [open_text, pause_text, icon_text, quit_text] = LABELS.map(tr);
        let open = MenuItem::with_id(app, "open", open_text, true, None::<&str>)?;
        let pause = CheckMenuItem::with_id(app, "pause", pause_text, true, false, None::<&str>)?;
        let icon = CheckMenuItem::with_id(app, "icon", icon_text, true, desk::wanted(app), None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
        let menu = Menu::with_items(app, &[&open, &pause, &icon, &quit])?;
        app.manage(Shared(menu.clone()));
        let mut tray = TrayIconBuilder::with_id(ID)
            .tooltip("NetNavi")
            .menu(&menu)
            .show_menu_on_left_click(false)
            // Nhận cả lệnh từ menu mở trên navi nhỏ.
            .on_menu_event(move |app, event| match event.id.as_ref() {
                "open" => desk::open(app),
                "pause" => crate::wake::pause(app, pause.is_checked().unwrap_or(false)),
                "icon" => desk::want(app, icon.is_checked().unwrap_or(true)),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                    desk::open(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app)?;
        Ok(())
    }

    /// Đổi ngôn ngữ của menu và dòng chữ ở khay.
    pub fn speak(app: &AppHandle, language: Language) {
        ENGLISH.store(language == Language::En, Ordering::Relaxed);
        if let Some(items) = menu(app).and_then(|m| m.items().ok()) {
            for (item, text) in items.iter().zip(LABELS.map(tr)) {
                let _ = match item {
                    MenuItemKind::MenuItem(i) => i.set_text(text),
                    MenuItemKind::Check(i) => i.set_text(text),
                    _ => Ok(()),
                };
            }
        }
        let last = LAST.lock().unwrap().clone();
        if !last.is_empty() {
            tell(app, &last);
        }
    }

    pub fn menu(app: &AppHandle) -> Option<Menu<Wry>> {
        app.try_state::<Shared>().map(|m| m.0.clone())
    }

    /// Nghe thấy "OK Navi" khi chương trình đang mở: đưa lên trên một nhịp nhưng không giành bàn phím.
    /// Đang thu nhỏ thì thôi, vì bong bóng cạnh navi nhỏ sẽ trả lời.
    pub fn raise(app: &AppHandle) {
        if desk::full(app) && let Some(w) = app.get_webview_window("main") {
            let _ = w.set_always_on_top(true);
            let _ = w.set_always_on_top(false);
        }
    }

    /// Dòng chữ khi rê chuột vào biểu tượng luôn nói đúng micro đang làm gì.
    pub fn tell(app: &AppHandle, state: &str) {
        *LAST.lock().unwrap() = state.into();
        let text = tr(match state {
            "waiting" => ("NetNavi: đang chờ \"OK Navi\"", "NetNavi: waiting for \"OK Navi\""),
            "listening" => ("NetNavi: đang nghe câu lệnh", "NetNavi: listening to you"),
            "paused" => ("NetNavi: tạm dừng, micro đã tắt", "NetNavi: paused, microphone off"),
            "off" => ("NetNavi: micro đã tắt", "NetNavi: microphone off"),
            _ => ("NetNavi: chưa nghe được, mở Cài đặt để xem", "NetNavi: can't listen, see Settings"),
        });
        if let Some(tray) = app.tray_by_id(ID) {
            let _ = tray.set_tooltip(Some(text));
        }
    }

    /// Bấm X, hoặc thu nhỏ ở chế độ trợ lý, thì navi nhỏ ra đứng thay. Muốn tắt hẳn thì chọn Thoát trong menu.
    pub fn on_window(window: &Window, event: &WindowEvent) {
        if window.label() != "main" {
            return;
        }
        let app = window.app_handle();
        match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                if !desk::shrink(app) && !TOLD.swap(true, Ordering::Relaxed) {
                    let _ = app.notification().builder().title(tr(("NetNavi vẫn chạy ở khay hệ thống", "NetNavi is still running in the system tray")))
                        .body(tr(("Bấm chuột phải vào biểu tượng để tạm dừng nghe hoặc thoát.", "Right-click the icon to pause listening or quit."))).show();
                }
            }
            WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) && desk::assistant(app) => {
                desk::shrink(app);
            }
            _ => {}
        }
    }

    pub fn shown(app: &AppHandle) -> bool {
        desk::full(app)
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
pub use imp::{build, menu, on_window, raise, speak, tell};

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
