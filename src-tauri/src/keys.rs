//! API key của từng nhà cung cấp nằm trong Windows Credential Manager hoặc Android Keystore, không bao giờ ghi ra file hay gửi về giao diện.

#[cfg(windows)]
mod imp {
    use keyring::{Entry, Error};

    use crate::store::Provider;

    fn entry(provider: Provider) -> Result<Entry, String> {
        let name = match provider {
            Provider::Anthropic => "anthropic-api-key",
            Provider::OpenRouter => "openrouter-api-key",
            Provider::Local => return Err("Model local không cần key".into()),
        };
        Entry::new("netnavi", name).map_err(|e| e.to_string())
    }

    pub fn load(provider: Provider) -> Option<String> {
        entry(provider).ok()?.get_password().ok()
    }

    pub fn save(provider: Provider, key: &str) -> Result<(), String> {
        if key.is_empty() {
            return match entry(provider)?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        }
        entry(provider)?.set_password(key).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "android")]
mod imp {
    use std::sync::OnceLock;

    use serde::Deserialize;
    use serde_json::json;
    use tauri::{Wry, plugin::{Builder, PluginHandle, TauriPlugin}};

    use crate::store::Provider;

    static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    /// Nối với `KeysPlugin.kt` trong dự án Android.
    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("keys")
            .setup(|_, api| {
                let _ = HANDLE.set(api.register_android_plugin("vn.personal.netnavi", "KeysPlugin")?);
                Ok(())
            })
            .build()
    }

    #[derive(Deserialize)]
    struct Loaded {
        value: Option<String>,
    }

    pub fn load(provider: Provider) -> Option<String> {
        HANDLE.get()?.run_mobile_plugin::<Loaded>("load", json!({"name": provider})).ok()?.value
    }

    pub fn save(provider: Provider, key: &str) -> Result<(), String> {
        let handle = HANDLE.get().ok_or("Kho khóa chưa sẵn sàng")?;
        handle.run_mobile_plugin::<()>("save", json!({"name": provider, "value": key})).map_err(|e| e.to_string())
    }

    fn convert(command: &str, text: &str) -> std::io::Result<String> {
        let handle = HANDLE.get().ok_or_else(|| std::io::Error::other("Kho khóa chưa sẵn sàng"))?;
        let loaded: Loaded = handle.run_mobile_plugin(command, json!({"value": text})).map_err(std::io::Error::other)?;
        loaded.value.ok_or_else(|| std::io::Error::other("Kho khóa không trả về dữ liệu"))
    }

    /// Mã hóa dữ liệu của navi trước khi ghi xuống bộ nhớ điện thoại.
    pub fn seal(text: String) -> std::io::Result<String> {
        convert("seal", &text)
    }

    pub fn unseal(text: &str) -> std::io::Result<String> {
        convert("unseal", text)
    }
}

#[cfg(not(any(windows, target_os = "android")))]
mod imp {
    use crate::store::Provider;

    pub fn load(_provider: Provider) -> Option<String> {
        None
    }

    pub fn save(_provider: Provider, _key: &str) -> Result<(), String> {
        Err("Chưa hỗ trợ lưu API key an toàn trên nền tảng này".into())
    }
}

pub use imp::{load, save};
#[cfg(target_os = "android")]
pub use imp::{plugin, seal, unseal};
