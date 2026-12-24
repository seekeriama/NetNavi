//! Nghe và nói. Android nối với `VoicePlugin.kt`; Windows đọc bằng `speech.rs` và nghe bằng `wake.rs`.

#[cfg(target_os = "android")]
mod imp {
    use std::sync::OnceLock;

    use serde::{Deserialize, de::DeserializeOwned};
    use serde_json::{Value, json};
    use tauri::{AppHandle, Emitter, Wry, ipc::{Channel, InvokeResponseBody}, plugin::{Builder, PluginHandle, TauriPlugin}};

    static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("voice")
            .setup(|_, api| {
                let _ = HANDLE.set(api.register_android_plugin("vn.personal.netnavi", "VoicePlugin")?);
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    struct Heard {
        text: String,
    }

    #[derive(Deserialize)]
    struct Ready {
        ready: bool,
    }

    async fn run<T: DeserializeOwned>(command: &str, args: Value) -> Result<T, String> {
        let handle = HANDLE.get().ok_or("unavailable")?;
        handle.run_mobile_plugin_async(command, args).await.map_err(|e| e.to_string())
    }

    pub async fn ready(language: String) -> Result<bool, String> {
        run::<Ready>("ready", json!({"language": language})).await.map(|r| r.ready)
    }

    pub async fn speak(text: String, language: String) -> Result<(), String> {
        run::<Value>("speak", json!({"text": text, "language": language})).await.map(|_| ())
    }

    pub async fn hush() -> Result<(), String> {
        run::<Value>("hush", json!({})).await.map(|_| ())
    }

    pub async fn listen(app: AppHandle, language: String) -> Result<String, String> {
        let on_text: Channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(text) = body
                && let Ok(heard) = serde_json::from_str::<Heard>(&text)
            {
                let _ = app.emit("voice-text", heard.text);
            }
            Ok(())
        });
        run::<Heard>("listen", json!({"language": language, "onText": on_text})).await.map(|h| h.text)
    }

    pub async fn stop() -> Result<(), String> {
        run::<Value>("stop", json!({})).await.map(|_| ())
    }
}

#[cfg(windows)]
mod imp {
    use tauri::AppHandle;

    use crate::speech;

    pub async fn ready(language: String) -> Result<bool, String> { Ok(speech::ready(&language)) }
    pub async fn speak(text: String, _language: String) -> Result<(), String> { speech::speak(text).await }
    pub async fn hush() -> Result<(), String> {
        speech::hush();
        Ok(())
    }
    pub async fn listen(_app: AppHandle, _language: String) -> Result<String, String> { Err("unavailable".into()) }
    pub async fn stop() -> Result<(), String> { Ok(()) }
}

#[cfg(not(any(target_os = "android", windows)))]
mod imp {
    use tauri::AppHandle;

    const NONE: &str = "unavailable";

    pub async fn ready(_language: String) -> Result<bool, String> { Ok(false) }
    pub async fn speak(_text: String, _language: String) -> Result<(), String> { Err(NONE.into()) }
    pub async fn hush() -> Result<(), String> { Ok(()) }
    pub async fn listen(_app: AppHandle, _language: String) -> Result<String, String> { Err(NONE.into()) }
    pub async fn stop() -> Result<(), String> { Ok(()) }
}

#[cfg(target_os = "android")]
pub use imp::plugin;

#[tauri::command]
pub async fn voice_ready(language: String) -> Result<bool, String> {
    imp::ready(language).await
}

/// Xong khi navi đọc hết câu hoặc bị ngắt.
#[tauri::command]
pub async fn voice_speak(text: String, language: String) -> Result<(), String> {
    imp::speak(text, language).await
}

#[tauri::command]
pub async fn voice_hush() -> Result<(), String> {
    imp::hush().await
}

/// Trả về câu nghe được; phần đang nghe dở phát qua sự kiện `voice-text`.
#[tauri::command]
pub async fn voice_listen(app: tauri::AppHandle, language: String) -> Result<String, String> {
    imp::listen(app, language).await
}

#[tauri::command]
pub async fn voice_stop() -> Result<(), String> {
    imp::stop().await
}
