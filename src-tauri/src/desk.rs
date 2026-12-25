//! Navi nhỏ trên màn hình Windows: một cửa sổ cho nhân vật, một cho bong bóng thoại. Giống `FloatService.kt` trên Android.
//!
//! Hai cửa sổ này chỉ hiện hình và báo nút bấm; mọi suy nghĩ vẫn ở cửa sổ chính đang ẩn.

/// Lệnh mà hai cửa sổ nhỏ được gọi. Mọi lệnh khác (đọc trí nhớ, đổi cài đặt, lưu key…) chỉ dành cho cửa sổ chính.
#[cfg(windows)]
const ALLOWED: [&str; 8] = ["desk_near", "desk_press", "desk_tap", "desk_menu", "desk_grab", "desk_drag", "desk_drop", "desk_bubble"];

/// `core:event` và các lệnh plugin khác do file quyền trong `capabilities/` quyết định.
#[cfg(windows)]
pub fn allows(window: &str, command: &str) -> bool {
    window == "main" || ALLOWED.contains(&command)
}

/// Khung của kiểu navi đang chọn, tính bằng pixel logic. Các con số nằm trong `src/chibi.ts`.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Shape {
    width: f64,
    height: f64,
    /// Độ cao mà đuôi bong bóng chỉ vào, so với đỉnh ảnh.
    head: f64,
    /// Phần bong bóng được lấn vào khung, để đuôi chạm gần mặt.
    overlap: f64,
}

impl Default for Shape {
    fn default() -> Self {
        Self { width: 104.0, height: 104.0, head: 77.0, overlap: 4.0 }
    }
}

#[derive(serde::Serialize)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Place {
    /// Navi đứng bên trái bong bóng, nên đuôi nằm bên trái.
    left: bool,
    /// Độ cao của mũi đuôi, tính từ đỉnh cửa sổ bong bóng.
    tail: f64,
}

#[cfg(windows)]
mod imp {
    use std::{fs, path::{Path, PathBuf}, sync::Mutex};

    use serde::{Deserialize, Serialize};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

    use super::{Place, Shape};
    use crate::App;

    const NAVI: &str = "float";
    const BUBBLE: &str = "bubble";
    // Kích thước tính bằng pixel logic, lấy theo bản Android.
    const BUBBLE_WIDTH: f64 = 320.0;
    const BUBBLE_MAX: f64 = 420.0;

    /// WebView chỉ hiện giao diện có sẵn trong app, mọi kết nối AI đều đi qua Rust. Vì vậy chặn nó tra tên miền,
    /// để các dịch vụ nền của Edge không tự gọi ra ngoài. Phải giống hệt `tauri.windows.conf.json`, nếu không WebView2
    /// từ chối mở cửa sổ thứ hai.
    const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required --disable-background-networking --disable-component-update --disable-background-timer-throttling --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE *.localhost, EXCLUDE localhost\"";

    #[derive(Clone, Copy, Serialize, Deserialize)]
    #[serde(default)]
    struct Saved {
        x: i32,
        y: i32,
        placed: bool,
        /// Người dùng có muốn navi đứng trên màn hình không.
        wanted: bool,
        shape: Shape,
    }

    impl Default for Saved {
        fn default() -> Self {
            Self { x: 0, y: 0, placed: false, wanted: true, shape: Shape::default() }
        }
    }

    struct Desk {
        file: PathBuf,
        saved: Mutex<Saved>,
        grab: Mutex<(f64, f64)>,
        /// Cửa sổ của app khác đang được gõ lúc chuột chạm vào navi.
        typing: Mutex<isize>,
    }

    impl Desk {
        fn keep(&self, edit: impl FnOnce(&mut Saved)) {
            let mut saved = self.saved.lock().unwrap();
            edit(&mut saved);
            let text = serde_json::to_vec(&*saved).unwrap_or_default();
            if let Err(e) = fs::write(&self.file, text) {
                eprintln!("Không lưu được chỗ đứng của navi: {e}");
            }
        }
    }

    pub fn build(app: &AppHandle, data: &Path) -> tauri::Result<()> {
        let file = data.join("desk.json");
        let saved: Saved = fs::read(&file).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        app.manage(Desk { file, saved: Mutex::new(saved), grab: Mutex::new((0.0, 0.0)), typing: Mutex::new(0) });
        for (label, (width, height)) in [(NAVI, (saved.shape.width, saved.shape.height)), (BUBBLE, (BUBBLE_WIDTH, 160.0))] {
            WebviewWindowBuilder::new(app, label, WebviewUrl::App("float.html".into()))
                .title("NetNavi")
                .additional_browser_args(BROWSER)
                .inner_size(width, height)
                .visible(false)
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                // Bấm vào navi không cướp bàn phím của cửa sổ đang gõ.
                .focusable(false)
                .focused(false)
                .build()?;
        }
        Ok(())
    }

    fn window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
        app.get_webview_window(label)
    }

    fn visible(app: &AppHandle, label: &str) -> bool {
        window(app, label).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
    }

    pub fn full(app: &AppHandle) -> bool {
        visible(app, "main")
    }

    /// Màn hình chứa điểm này, không có thì màn hình chính.
    fn monitor(w: &WebviewWindow, x: i32, y: i32) -> Option<Monitor> {
        w.monitor_from_point(x.into(), y.into()).ok().flatten().or_else(|| w.primary_monitor().ok().flatten())
    }

    /// Giữ một khung nằm trọn trong vùng làm việc, tức là không chui xuống dưới thanh taskbar.
    fn inside(at: (i32, i32), size: (i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32) {
        let (left, top, width, height) = area;
        (at.0.clamp(left, (left + width - size.0).max(left)), at.1.clamp(top, (top + height - size.1).max(top)))
    }

    fn area(m: &Monitor) -> (i32, i32, i32, i32) {
        let a = m.work_area();
        (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
    }

    fn show_navi(app: &AppHandle) {
        let Some(w) = window(app, NAVI) else { return };
        if !w.is_visible().unwrap_or(false) {
            stand(app, &w);
            let _ = w.show();
        }
    }

    /// Đặt navi vào chỗ đã nhớ, đúng khung đang chọn.
    fn stand(app: &AppHandle, w: &WebviewWindow) {
        let saved = *app.state::<Desk>().saved.lock().unwrap();
        if let Some(m) = monitor(w, saved.x, saved.y) {
            let size = pixels(saved.shape, m.scale_factor());
            let a = area(&m);
            let at = if saved.placed { (saved.x, saved.y) } else { (a.0 + a.2, a.1 + a.3 * 6 / 10) };
            let at = inside(at, size, a);
            let _ = w.set_position(PhysicalPosition::new(at.0, at.1));
            let _ = w.set_size(PhysicalSize::new(size.0, size.1));
        }
    }

    fn pixels(shape: Shape, scale: f64) -> (i32, i32) {
        ((shape.width * scale) as i32, (shape.height * scale) as i32)
    }

    /// Chỗ mới khi đổi cỡ: giữ nguyên chân, và giữ cạnh đang sát mép màn hình.
    fn regrow(at: (i32, i32), old: (i32, i32), new: (i32, i32), a: (i32, i32, i32, i32)) -> (i32, i32) {
        let right = at.0 + old.0 / 2 >= a.0 + a.2 / 2;
        inside((if right { at.0 + old.0 - new.0 } else { at.0 }, at.1 + old.1 - new.1), new, a)
    }

    /// Đổi khung theo kiểu navi vừa chọn.
    pub fn shape(app: &AppHandle, new: Shape) -> Result<(), String> {
        let sane = |n: f64, low: f64, high: f64| n.is_finite() && (low..=high).contains(&n);
        if !(sane(new.width, 40.0, 240.0) && sane(new.height, 40.0, 240.0) && sane(new.head, 0.0, new.height) && sane(new.overlap, 0.0, new.width)) {
            return Err("Khung navi nhỏ không hợp lệ".into());
        }
        let saved = *app.state::<Desk>().saved.lock().unwrap();
        let Some(w) = window(app, NAVI).filter(|_| saved.shape != new) else { return Ok(()) };
        let at = monitor(&w, saved.x, saved.y).filter(|_| saved.placed).map_or((saved.x, saved.y), |m| {
            let scale = m.scale_factor();
            regrow((saved.x, saved.y), pixels(saved.shape, scale), pixels(new, scale), area(&m))
        });
        app.state::<Desk>().keep(|s| (s.x, s.y, s.shape) = (at.0, at.1, new));
        stand(app, &w);
        Ok(())
    }

    fn hide(app: &AppHandle, label: &str) {
        if let Some(w) = window(app, label) {
            let _ = w.hide();
            if label == BUBBLE {
                let _ = app.emit_to(BUBBLE, "desk-away", ());
            }
        }
    }

    pub fn wanted(app: &AppHandle) -> bool {
        app.state::<Desk>().saved.lock().unwrap().wanted
    }

    /// Chế độ trợ lý: đang bật chờ "OK Navi".
    pub fn assistant(app: &AppHandle) -> bool {
        app.state::<App>().store.lock().unwrap().state.settings.wake
    }

    /// Cất cửa sổ chính. Ở chế độ trợ lý thì navi nhỏ ra đứng thay. Trả về navi nhỏ có hiện hay không.
    pub fn shrink(app: &AppHandle) -> bool {
        hide(app, "main");
        let _ = app.emit("navi-shown", false);
        let stand = assistant(app) && wanted(app);
        if stand {
            show_navi(app);
        }
        stand
    }

    /// Mở chương trình đầy đủ.
    pub fn open(app: &AppHandle) {
        hide(app, BUBBLE);
        hide(app, NAVI);
        if let Some(w) = window(app, "main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            let _ = app.emit("navi-shown", true);
        }
    }

    /// Bật tắt navi nhỏ từ menu.
    pub fn want(app: &AppHandle, wanted: bool) {
        app.state::<Desk>().keep(|s| s.wanted = wanted);
        if !wanted {
            hide(app, BUBBLE);
            hide(app, NAVI);
        } else if !full(app) {
            show_navi(app);
        }
    }

    /// Cửa sổ đang nhận bàn phím, và nó có phải của NetNavi không.
    fn foreground() -> (isize, bool) {
        let mut pid = 0;
        // SAFETY: chỉ hỏi Windows; cửa sổ không còn thì hàm trả về 0.
        let window = unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, &mut pid);
            window
        };
        (window as isize, pid == std::process::id())
    }

    pub fn near(app: &AppHandle) {
        let (window, ours) = foreground();
        if !ours {
            *app.state::<Desk>().typing.lock().unwrap() = window;
        }
    }

    /// WebView2 giành bàn phím mỗi khi bị bấm, kể cả khi cửa sổ không nhận focus. Trả lại cho cửa sổ đang gõ.
    fn give_back(app: &AppHandle) {
        let typing = *app.state::<Desk>().typing.lock().unwrap();
        if typing != 0 && foreground().1 && !full(app) {
            // SAFETY: mã cửa sổ cũ không còn dùng được thì Windows bỏ qua.
            unsafe { SetForegroundWindow(typing as _) };
        }
    }

    pub fn tap(app: &AppHandle) {
        give_back(app);
        let _ = app.emit_to(BUBBLE, "desk-tap", ());
    }

    pub fn press(app: &AppHandle, kind: &str) {
        give_back(app);
        if ["hello", "talk", "stop", "hush", "yes", "no"].contains(&kind) {
            let _ = app.emit_to("main", "desk-press", kind);
        }
    }

    pub fn menu(app: &AppHandle) {
        if let (Some(w), Some(menu)) = (window(app, NAVI), crate::tray::menu(app)) {
            let _ = w.popup_menu(&menu);
            give_back(app);
        }
    }

    pub fn grab(app: &AppHandle) {
        if let Some(w) = window(app, NAVI) && let (Ok(at), Ok(cursor)) = (w.outer_position(), w.cursor_position()) {
            *app.state::<Desk>().grab.lock().unwrap() = (cursor.x - f64::from(at.x), cursor.y - f64::from(at.y));
        }
    }

    pub fn drag(app: &AppHandle) {
        if let Some(w) = window(app, NAVI) && let Ok(cursor) = w.cursor_position() {
            let grab = *app.state::<Desk>().grab.lock().unwrap();
            let _ = w.set_position(PhysicalPosition::new((cursor.x - grab.0) as i32, (cursor.y - grab.1) as i32));
        }
    }

    /// Thả ra thì dạt vào cạnh gần nhất để ít che màn hình, rồi nhớ chỗ đó.
    pub fn drop(app: &AppHandle) {
        let Some(w) = window(app, NAVI) else { return };
        let (Ok(at), Ok(size)) = (w.outer_position(), w.outer_size()) else { return };
        let (width, height) = (size.width as i32, size.height as i32);
        let Some(m) = monitor(&w, at.x + width / 2, at.y + height / 2) else { return };
        let a = area(&m);
        let x = if at.x + width / 2 < a.0 + a.2 / 2 { a.0 } else { a.0 + a.2 };
        let (x, y) = inside((x, at.y), (width, height), a);
        let _ = w.set_position(PhysicalPosition::new(x, y));
        app.state::<Desk>().keep(|s| (s.x, s.y, s.placed) = (x, y, true));
        let _ = app.emit_to(BUBBLE, "desk-drop", ());
        give_back(app);
    }

    /// Chỗ đặt bong bóng cao `height` cạnh navi, và phía của đuôi. Mọi số đều là pixel thật.
    fn beside(navi: (i32, i32, i32, i32), bubble: (i32, i32), a: (i32, i32, i32, i32), overlap: i32) -> (i32, i32, bool) {
        let left = navi.0 + navi.2 / 2 < a.0 + a.2 / 2;
        let x = if left { navi.0 + navi.2 - overlap } else { navi.0 + overlap - bubble.0 };
        let (x, y) = inside((x, navi.1), bubble, a);
        (x, y, left)
    }

    /// Đặt và hiện bong bóng cao `height`; 0 là cất đi. `None` khi chương trình đầy đủ đang mở nên không cần bong bóng.
    pub fn bubble(app: &AppHandle, height: f64) -> Option<Place> {
        if height <= 0.0 || full(app) {
            hide(app, BUBBLE);
            give_back(app);
            // Navi đang được giấu thì chỉ ra mặt lúc có chuyện cần nói.
            if height <= 0.0 && !(wanted(app) && assistant(app)) {
                hide(app, NAVI);
            }
            return None;
        }
        show_navi(app);
        let (navi, bubble) = (window(app, NAVI)?, window(app, BUBBLE)?);
        let (at, size) = (navi.outer_position().ok()?, navi.outer_size().ok()?);
        let m = monitor(&navi, at.x + size.width as i32 / 2, at.y + size.height as i32 / 2)?;
        let scale = m.scale_factor();
        let shape = app.state::<Desk>().saved.lock().unwrap().shape;
        let area = area(&m);
        let want = ((BUBBLE_WIDTH * scale) as i32, (height.min(BUBBLE_MAX) * scale).ceil() as i32);
        let (x, y, left) = beside((at.x, at.y, size.width as i32, size.height as i32), want, area, (shape.overlap * scale) as i32);
        let _ = bubble.set_position(PhysicalPosition::new(x, y));
        let _ = bubble.set_size(PhysicalSize::new(want.0, want.1));
        if !bubble.is_visible().unwrap_or(false) {
            let _ = bubble.show();
        }
        Some(Place { left, tail: f64::from(at.y - y) / scale + shape.head })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const SCREEN: (i32, i32, i32, i32) = (0, 0, 1920, 1040);

        #[test]
        fn bubble_stays_on_screen_and_points_at_navi() {
            // Navi sát phải: bong bóng nằm bên trái navi.
            assert_eq!(beside((1836, 600, 84, 140), (320, 160), SCREEN, 20), (1536, 600, false));
            // Navi sát trái.
            assert_eq!(beside((0, 600, 84, 140), (320, 160), SCREEN, 20), (64, 600, true));
            // Navi ở đáy: bong bóng cao được đẩy lên cho lọt màn hình.
            assert_eq!(beside((1836, 900, 84, 140), (320, 300), SCREEN, 20).1, 740);
            // Màn hình phụ nằm bên trái có tọa độ âm.
            assert_eq!(beside((-84, 100, 84, 140), (320, 160), (-1920, 0, 1920, 1040), 20), (-384, 100, false));
        }

        #[test]
        fn all_windows_share_browser_arguments() {
            let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.windows.conf.json")).unwrap();
            assert_eq!(config["app"]["windows"][0]["additionalBrowserArgs"], BROWSER);
        }

        #[test]
        fn keeps_navi_inside_work_area() {
            assert_eq!(inside((5000, -50), (84, 140), SCREEN), (1836, 0));
            assert_eq!(inside((10, 10), (4000, 4000), SCREEN), (0, 0));
        }

        #[test]
        fn new_shape_keeps_feet_and_edge() {
            assert_eq!(regrow((1836, 600), (84, 140), (104, 104), SCREEN), (1816, 636), "sát phải");
            assert_eq!(regrow((0, 600), (84, 140), (104, 104), SCREEN), (0, 636), "sát trái");
            assert_eq!(regrow((0, 0), (104, 104), (84, 140), SCREEN), (0, 0), "không ra ngoài màn hình");
        }

        #[test]
        fn reads_places_saved_before_shapes_existed() {
            let old: Saved = serde_json::from_str(r#"{"x":5,"y":6,"placed":true,"wanted":false}"#).unwrap();
            assert!((old.x, old.placed, old.wanted, old.shape) == (5, true, false, Shape::default()));
        }

        #[test]
        fn small_windows_cannot_reach_private_commands() {
            for command in ["snapshot", "send", "save_settings", "save_key", "approve", "forget", "clear_chat", "wake_listen", "set_autostart", "desk_shape"] {
                assert!(!super::super::allows("float", command) && !super::super::allows("bubble", command), "{command}");
                assert!(super::super::allows("main", command));
            }
            assert!(super::super::allows("bubble", "desk_press"));
        }
    }
}

#[cfg(windows)]
pub use imp::{assistant, build, full, open, shrink, want, wanted};

#[cfg(not(windows))]
mod imp {
    use tauri::AppHandle;

    pub fn near(_: &AppHandle) {}
    pub fn tap(_: &AppHandle) {}
    pub fn press(_: &AppHandle, _: &str) {}
    pub fn menu(_: &AppHandle) {}
    pub fn grab(_: &AppHandle) {}
    pub fn drag(_: &AppHandle) {}
    pub fn drop(_: &AppHandle) {}
    pub fn bubble(_: &AppHandle, _: f64) -> Option<super::Place> { None }
    pub fn shape(_: &AppHandle, _: super::Shape) -> Result<(), String> { Ok(()) }
}

/// Chuột vừa vào navi hoặc bong bóng.
#[tauri::command]
pub fn desk_near(app: tauri::AppHandle) {
    imp::near(&app);
}

/// Bấm trái vào navi: báo cho bong bóng.
#[tauri::command]
pub fn desk_tap(app: tauri::AppHandle) {
    imp::tap(&app);
}

/// Nút trong bong bóng, chuyển cho cửa sổ chính xử lý.
#[tauri::command]
pub fn desk_press(app: tauri::AppHandle, kind: String) {
    imp::press(&app, &kind);
}

/// Bấm phải vào navi. Menu của Windows phải mở trên luồng giao diện.
#[tauri::command]
pub fn desk_menu(app: tauri::AppHandle) {
    imp::menu(&app);
}

#[tauri::command]
pub fn desk_grab(app: tauri::AppHandle) {
    imp::grab(&app);
}

#[tauri::command]
pub fn desk_drag(app: tauri::AppHandle) {
    imp::drag(&app);
}

#[tauri::command]
pub fn desk_drop(app: tauri::AppHandle) {
    imp::drop(&app);
}

#[tauri::command]
pub fn desk_bubble(app: tauri::AppHandle, height: f64) -> Option<Place> {
    imp::bubble(&app, height)
}

/// Kiểu navi nhỏ vừa đổi, hoặc cửa sổ chính vừa mở xong.
#[tauri::command]
pub fn desk_shape(app: tauri::AppHandle, shape: Shape) -> Result<(), String> {
    imp::shape(&app, shape)
}
