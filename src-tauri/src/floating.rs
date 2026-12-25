//! Navi nổi trên ứng dụng khác (Android), nối với `FloatPlugin.kt`. Máy tính không có tính năng này.

use std::collections::HashMap;

use tauri::AppHandle;

#[cfg(target_os = "android")]
mod imp {
    use std::{collections::HashMap, sync::OnceLock};

    use serde::Deserialize;
    use serde_json::{Value, json};
    use tauri::{AppHandle, Emitter, Manager, Wry, ipc::{Channel, InvokeResponseBody}, plugin::{Builder, PluginHandle, TauriPlugin}};

    use crate::{App, agent, converse};

    static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("float")
            .setup(|_, api| {
                let _ = HANDLE.set(api.register_android_plugin("vn.personal.netnavi", "FloatPlugin")?);
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    struct Ready {
        ready: bool,
    }

    #[derive(Deserialize)]
    struct Event {
        kind: String,
        text: String,
    }

    async fn ready(command: &str, args: Value) -> Result<bool, String> {
        let handle = HANDLE.get().ok_or("Navi nổi chưa sẵn sàng")?;
        handle.run_mobile_plugin_async::<Ready>(command, args).await.map(|r| r.ready).map_err(|e| e.to_string())
    }

    /// Gửi việc cho navi nổi, không chờ kết quả.
    fn tell(command: &'static str, text: String, mood: String) {
        tauri::async_runtime::spawn(async move {
            if let Some(handle) = HANDLE.get()
                && let Err(e) = handle.run_mobile_plugin_async::<Value>(command, json!({"text": text, "mood": mood})).await
            {
                eprintln!("Navi nổi không nhận được '{command}': {e}");
            }
        });
    }

    pub async fn permission() -> Result<bool, String> {
        ready("permission", json!({})).await
    }

    pub async fn set(app: AppHandle, enabled: bool, language: String, labels: HashMap<String, String>, frames: Option<HashMap<String, String>>, shape: serde_json::Value) -> Result<bool, String> {
        let on_event: Channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(text) = body
                && let Ok(event) = serde_json::from_str::<Event>(&text)
            {
                handle_event(&app, event);
            }
            Ok(())
        });
        ready("set", json!({"enabled": enabled, "language": language, "labels": labels, "frames": frames, "shape": shape, "onEvent": on_event})).await
    }

    fn handle_event(app: &AppHandle, event: Event) {
        match event.kind.as_str() {
            "approve" | "refuse" => {
                app.state::<App>().answer(event.kind == "approve");
                let _ = app.emit("navi-approve-end", ());
            }
            "heard" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let (text, problem) = match converse(&app, &event.text).await {
                        Ok(reply) => (reply, false),
                        Err(error) => (error, true),
                    };
                    let mood = if text.trim_start().starts_with("[happy]") { "happy" } else { "" };
                    tell("reply", agent::strip_tag(&text).into(), mood.into());
                    let _ = app.emit("navi-said", json!({"text": text, "problem": problem}));
                });
            }
            _ => {}
        }
    }

    pub fn remind(text: String) {
        tell("remind", text, String::new());
    }

    pub fn confirm(url: &str) {
        tell("confirm", url.into(), String::new());
    }

    /// Đưa ứng dụng lên trước, ví dụ khi người dùng muốn vào trận.
    pub fn open_app() {
        tell("open", String::new(), String::new());
    }
}

#[cfg(target_os = "android")]
pub use imp::{confirm, open_app, plugin, remind};

#[cfg(not(target_os = "android"))]
mod imp {
    use std::collections::HashMap;

    use tauri::AppHandle;

    pub async fn permission() -> Result<bool, String> { Ok(false) }
    pub async fn set(_: AppHandle, _: bool, _: String, _: HashMap<String, String>, _: Option<HashMap<String, String>>, _: serde_json::Value) -> Result<bool, String> { Ok(false) }
}

/// Đã có quyền hiện trên ứng dụng khác chưa; chưa có thì mở trang cấp quyền.
#[tauri::command]
pub async fn float_permission() -> Result<bool, String> {
    imp::permission().await
}

/// Trả về navi nổi có đang bật thật hay không.
#[tauri::command]
pub async fn float_set(app: AppHandle, enabled: bool, language: String, labels: HashMap<String, String>, frames: Option<HashMap<String, String>>, shape: serde_json::Value) -> Result<bool, String> {
    imp::set(app, enabled, language, labels, frames, shape).await
}
