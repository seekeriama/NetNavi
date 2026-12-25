//! Kỹ năng điều khiển thiết bị: Android nối với `PhonePlugin.kt`, Windows làm trong `pc.rs`.

use serde_json::Value;

/// Mọi kỹ năng, trùng với tên trong `tools::device_definitions`.
#[cfg(any(target_os = "android", test))]
pub const ALL: [&str; 12] = [
    "open_app", "set_alarm", "set_timer", "flashlight", "set_volume", "media", "play_music", "phone_status", "search", "show_map", "dial", "draft_message",
];

/// Kỹ năng thiết bị này làm được.
#[cfg(target_os = "android")]
pub const NAMES: &[&str] = &ALL;
#[cfg(windows)]
pub const NAMES: &[&str] = &crate::pc::NAMES;
#[cfg(not(any(target_os = "android", windows)))]
pub const NAMES: &[&str] = &[];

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
    #[cfg(windows)]
    return crate::pc::run(name, input).await;
    #[cfg(not(any(target_os = "android", windows)))]
    {
        let _ = input;
        Err(format!("'{name}' chưa dùng được trên thiết bị này"))
    }
}
