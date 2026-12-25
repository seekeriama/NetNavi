mod agent;
mod chat;
mod desk;
mod floating;
mod keys;
mod local_server;
#[cfg(windows)]
mod pc;
mod phone;
mod quick;
#[cfg(target_os = "android")]
mod reminders;
#[cfg(windows)]
mod speech;
mod store;
mod tools;
mod tray;
mod voice;
mod wake;

use std::{sync::Mutex, time::Duration};

use anthropic::Client;
use chrono::Local;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State as Shared};
#[cfg(desktop)]
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;

use local_server::LocalServer;
use store::{Provider, Settings, State, Store};

const MODELS: [&str; 3] = ["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"];

pub struct App {
    store: Mutex<Store>,
    session: tokio::sync::Mutex<Option<agent::Session>>,
    approval: Mutex<Option<oneshot::Sender<bool>>>,
    http: reqwest::Client,
    server: LocalServer,
}

#[derive(Serialize)]
struct Snapshot {
    #[serde(flatten)]
    state: State,
    level: u32,
    /// Đã có key hay chưa, theo từng nhà cung cấp.
    has_key: HasKey,
}

#[derive(Serialize)]
struct HasKey {
    anthropic: bool,
    openrouter: bool,
}

fn http() -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(120));
    // Bộ kiểm chứng chỉ của hệ thống cần thêm thư viện Java, nên trên Android dùng danh sách gốc của Mozilla.
    #[cfg(target_os = "android")]
    let builder = builder.tls_certs_only(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().filter_map(|c| reqwest::Certificate::from_der(c).ok()));
    builder
}

#[cfg(target_os = "android")]
fn client() -> Option<Client> {
    // SDK yêu cầu HTTP client không tự chuyển hướng, để key không bị gửi sang máy khác.
    let http = http().redirect(reqwest::redirect::Policy::none()).build().ok()?;
    Client::builder().api_key(keys::load(Provider::Anthropic)?).http_client(http).build().ok()
}

#[cfg(not(target_os = "android"))]
fn client() -> Option<Client> {
    match keys::load(Provider::Anthropic) {
        Some(key) => Client::new(key).ok(),
        None => Client::from_env().ok(),
    }
}

fn brain(http: &reqwest::Client, settings: &Settings) -> Option<agent::Brain> {
    match settings.provider {
        Provider::Anthropic => client().map(agent::Brain::Claude),
        Provider::OpenRouter => keys::load(Provider::OpenRouter).map(|key| agent::Brain::Chat { http: http.clone(), base: chat::OPENROUTER.into(), key }),
        Provider::Local => Some(agent::Brain::Chat { http: http.clone(), base: settings.local_url.trim_end_matches('/').into(), key: String::new() }),
    }
}

impl App {
    fn change<T>(&self, app: &AppHandle, edit: impl FnOnce(&mut State) -> Result<T, String>) -> Result<T, String> {
        let mut store = self.store.lock().unwrap();
        let out = edit(&mut store.state)?;
        store.save().map_err(|e| format!("Không lưu được dữ liệu: {e}"))?;
        #[cfg(target_os = "android")]
        reminders::sync(app, &store.state);
        drop(store);
        let _ = app.emit("navi-state", ());
        Ok(out)
    }

    fn use_tool(&self, app: &AppHandle, name: &str, input: &Value) -> Result<String, String> {
        let outcome = self.change(app, |state| tools::run(state, name, input))?;
        if outcome.effect == Some(tools::Effect::Battle) {
            let _ = app.emit("navi-battle", ());
            #[cfg(windows)]
            desk::open(app);
            #[cfg(target_os = "android")]
            floating::open_app();
        }
        Ok(outcome.text)
    }

    /// Câu trả lời của người dùng cho lời xin phép đang chờ.
    fn answer(&self, yes: bool) {
        if let Some(tx) = self.approval.lock().unwrap().take() {
            let _ = tx.send(yes);
        }
    }

    /// Chỉ mở https, và chỉ khi người dùng bấm đồng ý trong 60 giây.
    async fn open_link(&self, app: &AppHandle, url: &str) -> Result<String, String> {
        let url = &web_address(url)?;
        let (tx, rx) = oneshot::channel();
        *self.approval.lock().unwrap() = Some(tx);
        let _ = app.emit("navi-approve", url);
        #[cfg(target_os = "android")]
        floating::confirm(url);
        if !matches!(tokio::time::timeout(Duration::from_secs(60), rx).await, Ok(Ok(true))) {
            let _ = app.emit("navi-approve-end", ());
            return Err("Người dùng không đồng ý mở liên kết".into());
        }
        app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())?;
        Ok("Đã mở trong trình duyệt.".into())
    }
}

/// Model hay viết thiếu `https://`. Giao thức khác, như `file:` hay `intent:`, đều bị từ chối.
fn web_address(url: &str) -> Result<String, String> {
    let url = url.trim();
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = host.contains('.') && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-');
    if !plain || rest.contains(char::is_whitespace) {
        return Err("Chỉ mở được địa chỉ trang web".into());
    }
    Ok(format!("https://{rest}"))
}

#[tauri::command]
async fn snapshot(app: Shared<'_, App>) -> Result<Snapshot, String> {
    let has_key = HasKey { anthropic: client().is_some(), openrouter: keys::load(Provider::OpenRouter).is_some() };
    let state = app.store.lock().unwrap().state.clone();
    Ok(Snapshot { level: state.level(), state, has_key })
}

#[tauri::command]
async fn send(handle: AppHandle, message: String) -> Result<String, String> {
    converse(&handle, &message).await
}

/// Một lượt trò chuyện, từ giao diện hoặc từ navi nổi.
async fn converse(handle: &AppHandle, message: &str) -> Result<String, String> {
    let app = handle.state::<App>();
    let message = message.trim();
    if message.is_empty() {
        return Err("Tin nhắn trống".into());
    }
    let settings = app.store.lock().unwrap().state.settings.clone();
    if let Some(reply) = do_quickly(handle, &settings, message).await? {
        return Ok(reply);
    }
    if settings.provider == Provider::OpenRouter && settings.openrouter_model.is_empty() {
        return Err("Chọn một model OpenRouter trong Cài đặt trước nhé.".into());
    }
    if settings.provider == Provider::Local && settings.local_model.is_empty() {
        return Err("Chọn một model trên máy trong Cài đặt trước nhé.".into());
    }
    let brain = brain(&app.http, &settings).ok_or("Tôi chưa được kết nối. Thêm API key trong Cài đặt trước nhé.")?;
    let mut session = app.session.try_lock().map_err(|_| "Tôi đang xử lý việc trước đó.")?;
    if settings.provider == Provider::Local {
        let loading = || {
            let _ = handle.emit("navi-using", serde_json::json!({"name": "load_model"}));
        };
        app.server.ensure(&app.http, &settings.local_url, &settings.server_script, loading).await?;
        chat::wake_local(&app.http, &settings.local_url, &settings.local_model, loading).await?;
    }
    let reply = agent::send(handle, &brain, &mut session, message).await?;
    app.change(handle, |state| {
        state.log("user", message);
        state.log("navi", agent::strip_tag(&reply));
        Ok(())
    })?;
    Ok(reply)
}

/// Lệnh thường ngày thì làm ngay trên máy. `None` nghĩa là cần tới AI, kể cả khi lệnh làm không được.
async fn do_quickly(handle: &AppHandle, settings: &Settings, message: &str) -> Result<Option<String>, String> {
    let Some(command) = quick::parse(message, &settings.navi_name).filter(|c| phone::NAMES.contains(&c.skill())) else { return Ok(None) };
    let app = handle.state::<App>();
    let mut session = app.session.try_lock().map_err(|_| "Tôi đang xử lý việc trước đó.")?;
    let _ = handle.emit("navi-using", serde_json::json!({"name": command.skill()}));
    let Ok(reply) = command.run(settings.language).await else { return Ok(None) };
    let said = agent::strip_tag(&reply);
    if let Some(session) = session.as_mut() {
        session.missed(message, said);
    }
    app.change(handle, |state| {
        state.log("user", message);
        state.log("navi", said);
        Ok(())
    })?;
    Ok(Some(reply))
}

#[tauri::command]
fn approve(app: Shared<'_, App>, yes: bool) {
    app.answer(yes);
}

#[tauri::command]
async fn save_settings(handle: AppHandle, app: Shared<'_, App>, settings: Settings) -> Result<(), String> {
    if settings.navi_name.trim().is_empty() {
        return Err("Navi cần có tên".into());
    }
    if !MODELS.contains(&settings.model.as_str()) {
        return Err("Model không hợp lệ".into());
    }
    if settings.provider == Provider::OpenRouter && !settings.openrouter_model.contains('/') {
        return Err("Hãy chọn một model trong danh sách OpenRouter".into());
    }
    if settings.provider == Provider::Local {
        chat::check_local_url(&settings.local_url)?;
        local_server::check_script(&settings.server_script)?;
        if settings.local_model.is_empty() {
            return Err("Hãy chọn một model trên máy".into());
        }
    }
    let dir = settings.knowledge_dir.trim();
    if !dir.is_empty() && !std::path::Path::new(dir).is_dir() {
        return Err("Không tìm thấy thư mục kho kiến thức".into());
    }
    let mut session = app.session.try_lock().map_err(|_| "Đợi tôi trả lời xong rồi đổi cài đặt.")?;
    let keep_server = app.change(&handle, |state| {
        let old = std::mem::replace(&mut state.settings, settings);
        let new = &state.settings;
        Ok(new.provider == Provider::Local && (&old.local_url, &old.server_script) == (&new.local_url, &new.server_script))
    })?;
    if !keep_server {
        app.server.stop();
    }
    *session = None;
    #[cfg(windows)]
    wake::setup(&handle, &app.store.lock().unwrap().state.settings);
    Ok(())
}

#[tauri::command]
async fn list_models(app: Shared<'_, App>, provider: Provider, url: String, script: String) -> Result<Vec<chat::Model>, String> {
    match provider {
        Provider::OpenRouter => chat::models(&app.http).await,
        Provider::Local => {
            app.server.ensure(&app.http, url.trim(), script.trim(), || {}).await?;
            chat::local_models(&app.http, url.trim()).await
        }
        Provider::Anthropic => Ok(Vec::new()),
    }
}

#[tauri::command]
async fn save_key(handle: AppHandle, provider: Provider, key: String) -> Result<(), String> {
    keys::save(provider, key.trim())?;
    let _ = handle.emit("navi-state", ());
    Ok(())
}

#[tauri::command(async)]
fn add_task(handle: AppHandle, app: Shared<'_, App>, title: String, due: Option<String>) -> Result<(), String> {
    app.change(&handle, |state| state.add_task(&title, due.as_deref().filter(|d| !d.is_empty())).map(|_| ()))
}

#[tauri::command(async)]
fn complete_task(handle: AppHandle, app: Shared<'_, App>, id: u64) -> Result<String, String> {
    app.change(&handle, |state| state.complete_task(id).map(|(_, reward)| reward))
}

#[tauri::command(async)]
fn forget(handle: AppHandle, app: Shared<'_, App>, id: u64) -> Result<(), String> {
    app.change(&handle, |state| {
        state.memories.retain(|m| m.id != id);
        Ok(())
    })
}

/// Xóa lịch sử và bắt đầu cuộc trò chuyện mới, để model không còn thấy tin cũ.
#[tauri::command]
async fn clear_chat(handle: AppHandle, app: Shared<'_, App>) -> Result<(), String> {
    let mut session = app.session.try_lock().map_err(|_| "Đợi tôi trả lời xong rồi xóa nhé.")?;
    app.change(&handle, |state| {
        state.chat.clear();
        Ok(())
    })?;
    *session = None;
    Ok(())
}

#[tauri::command(async)]
fn battle_won(handle: AppHandle, app: Shared<'_, App>) -> Result<(), String> {
    app.change(&handle, |state| {
        state.wins += 1;
        state.xp += 15;
        Ok(())
    })
}

/// Bật máy chủ local ngay khi mở app để câu đầu tiên không phải chờ nạp model.
fn start_server(handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let app = handle.state::<App>();
        let settings = app.store.lock().unwrap().state.settings.clone();
        if settings.provider == Provider::Local && !settings.server_script.is_empty() {
            if let Err(e) = app.server.ensure(&app.http, &settings.local_url, &settings.server_script, || {}).await {
                eprintln!("{e}");
            }
        }
    });
}

fn watch_tasks(handle: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        let app = handle.state::<App>();
        #[allow(unused_variables)] // mỗi nền tảng chỉ dùng một phần
        let (due, name, english) = {
            let mut store = app.store.lock().unwrap();
            let due = store.state.take_due(Local::now().naive_local());
            if due.is_empty() {
                continue;
            }
            if let Err(e) = store.save() {
                eprintln!("Không lưu được dữ liệu: {e}");
            }
            (due, store.state.settings.navi_name.clone(), store.state.settings.language == store::Language::En)
        };
        for task in due {
            #[cfg(desktop)]
            let _ = handle.notification().builder().title(&name).body(&task.title).show();
            #[cfg(target_os = "android")]
            floating::remind(if english { format!("It's time: {}.", task.title) } else { format!("Đến giờ rồi: {}.", task.title) });
            let _ = handle.emit("navi-reminder", &task);
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "android")]
    let builder = builder.plugin(keys::plugin()).plugin(voice::plugin()).plugin(floating::plugin()).plugin(phone::plugin());
    // Mở app lần nữa thì hiện cửa sổ đang có, để không có hai navi cùng nghe micro. Phải là plugin đầu tiên.
    #[cfg(windows)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| desk::open(app)))
        .plugin(tauri_plugin_autostart::Builder::new().arg(tray::HIDDEN).build())
        .on_window_event(tray::on_window);
    let handler: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
        snapshot, send, approve, save_settings, save_key, list_models, add_task, complete_task, forget, battle_won, clear_chat,
        voice::voice_ready, voice::voice_speak, voice::voice_hush, voice::voice_listen, voice::voice_stop,
        floating::float_permission, floating::float_set,
        wake::wake_state, wake::wake_listen, wake::wake_stop, wake::wake_mute, wake::wake_mics,
        tray::window_shown, tray::autostart, tray::set_autostart,
        desk::desk_near, desk::desk_tap, desk::desk_press, desk::desk_menu, desk::desk_grab, desk::desk_drag, desk::desk_drop, desk::desk_bubble
    ]);
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let store = Store::open(&data.join("navi.json"))?;
            std::fs::create_dir_all(&data)?;
            let server = LocalServer::new(data.join("llama-server.log"));
            let http = http().build()?;
            #[cfg(windows)]
            let settings = store.state.settings.clone();
            #[cfg(target_os = "android")]
            reminders::sync(app.handle(), &store.state);
            app.manage(App { store: Mutex::new(store), session: Default::default(), approval: Mutex::new(None), http, server });
            #[cfg(windows)]
            {
                desk::build(app.handle(), &data)?;
                tray::build(app.handle())?;
                speech::start(&data);
                wake::start(app.handle(), &data, &settings);
                // Cửa sổ chính sinh ra đã ẩn. Chế độ trợ lý chỉ cần navi nhỏ.
                if settings.wake || std::env::args().any(|a| a == tray::HIDDEN) {
                    desk::shrink(app.handle());
                } else {
                    desk::open(app.handle());
                }
            }
            start_server(app.handle().clone());
            watch_tasks(app.handle().clone());
            Ok(())
        })
        .invoke_handler(move |invoke| {
            // Hai cửa sổ nhỏ chỉ được gọi vài lệnh hiện hình, không đọc được trí nhớ hay cài đặt.
            #[cfg(windows)]
            if !desk::allows(invoke.message.webview_ref().label(), invoke.message.command()) {
                invoke.resolver.reject("Cửa sổ này không được dùng lệnh đó");
                return true;
            }
            handler(invoke)
        })
        .run(tauri::generate_context!())
        .expect("không khởi động được NetNavi");
}

#[cfg(test)]
mod tests {
    use super::web_address;

    #[test]
    fn opens_only_web_addresses() {
        assert_eq!(web_address("vnexpress.net/tin?a=1").unwrap(), "https://vnexpress.net/tin?a=1");
        assert_eq!(web_address("http://bbc.com").unwrap(), "https://bbc.com");
        assert_eq!(web_address("https://a.b/c:d").unwrap(), "https://a.b/c:d");
        for bad in ["", "youtube", "file:///sdcard/a.txt", "intent://x.y#Intent;end", "javascript:alert(1)", "https://bank.com@evil.com", "a.b c"] {
            assert!(web_address(bad).is_err(), "{bad}");
        }
    }
}
