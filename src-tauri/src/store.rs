//! Trạng thái lâu dài của navi: hồ sơ, trí nhớ, nhiệm vụ, ghi chú, cấp độ. Lưu trong một file JSON.

use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}};

use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};

pub const DUE_FORMAT: &str = "%Y-%m-%dT%H:%M";
const CHAT_LOG_LIMIT: usize = 200;
/// Script có sẵn trên máy của chủ nhân; máy khác không có file này thì tính năng tự tắt.
const SERVER_SCRIPT: &str = r"G:\Claude\2. Agent\local-qwen-mcp\start-llama.ps1";
/// (mã, tên), theo thứ tự mở khóa. Ba chip đầu có sẵn. Phải khớp với `CHIPS` trong `src/battle.ts`.
const CHIPS: [(&str, &str); 6] = [
    ("cannon", "Pháo Hỏa Tinh"), ("sweep", "Trảm Phong"), ("heal", "Hồi Giáp"),
    ("shield", "Khiên Lục Giác"), ("freeze", "Đóng Băng"), ("storm", "Bão Sét"),
];

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Anthropic,
    OpenRouter,
    /// Máy chủ kiểu OpenAI chạy ngay trên máy này: LM Studio, Ollama…
    Local,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Vi,
    En,
}

/// AI chạy trên điện thoại: tắt, thử trước rồi mới nhờ mạng, hoặc chỉ dùng nó.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pocket {
    #[default]
    Off,
    First,
    Only,
}

/// Độ nhạy khi chờ "OK Navi": càng nhạy càng dễ gọi nhưng cũng dễ nhầm.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sensitivity {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: Provider,
    pub navi_name: String,
    pub user_name: String,
    /// Model khi dùng Anthropic trực tiếp.
    pub model: String,
    /// Model khi dùng OpenRouter, dạng `hãng/tên`.
    pub openrouter_model: String,
    pub local_model: String,
    /// Địa chỉ gốc của máy chủ local, ví dụ `http://localhost:1234/v1`.
    pub local_url: String,
    /// Script PowerShell bật máy chủ local, nhận tham số `-Port`. Rỗng = không tự bật.
    pub server_script: String,
    /// Ngôn ngữ của nút, menu và thông báo. Bản dịch nằm trong `src/i18n.ts`.
    pub ui_language: Language,
    /// Ngôn ngữ navi nói.
    pub language: Language,
    /// Thư mục Markdown cho phép navi tra cứu. Rỗng = tắt.
    pub knowledge_dir: String,
    /// Luôn chờ "OK Navi" qua micro (chỉ Windows). Tắt mặc định để micro chỉ mở khi người dùng đồng ý.
    pub wake: bool,
    /// Mã micro đã chọn. Rỗng = micro mặc định của Windows.
    pub mic: String,
    pub sensitivity: Sensitivity,
    pub pocket: Pocket,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: Provider::default(),
            navi_name: "Astra".into(),
            user_name: String::new(),
            model: "claude-opus-5-6".into(),
            openrouter_model: String::new(),
            local_model: String::new(),
            local_url: "http://localhost:1234/v1".into(),
            server_script: if Path::new(SERVER_SCRIPT).is_file() { SERVER_SCRIPT.into() } else { String::new() },
            ui_language: Language::default(),
            language: Language::default(),
            knowledge_dir: String::new(),
            wake: false,
            mic: String::new(),
            sensitivity: Sensitivity::default(),
            pocket: Pocket::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    /// Giờ địa phương, dạng `DUE_FORMAT`.
    pub due: Option<String>,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub notified: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub text: String,
    pub at: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ChatLine {
    /// "user" hoặc "navi".
    pub who: String,
    pub text: String,
    /// Nói lúc chỉ dùng AI trên máy: không đưa vào lời dặn của AI trên mạng.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub settings: Settings,
    pub memories: Vec<Entry>,
    pub notes: Vec<Entry>,
    pub tasks: Vec<Task>,
    pub chat: Vec<ChatLine>,
    pub xp: u32,
    pub wins: u32,
    /// Chip đang có và cấp của từng chip.
    pub chips: BTreeMap<String, u32>,
    next_id: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            memories: Vec::new(),
            notes: Vec::new(),
            tasks: Vec::new(),
            chat: Vec::new(),
            xp: 0,
            wins: 0,
            chips: CHIPS[..3].iter().map(|(id, _)| (id.to_string(), 1)).collect(),
            next_id: 0,
        }
    }
}

impl State {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Cấp n cần tổng 50·n·(n-1) XP: 0, 100, 300, 600…
    pub fn level(&self) -> u32 {
        let mut level = 1;
        while self.xp >= 50 * level * (level + 1) {
            level += 1;
        }
        level
    }

    pub fn add_task(&mut self, title: &str, due: Option<&str>) -> Result<Task, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Nhiệm vụ phải có tên".into());
        }
        if let Some(due) = due {
            NaiveDateTime::parse_from_str(due, DUE_FORMAT)
                .map_err(|_| format!("Thời hạn '{due}' sai định dạng, cần YYYY-MM-DDTHH:MM"))?;
        }
        let task = Task { id: self.new_id(), title: title.into(), due: due.map(Into::into), done: false, notified: false };
        self.tasks.push(task.clone());
        Ok(task)
    }

    /// Mở chip kế tiếp; khi đã đủ thì nâng chip cấp thấp nhất.
    fn award_chip(&mut self) -> String {
        if let Some((id, name)) = CHIPS.iter().find(|(id, _)| !self.chips.contains_key(*id)) {
            self.chips.insert(id.to_string(), 1);
            return format!("chip mới {name}");
        }
        let (id, name) = CHIPS.iter().min_by_key(|(id, _)| self.chips[*id]).expect("danh sách chip cố định");
        let level = self.chips.get_mut(*id).expect("đã kiểm tra đủ chip");
        *level += 1;
        format!("chip {name} lên cấp {level}")
    }

    /// Trả về (tên việc, phần thưởng). Chỉ thưởng lần hoàn thành đầu tiên.
    pub fn complete_task(&mut self, id: u64) -> Result<(String, String), String> {
        let task = self.tasks.iter_mut().find(|t| t.id == id).ok_or(format!("Không có nhiệm vụ số {id}"))?;
        if task.done {
            return Err(format!("Nhiệm vụ '{}' đã hoàn thành trước đó", task.title));
        }
        task.done = true;
        let title = task.title.clone();
        self.xp += 20;
        Ok((title, self.award_chip()))
    }

    pub fn remember(&mut self, text: &str) -> u64 {
        let entry = self.entry(text);
        let id = entry.id;
        self.memories.push(entry);
        id
    }

    pub fn add_note(&mut self, text: &str) -> u64 {
        let entry = self.entry(text);
        let id = entry.id;
        self.notes.push(entry);
        id
    }

    fn entry(&mut self, text: &str) -> Entry {
        Entry { id: self.new_id(), text: text.trim().into(), at: Local::now().format("%Y-%m-%d").to_string() }
    }

    pub fn log(&mut self, who: &str, text: &str) {
        self.chat.push(ChatLine { who: who.into(), text: text.into(), private: self.settings.pocket == Pocket::Only });
        let extra = self.chat.len().saturating_sub(CHAT_LOG_LIMIT);
        self.chat.drain(..extra);
    }

    /// Lấy các nhiệm vụ vừa đến hạn và đánh dấu đã nhắc.
    pub fn take_due(&mut self, now: NaiveDateTime) -> Vec<Task> {
        self.tasks
            .iter_mut()
            .filter(|t| !t.done && !t.notified)
            .filter(|t| {
                t.due.as_deref()
                    .and_then(|d| NaiveDateTime::parse_from_str(d, DUE_FORMAT).ok())
                    .is_some_and(|d| d <= now)
            })
            .map(|t| {
                t.notified = true;
                t.clone()
            })
            .collect()
    }
}

/// Đầu file đã mã hóa. Trên Windows dữ liệu vẫn là JSON thường.
const SEALED: &str = "netnavi1:";

fn encode(state: &State) -> io::Result<String> {
    let text = serde_json::to_string_pretty(state)?;
    #[cfg(target_os = "android")]
    let text = {
        let sealed = format!("{SEALED}{}", crate::keys::seal(text)?);
        // Đọc lại được mới cho thay file cũ.
        if decode(&sealed).is_none() {
            return Err(io::Error::other("Bản mã hóa không đọc lại được"));
        }
        sealed
    };
    Ok(text)
}

fn decode(text: &str) -> Option<State> {
    #[cfg(target_os = "android")]
    if let Some(sealed) = text.strip_prefix(SEALED) {
        // Keystore đôi khi bận ngay sau khi máy khởi động.
        return (0..3).find_map(|n| {
            std::thread::sleep(std::time::Duration::from_millis(300 * n));
            serde_json::from_str(&crate::keys::unseal(sealed).ok()?).ok()
        });
    }
    serde_json::from_str(text).ok()
}

pub struct Store {
    path: PathBuf,
    pub state: State,
}

impl Store {
    /// File hỏng được giữ lại dưới tên `.broken` thay vì bị ghi đè.
    pub fn open(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut plain = false;
        let state = match fs::read_to_string(path) {
            Ok(text) => match decode(&text) {
                Some(state) => {
                    plain = !text.starts_with(SEALED);
                    state
                }
                None => {
                    let stamp = Local::now().format("%Y%m%d-%H%M%S");
                    fs::rename(path, path.with_extension(format!("{stamp}.broken")))?;
                    State::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => State::default(),
            Err(e) => return Err(e),
        };
        let store = Self { path: path.into(), state };
        // Dữ liệu từ bản cũ còn ở dạng chữ thường thì mã hóa luôn. Lỗi thì giữ file cũ, lần lưu sau thử lại.
        if cfg!(target_os = "android") && plain && let Err(e) = store.save() {
            eprintln!("Chưa mã hóa được dữ liệu cũ: {e}");
        }
        Ok(store)
    }

    pub fn save(&self) -> io::Result<()> {
        let temp = self.path.with_extension("tmp");
        fs::write(&temp, encode(&self.state)?)?;
        fs::rename(temp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_xp() {
        let mut s = State::default();
        for (xp, level) in [(0, 1), (99, 1), (100, 2), (299, 2), (300, 3)] {
            s.xp = xp;
            assert_eq!(s.level(), level, "xp {xp}");
        }
    }

    #[test]
    fn task_rewards_once_and_reminds_once() {
        let mut s = State::default();
        assert!(s.add_task("x", Some("mai")).is_err());
        let t = s.add_task("Họp ca", Some("2026-01-02T08:00")).unwrap();
        let at = |v| NaiveDateTime::parse_from_str(v, DUE_FORMAT).unwrap();
        assert!(s.take_due(at("2026-01-02T07:59")).is_empty());
        assert_eq!(s.take_due(at("2026-01-02T08:00")).len(), 1);
        assert!(s.take_due(at("2026-01-02T08:01")).is_empty());
        assert!(s.complete_task(t.id).is_ok());
        assert!(s.complete_task(t.id).is_err());
        assert_eq!(s.xp, 20);
        assert_eq!(s.chips.len(), 4);
    }

    #[test]
    fn chips_unlock_then_level_up() {
        let mut s = State::default();
        for _ in 0..3 { s.award_chip(); }
        assert!(s.chips.len() == 6 && s.chips.values().all(|l| *l == 1));
        for _ in 0..6 { s.award_chip(); }
        assert!(s.chips.values().all(|l| *l == 2));
    }

    #[test]
    fn survives_reload_and_keeps_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("navi.json");
        let mut store = Store::open(&path).unwrap();
        store.state.remember("Thích cà phê đen");
        store.save().unwrap();
        assert_eq!(Store::open(&path).unwrap().state.memories[0].text, "Thích cà phê đen");
        fs::write(&path, "{hỏng").unwrap();
        assert!(Store::open(&path).unwrap().state.memories.is_empty());
        assert!(fs::read_dir(dir.path()).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().ends_with(".broken")));
    }
}
