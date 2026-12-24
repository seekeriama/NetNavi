//! Kỹ năng điều khiển điện thoại (Android), nối với `PhonePlugin.kt`.

use serde_json::Value;

/// Trùng với tên trong `tools::phone_definitions`.
pub const NAMES: [&str; 12] = [
    "open_app", "set_alarm", "set_timer", "flashlight", "set_volume", "media", "play_music", "phone_status", "search", "show_map", "dial", "draft_message",
];

/// Bật cả khi chạy test để kiểm tra phần khai báo ngay trên máy tính.
pub const AVAILABLE: bool = cfg!(any(target_os = "android", test));

#[cfg(target_os = "android")]
mod imp {
    use std::sync::OnceLock;

    use serde::Deserialize;
    use serde_json::{Value, json};
    use tauri::{Wry, plugin::{Builder, PluginHandle, TauriPlugin}};

    static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("phone")
            .setup(|_, api| {
                let _ = HANDLE.set(api.register_android_plugin("vn.personal.netnavi", "PhonePlugin")?);
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    struct Done {
        text: String,
    }

    pub async fn run(name: &str, input: &Value) -> Result<String, String> {
        let handle = HANDLE.get().ok_or("Điện thoại chưa sẵn sàng")?;
        handle.run_mobile_plugin_async::<Done>("run", json!({"name": name, "input": input})).await.map(|d| d.text).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "android")]
pub use imp::plugin;

pub async fn run(name: &str, input: &Value) -> Result<String, String> {
    #[cfg(target_os = "android")]
    return imp::run(name, input).await;
    #[cfg(not(target_os = "android"))]
    {
        let _ = input;
        Err(format!("'{name}' chỉ dùng được trên điện thoại"))
    }
}
