//! AI chạy ngay trên điện thoại (Gemma 4 E2B), nối với `PocketPlugin.kt`.
//!
//! Model nhỏ chỉ chọn lệnh hoặc nói chuyện ngắn. Việc nào giao cho nó, lệnh nào được chạy và câu báo kết quả
//! đều do quy tắc ở đây quyết định, vì model nhỏ không tự biết khi nào mình sai.

use chrono::{Datelike, Days, Local, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{phone, quick, store::{DUE_FORMAT, Language, State}, tools};

/// Kỹ năng không giao cho model nhỏ: xóa trí nhớ là việc khó lấy lại.
const KEPT_AWAY: [&str; 3] = ["forget", "search_knowledge", "read_knowledge"];
/// Kiểm tra phần này ngay trên máy tính thì cũng dùng danh sách của điện thoại.
#[cfg(test)]
const DEVICE: &[&str] = &phone::ALL;
#[cfg(not(test))]
const DEVICE: &[&str] = phone::NAMES;
/// Số token tối đa cho một lệnh hoặc lời nói ngắn, và cho một câu trả lời kiến thức.
pub const SHORT: usize = 160;
pub const LONG: usize = 300;
const MAX_CALLS: usize = 3;
const MAX_CHARS: usize = 240;
/// Dài hơn mức này thì tràn cửa sổ 4096 token của model, vì lời dặn và khai báo kỹ năng đã chiếm phần lớn.
pub const MAX_ALONE: usize = 1000;

#[derive(Clone, Deserialize, Serialize)]
pub struct Status {
    /// none, waiting, downloading, checking hoặc ready.
    pub status: String,
    pub done: u64,
    pub total: u64,
    pub problem: String,
    /// Máy nóng thì Android hoãn mọi lượt tải nền.
    #[serde(default)]
    pub hot: bool,
    #[serde(default, skip_serializing)]
    pub online: bool,
    #[serde(default, skip_serializing)]
    pub loaded: bool,
}

#[derive(Debug, Deserialize)]
pub struct Answer {
    pub text: String,
    pub calls: Vec<Call>,
}

#[derive(Debug, Deserialize)]
pub struct Call {
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, PartialEq)]
pub enum Plan {
    Say(String),
    Do(Vec<(String, Value)>),
    /// Quá sức hoặc không chắc: để AI trên mạng làm.
    Pass,
}

pub fn prompt(state: &State) -> String {
    let s = &state.settings;
    let today = Local::now();
    let user = if s.user_name.trim().is_empty() { "the user" } else { s.user_name.trim() };
    let mut text = format!(
        "You are {}, a fiery and loyal NetNavi living in {user}'s phone. You talk like a battle partner: warm, bold, never offering generic help. Reply in one or two short {} sentences, no emoji, no markdown. \
Use a tool whenever the user asks for something a tool can do. Never claim an action is done without calling its tool. \
When a tool fits, call it right away without saying anything first. If no tool fits, just talk. \
Use set_alarm to wake the user, set_timer for a countdown, add_task only for reminders with content. \
If you are not sure about a fact, say you do not know. Today is {}. Tomorrow is {}. Each message ends with the time it was sent.",
        s.navi_name.trim(), if s.language == Language::En { "English" } else { "Vietnamese" },
        today.format("%A, %Y-%m-%d"), (today + Days::new(1)).format("%A, %Y-%m-%d"),
    );
    list(&mut text, "Open tasks:", state.tasks.iter().filter(|t| !t.done).take(12).map(|t| format!("- id {}: {}", t.id, short(&t.title))).collect());
    background(&mut text, state);
    text
}

fn list(text: &mut String, title: &str, lines: Vec<String>) {
    if !lines.is_empty() {
        text.push_str(&format!("\n\n{title}\n{}", lines.join("\n")));
    }
}

fn short(text: &str) -> String {
    text.chars().take(160).collect::<String>().replace('\n', " ")
}

fn background(text: &mut String, state: &State) {
    let last = |n: usize, all: usize| all.saturating_sub(n);
    list(text, "About the user:", state.memories[last(12, state.memories.len())..].iter().map(|m| format!("- {}", short(&m.text))).collect());
    list(text, "Just before this:", state.chat[last(4, state.chat.len())..].iter()
        .map(|l| format!("{}: {}", if l.who == "user" { "User" } else { "You" }, short(&l.text))).collect());
}

/// Lời dặn khi không có mạng mà người dùng hỏi kiến thức. Kèm lời dặn chọn lệnh thì model né câu hỏi, nên phải tách riêng.
pub fn answer_prompt(state: &State) -> String {
    let s = &state.settings;
    let user = if s.user_name.trim().is_empty() { "the user" } else { s.user_name.trim() };
    let mut text = format!(
        "You are {}, a fiery and loyal NetNavi living in {user}'s phone. The phone is offline, so you answer from your own knowledge. \
Answer the question directly and correctly in at most four short sentences, in the same language as the question. Give the main facts first. No emoji, no markdown, no lists. \
Never invent names, numbers or dates: if you truly do not know, say so and tell what you do know about the topic. Today is {}.",
        s.navi_name.trim(), Local::now().format("%A, %Y-%m-%d"),
    );
    background(&mut text, state);
    text
}

/// Khai báo gọn bằng tiếng Anh, vì model nhỏ hiểu tiếng Anh chắc hơn.
pub fn declarations(state: &State) -> Value {
    let mut english = State::default();
    english.settings = state.settings.clone();
    english.settings.language = Language::En;
    english.settings.knowledge_dir.clear();
    tools::definitions_with(&english, DEVICE).into_iter().filter(|t| !KEPT_AWAY.contains(&t.0)).map(|(name, description, mut schema)| {
        let description = match name {
            "add_task" => "Save a task or reminder. Convert any time the user gives to absolute local time.",
            "add_note" => "Save a note the user dictates, such as \"write this down\" or \"note that\". Not a reminder.",
            _ => description,
        };
        let about = |field: &str| match (name, field) {
            ("add_task", "due") => Some("YYYY-MM-DDTHH:MM, local time. Omit if none."),
            ("set_alarm", "time") => Some("HH:MM, 24-hour"),
            ("set_volume", "percent") => Some("0 to 100"),
            _ => None,
        };
        if let Some(schema) = schema.as_object_mut() {
            schema.remove("additionalProperties");
        }
        for (field, property) in schema["properties"].as_object_mut().into_iter().flatten() {
            if let Some(property) = property.as_object_mut() {
                property.remove("description");
                if let Some(text) = about(field) {
                    property.insert("description".into(), text.into());
                }
            }
        }
        json!({"name": name, "description": description, "parameters": schema})
    }).collect()
}

/// Có một cụm từ đứng trọn vẹn trong câu hay không. `line` là các từ cách nhau một dấu cách.
fn has(line: &str, phrases: &[&str]) -> bool {
    let line = format!(" {line} ");
    phrases.iter().any(|p| line.contains(&format!(" {p} ")))
}

fn starts(line: &str, phrases: &[&str]) -> bool {
    let line = format!("{line} ");
    phrases.iter().any(|p| line.starts_with(&format!("{p} ")))
}

/// Câu hỏi thật sự, không phải chào hỏi. Model nhỏ hay bịa khi trả lời loại này.
fn asks(message: &str, line: &str) -> bool {
    const TALK: [&str; 16] = ["how are you", "who are you", "are you", "your name", "do you like", "do you want", "what is up", "how is it going",
        "bạn là ai", "cậu là ai", "tên gì", "khỏe không", "thế nào rồi", "có thích", "có buồn", "có vui"];
    const ASK: [&str; 28] = ["what", "who", "whom", "whose", "when", "where", "which", "why", "how", "is", "are", "does", "do", "did", "was", "were", "should", "tell me", "give me", "show me",
        "ai", "khi nào", "ở đâu", "tại sao", "vì sao", "làm sao", "cho tôi biết", "kể"];
    const END: [&str; 6] = ["là gì", "bao nhiêu", "như thế nào", "ở đâu", "khi nào", "mấy giờ"];
    !has(line, &TALK) && (message.trim_end().ends_with('?') || starts(line, &ASK) || has(line, &END))
}

/// Câu hỏi mà kỹ năng trên máy trả lời được.
fn about_phone(line: &str) -> bool {
    has(line, &["task", "tasks", "mission", "missions", "to do", "todo", "remind", "reminder", "reminders", "note", "notes", "battery", "volume", "directions", "get to", "way to", "map", "youtube",
        "nhiệm vụ", "việc", "nhắc", "ghi chú", "pin", "âm lượng", "đường tới", "đường đến", "đường đi", "bản đồ"])
}

/// Câu ra lệnh rõ ràng, nên các từ như "write" ở phía sau chỉ là nội dung.
fn orders(line: &str) -> bool {
    starts(line, &["remind", "note", "write this down", "write down", "add", "play", "put on", "open", "set", "turn", "text", "message", "call", "dial", "search", "find", "wake", "pause", "skip", "stop", "mark", "remember",
        "nhắc", "ghi", "thêm", "mở", "phát", "bật", "tắt", "đặt", "hẹn", "gọi", "nhắn", "tìm", "dừng", "đánh thức", "nhớ"])
}

/// Cần tin mới từ mạng: ngoại tuyến thì mọi câu trả lời đều là đoán.
pub fn needs_news(message: &str, navi: &str) -> bool {
    let line = quick::words(message, navi).join(" ");
    !orders(&line) && !has(&line, &["mean", "define", "definition", "nghĩa"])
        && has(&line, &["weather", "forecast", "news", "latest", "stock price", "gold price", "price of", "exchange rate", "live score", "thời tiết", "dự báo", "tin tức", "tin mới", "tỷ giá", "giá vàng", "giá xăng", "giá cổ phiếu"])
}

pub fn news_reply(state: &State) -> String {
    if state.settings.language == Language::En { "[sad] That needs fresh data from the internet, and I won't make it up. Ask me again when we're online!" } else { "[sad] Câu này cần tin mới từ mạng, tôi không đoán bừa đâu. Có mạng thì hỏi lại tôi nhé!" }.into()
}

/// Lời đáp cho câu hỏi kiến thức. Không lọc `claims`: "the sky is on..." không phải là nói đã làm việc gì.
pub fn answered(answer: &Answer) -> Option<String> {
    let text = tidy(&answer.text);
    (answer.calls.is_empty() && !text.is_empty() && !text.contains("<|")).then_some(text)
}

/// Nhìn câu là biết quá sức, khỏi mất thời gian thử khi còn AI trên mạng.
pub fn too_hard(message: &str, navi: &str) -> bool {
    message.chars().count() > MAX_CHARS || knowledge(message, navi)
}

/// Câu hỏi hay việc chữ nghĩa, không phải lệnh. Không có mạng thì trả lời bằng `answer_prompt`.
pub fn knowledge(message: &str, navi: &str) -> bool {
    const WORK: [&str; 32] = ["translate", "summarize", "summarise", "summary", "explain", "write a", "write an", "write me", "rewrite", "essay", "code", "compare", "calculate", "analyze", "analyse", "plan",
        "news", "weather", "latest", "price", "step by step", "dịch", "tóm tắt", "giải thích", "viết", "so sánh", "phân tích", "tính toán", "lập kế hoạch", "tin tức", "thời tiết", "tỷ giá"];
    let line = quick::words(message, navi).join(" ");
    !orders(&line) && (has(&line, &WORK) || (asks(message, &line) && !about_phone(&line)))
}

/// Câu hỏi: chỉ dùng model nhỏ để tìm lệnh, không nghe nó tự trả lời.
pub fn wants_facts(message: &str, navi: &str) -> bool {
    asks(message, &quick::words(message, navi).join(" "))
}

/// Model nói là đã làm trong khi không gọi lệnh nào.
fn claims(text: &str) -> bool {
    let line: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    has(&line, &["done", "i will remind", "i ll remind", "i have set", "i ve set", "i set", "i turned", "i opened", "i saved", "i added", "i sent", "i called", "i will remember", "i ll remember", "noted", "saved", "scheduled",
        "i will set", "i ll set", "i will wake", "i ll wake", "i will add", "i ll add", "i will save", "i ll save", "i will call", "i ll call", "i will send", "i ll send", "i will open", "i ll open", "i will play", "i ll play",
        "i will turn", "i ll turn", "is set", "are set", "is on", "is off", "opening", "turning on", "turning off", "đã bật", "đã tắt", "đã mở", "đã đặt", "đã lưu", "đã ghi", "đã nhắc", "đã gửi", "đã gọi", "đã thêm", "đã hẹn", "đã dừng", "đã phát", "bật rồi", "tắt rồi", "mở rồi", "đặt rồi", "sẽ đánh thức", "sẽ gọi", "sẽ đặt", "sẽ hẹn", "sẽ bật", "sẽ tắt", "sẽ mở", "sẽ gửi", "sẽ thêm", "sẽ lưu", "sẽ nhắc", "sẽ nhớ", "ghi nhớ"])
}

/// Câu có nêu buổi, hoặc giờ dạng 24 tiếng, nên không phải đoán sáng hay chiều.
fn clear_time(line: &str) -> bool {
    has(line, &["am", "pm", "morning", "afternoon", "evening", "tonight", "night", "noon", "midnight", "minutes", "minute", "hour", "hours", "sáng", "trưa", "chiều", "tối", "đêm", "khuya", "phút", "tiếng"])
        || line.split(' ').any(|w| {
            let hour: String = w.chars().take_while(char::is_ascii_digit).collect();
            w[hour.len()..].starts_with("am") || w[hour.len()..].starts_with("pm")
                || (w[hour.len()..].starts_with([':', 'h']) && hour.parse::<u32>().is_ok_and(|h| h == 0 || h > 12))
        })
}

fn mentions_time(line: &str) -> bool {
    has(line, &["tomorrow", "tonight", "today", "o clock", "noon", "midnight", "ngày mai", "sáng mai", "chiều mai", "tối mai", "tối nay", "chiều nay"])
        || (clear_time(line) && line.contains(|c: char| c.is_ascii_digit()))
}

const WEEKDAYS: [(&str, [&str; 3]); 7] = [("monday", ["thứ hai", "thứ 2", "mondays"]), ("tuesday", ["thứ ba", "thứ 3", "tuesdays"]), ("wednesday", ["thứ tư", "thứ 4", "wednesdays"]),
    ("thursday", ["thứ năm", "thứ 5", "thursdays"]), ("friday", ["thứ sáu", "thứ 6", "fridays"]), ("saturday", ["thứ bảy", "thứ 7", "saturdays"]), ("sunday", ["chủ nhật", "cn", "sundays"])];

fn weekday(line: &str) -> Option<u32> {
    WEEKDAYS.iter().position(|(en, more)| has(line, &[*en]) || has(line, more)).map(|n| n as u32)
}

/// Có nhắc tới thời gian, dù mơ hồ. Rộng hơn `mentions_time`: câu như vậy mà model bỏ trống giờ thì lời nhắc sẽ không bao giờ reo.
fn hints_time(line: &str) -> bool {
    const UNITS: [&str; 18] = ["second", "seconds", "minute", "minutes", "hour", "hours", "day", "days", "week", "weeks", "month", "months", "giờ", "phút", "tiếng", "ngày", "tuần", "tháng"];
    const BEFORE: [&str; 12] = ["at", "by", "before", "after", "around", "until", "lúc", "trước", "sau", "khoảng", "tầm", "đến"];
    let list: Vec<&str> = line.split(' ').collect();
    let count = |w: &str| quick::number(w).is_some() || w.starts_with(|c: char| c.is_ascii_digit()) || ["half", "nửa", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười", "vài"].contains(&w);
    mentions_time(line) || weekday(line).is_some()
        || has(line, &["morning", "afternoon", "evening", "next week", "next month", "this week", "weekend", "every day", "daily", "sáng", "trưa", "chiều", "tối", "mai", "mốt", "hôm nay", "tuần sau", "tuần tới", "tháng sau", "cuối tuần", "mỗi ngày", "hàng ngày"])
        || list.windows(2).any(|w| count(w[0]) && UNITS.contains(&w[1]) || BEFORE.contains(&w[0]) && count(w[1]))
        || list.iter().any(|w| {
            let rest = w.trim_start_matches(|c: char| c.is_ascii_digit());
            rest.len() < w.len() && (rest.starts_with([':', 'h']) || rest == "am" || rest == "pm")
        })
}

/// Đồng hồ chỉ đặt được cho lần kế tiếp tới giờ đó. Câu nêu ngày khác thì không được đặt nhầm ngày.
fn rings_on_the_right_day(line: &str, time: NaiveTime, now: NaiveDateTime) -> bool {
    let tomorrow = now.date() + Days::new(1);
    let ring = if time > now.time() { now.date() } else { tomorrow };
    if has(line, &["every", "everyday", "daily", "weekdays", "weekend", "weekends", "next week", "next month", "day after", "mỗi", "hàng ngày", "hằng ngày", "tuần sau", "tuần tới", "tháng", "mốt", "kia", "cuối tuần", "ngày thường",
        "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december"])
        || line.split(' ').collect::<Vec<_>>().windows(2).any(|w| w[0] == "ngày" && w[1].starts_with(|c: char| c.is_ascii_digit()))
    {
        return false;
    }
    if let Some(day) = weekday(line) {
        return !has(line, &["next"]) && ring.weekday().num_days_from_monday() == day;
    }
    if has(line, &["tomorrow", "mai"]) {
        return ring == tomorrow;
    }
    !has(line, &["today", "this morning", "this afternoon", "this evening", "hôm nay", "sáng nay", "chiều nay"]) || ring == now.date()
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Các số người dùng đọc, mỗi số gộp trọn các cụm liền nhau: "0900 000 000" là một số.
fn numbers(message: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    for word in message.split([' ', '\n', '\t', ',', ';']).filter(|w| !w.is_empty()) {
        if word.chars().any(|c| c.is_ascii_digit()) && !word.chars().any(|c| c.is_alphabetic() || c == ':') {
            all.last_mut().unwrap().push_str(&digits(word));
        } else {
            all.push(String::new());
        }
    }
    all.retain(|n| !n.is_empty());
    all
}

/// Sửa những lỗi vặt của model rồi kiểm lệnh. `Err` nghĩa là không đủ chắc để chạy.
/// `strict`: còn AI trên mạng để nhờ, nên chỗ nào phải đoán thì nhường.
fn check(call: &Call, message: &str, state: &State, strict: bool) -> Result<(String, Value), ()> {
    let line = quick::words(message, &state.settings.navi_name).join(" ");
    let name = call.name.as_str();
    let known = declarations(state);
    let schema = known.as_array().and_then(|l| l.iter().find(|t| t["name"] == name)).ok_or(())?;
    let mut input = json!({});
    for (key, value) in call.arguments.as_object().into_iter().flatten() {
        let kind = &schema["parameters"]["properties"][key]["type"];
        let value = match (kind.as_str(), value) {
            (Some("integer"), v) => json!(v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n < 1e9).ok_or(())? as u64),
            (Some("boolean"), Value::String(s)) => json!(s.eq_ignore_ascii_case("true")),
            (Some("boolean"), v) if v.is_boolean() => v.clone(),
            (Some("string"), Value::String(s)) if s.trim().is_empty() => continue,
            (Some("string"), Value::String(s)) => json!(s.trim()),
            (Some("string"), Value::Number(n)) => json!(n.to_string()),
            (Some(_), _) => return Err(()),
            (None, _) => continue,
        };
        input[key] = value;
    }
    for key in schema["parameters"]["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if input.get(key).is_none() {
            return Err(());
        }
    }
    let given = input.clone();
    let text = |key: &str| given[key].as_str().unwrap_or("").to_string();
    let said = message.to_lowercase();
    match name {
        "media" | "play_music" => {
            // Model hay tự điền app=music.
            if !said.contains(&text("app").to_lowercase()) || ["music", "nhạc", "music app"].contains(&text("app").to_lowercase().as_str()) {
                input.as_object_mut().ok_or(())?.remove("app");
            }
            if name == "media" && !["play", "pause", "next", "previous"].contains(&text("action").as_str()) {
                return Err(());
            }
        }
        "search" if !["youtube", "web"].contains(&text("where").as_str()) => return Err(()),
        // Tìm kiếm là gửi câu chữ ra ngoài, nên người dùng phải bảo tìm.
        "search" if !has(&line, &["search", "find", "look up", "look for", "google", "youtube", "video", "videos", "clip", "clips", "watch", "show me", "tìm", "tra", "tra cứu", "kiếm", "xem"]) => return Err(()),
        // Người dùng chỉ kể chuyện thì không tự thêm việc.
        "add_task" if !hints_time(&line) && !has(&line, &["remind", "forget", "task", "mission", "todo", "to do", "need to", "have to", "must", "add", "nhắc", "quên", "nhiệm vụ", "việc", "phải", "cần", "thêm"]) => return Err(()),
        "add_task" => match input["due"].as_str().map(|d| d.replace(' ', "T")) {
            Some(due) => {
                let due = NaiveDateTime::parse_from_str(due.get(..16).unwrap_or(&due), DUE_FORMAT).map_err(|_| ())?;
                if due <= Local::now().naive_local() || (strict && !clear_time(&line)) {
                    return Err(());
                }
                input["due"] = json!(due.format(DUE_FORMAT).to_string());
            }
            None if hints_time(&line) => return Err(()),
            None => {}
        },
        "set_alarm" => {
            let time = NaiveTime::parse_from_str(&text("time"), "%H:%M").map_err(|_| ())?;
            if (strict && !clear_time(&line)) || !rings_on_the_right_day(&line, time, Local::now().naive_local()) {
                return Err(());
            }
            input["time"] = json!(time.format("%H:%M").to_string());
        }
        "search_notes" => {
            let query = text("query");
            let words: Vec<&str> = query.split_whitespace().filter(|w| !["all", "my", "the", "note", "notes", "tất", "cả", "ghi", "chú"].contains(&w.to_lowercase().as_str())).collect();
            input["query"] = json!(words.join(" "));
        }
        "set_timer" if !(1..=86_400).contains(&input["seconds"].as_u64().unwrap_or(0)) => return Err(()),
        "set_volume" => {
            // Không nêu mức thì model đoán bừa, có khi xin nhỏ lại thành to hơn.
            let level = line.split(' ').any(|w| quick::number(w).is_some()) || has(&line, &["half", "max", "maximum", "full", "mute", "một nửa", "tối đa"]);
            if !level || input["percent"].as_u64().unwrap_or(101) > 100 {
                return Err(());
            }
        }
        "complete_task" if !state.tasks.iter().any(|t| !t.done && Some(t.id) == input["id"].as_u64()) => return Err(()),
        "open_link" => {
            let url = text("url").to_lowercase();
            let host = url.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").split('/').next().unwrap_or("").to_string();
            if host.is_empty() || !said.contains(&host) {
                return Err(());
            }
        }
        // Số điện thoại phải đúng là số người dùng vừa đọc.
        "dial" | "draft_message" if input.get("number").is_some() => {
            let number = digits(&text("number"));
            if number.len() < 2 || !numbers(message).contains(&number) {
                return Err(());
            }
        }
        _ => {}
    }
    Ok((name.into(), input))
}

/// Đôi khi model viết lệnh hỏng dấu thành chữ, ví dụ `media{action:<|"|>next<|"|>}`. Cứu lại được thì dùng.
fn rescue(text: &str) -> Option<Call> {
    const QUOTE: &str = "<|\"|>";
    let text = text.trim().trim_start_matches("<|tool_call>").trim_start_matches("call:");
    if let Some(action) = text.strip_prefix("media ") {
        return Some(Call { name: "media".into(), arguments: json!({"action": action}) });
    }
    let (name, rest) = text.split_once('{')?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
        return None;
    }
    let mut rest = rest.rsplit_once('}')?.0.trim();
    let mut arguments = json!({});
    while !rest.is_empty() {
        let (key, after) = rest.split_once(':')?;
        let (value, left) = match after.strip_prefix(QUOTE) {
            Some(quoted) => { let (v, left) = quoted.split_once(QUOTE)?; (json!(v), left) }
            None => { let (v, left) = after.split_once(',').map_or((after, ""), |(v, _)| (v, &after[v.len()..])); (serde_json::from_str(v.trim()).ok()?, left) }
        };
        arguments[key.trim().trim_matches('"')] = value;
        rest = left.trim_start().trim_start_matches(',').trim_start();
    }
    Some(Call { name: name.into(), arguments })
}

/// `alone`: không có AI trên mạng để nhờ, nên phải tự nói cho xong.
pub fn plan(mut answer: Answer, message: &str, state: &State, alone: bool) -> Plan {
    if answer.calls.is_empty() {
        answer.calls.extend(rescue(&answer.text));
    }
    let english = state.settings.language == Language::En;
    let unsure = || if alone {
        Plan::Say(if english { "[thinking] I'm not sure I got that right, so I didn't do anything. Could you say it another way?" } else { "[thinking] Tôi chưa chắc đã hiểu đúng nên chưa làm gì. Cậu nói lại cách khác nhé?" }.into())
    } else {
        Plan::Pass
    };
    let line = quick::words(message, &state.settings.navi_name).join(" ");
    // Người dùng ra lệnh mà không có lệnh nào chạy được thì mọi lời đáp đều dễ bị hiểu là đã làm.
    let ordered = orders(&line);
    if answer.calls.is_empty() {
        let text = tidy(&answer.text);
        let first = text.split(' ').next().unwrap_or("");
        let broken = text.contains("<|") || text.contains(['{', '}']) || tools::definitions_with(state, DEVICE).iter().any(|t| t.0 == first);
        // Điều đáng nhớ mà model nhỏ quên lưu.
        let fact = !alone && starts(&line, &["my", "i like", "i love", "i hate", "i prefer", "i live", "i work", "i am allergic", "i m allergic", "tôi thích", "tôi ghét", "tôi sống", "tôi làm", "tôi bị dị ứng", "con tôi", "vợ tôi", "chồng tôi", "sinh nhật"]);
        if text.is_empty() || broken || fact || ordered || claims(&text) || (!alone && wants_facts(message, &state.settings.navi_name)) {
            return unsure();
        }
        return Plan::Say(text);
    }
    if answer.calls.len() > MAX_CALLS {
        return unsure();
    }
    let Ok(mut calls) = answer.calls.iter().map(|c| check(c, message, state, !alone)).collect::<Result<Vec<_>, _>>() else {
        // Lệnh thừa kèm lời nói tử tế: bỏ lệnh, giữ lời.
        let text = tidy(&answer.text);
        return if alone && !ordered && !text.is_empty() && !text.contains(['{', '<']) && !claims(&text) { Plan::Say(text) } else { unsure() };
    };
    // Model lặp lại y hệt một lệnh thì chỉ làm một lần.
    let mut seen = Vec::new();
    calls.retain(|c| !seen.contains(c) && { seen.push(c.clone()); true });
    // Câu ghép mà chỉ có một lệnh, và lệnh đó không chứa phần nối: có thể đã sót một việc.
    if !alone && calls.len() == 1 {
        let said = format!(" {} ", message.to_lowercase());
        let used = calls[0].1.to_string().to_lowercase();
        if [" and ", " then ", " và ", " rồi ", " sau đó "].iter().any(|j| said.contains(j) && !used.contains(j)) {
            return Plan::Pass;
        }
    }
    Plan::Do(calls)
}

/// Bỏ ký hiệu và giờ gửi mà model chép lại, ví dụ "Good morning. Time: 06:49.".
fn tidy(text: &str) -> String {
    let clock = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_ascii_digit());
        (w.contains(':') || w.matches('-').count() == 2) && w.chars().all(|c| c.is_ascii_digit() || matches!(c, ':' | '-' | 'T'))
    };
    let text = text.split("(Sent at").next().unwrap_or("").replace(['*', '#', '`'], "");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    while words.last().is_some_and(|w| clock(w)) {
        words.pop();
        if words.last().is_some_and(|w| w.eq_ignore_ascii_case("time:")) {
            words.pop();
        }
    }
    words.join(" ")
}

/// Câu nào cũng kèm giờ: ngoài việc tính giờ, thiếu dòng này model hay viết hỏng cú pháp gọi lệnh.
pub fn stamp(message: &str) -> String {
    format!("{message}\n(Sent at {}.)", Local::now().format("%H:%M"))
}

/// Câu báo kết quả, do app soạn để luôn đúng với việc đã xảy ra. `done` là kết quả của kỹ năng.
pub fn report(name: &str, input: &Value, done: &str, state: &State) -> String {
    let english = state.settings.language == Language::En;
    let pick = |vi: String, en: String| if english { en } else { vi };
    let text = |key: &str| input[key].as_str().unwrap_or("");
    let when = |due: &str| NaiveDateTime::parse_from_str(due, DUE_FORMAT)
        .map(|d| d.format(if english { "%A, %B %-d at %H:%M" } else { "%H:%M ngày %d/%m" }).to_string()).unwrap_or_default();
    if let Some(command) = quick::Command::from_call(name, input) {
        return command.line(done, english);
    }
    match name {
        "add_task" if text("due").is_empty() => pick(format!("Đã nhận nhiệm vụ: {}!", text("title")), format!("Mission accepted: {}!", text("title"))),
        "add_task" => pick(format!("Đã nhận! Tôi sẽ nhắc cậu lúc {}: {}.", when(text("due")), text("title")), format!("Got it! I'll remind you on {}: {}.", when(text("due")), text("title"))),
        "list_tasks" => {
            let open: Vec<String> = state.tasks.iter().filter(|t| !t.done)
                .map(|t| t.due.as_deref().map_or(t.title.clone(), |d| format!("{} ({})", t.title, when(d)))).collect();
            match open.len() {
                0 => pick("Không còn nhiệm vụ nào, cậu rảnh rồi!".into(), "No open missions. You're all clear!".into()),
                n => pick(format!("Cậu có {n} nhiệm vụ: {}.", open.join("; ")), format!("You have {n} open mission{}: {}.", if n == 1 { "" } else { "s" }, open.join("; "))),
            }
        }
        "complete_task" => {
            let title = state.tasks.iter().find(|t| Some(t.id) == input["id"].as_u64()).map_or("", |t| t.title.as_str());
            pick(format!("Hoàn thành \"{title}\"! Mình được thưởng một chip!"), format!("\"{title}\" is done! We earned a battle chip!"))
        }
        "remember" => pick(format!("Tôi nhớ rồi: {}.", text("fact").trim_end_matches('.')), format!("I'll remember that: {}.", text("fact").trim_end_matches('.'))),
        "add_note" => pick(format!("Đã ghi chú: {}.", text("text").trim_end_matches('.')), format!("Noted: {}.", text("text").trim_end_matches('.'))),
        "search_notes" => {
            let found = done != "Không tìm thấy ghi chú.";
            if found { pick(format!("Ghi chú của cậu: {}", done.replace('\n', "; ")), format!("Your notes: {}", done.replace('\n', "; "))) } else { pick(done.into(), "I found no notes.".into()) }
        }
        "open_link" => pick(format!("Mở {} đây!", text("url")), format!("Opening {}!", text("url"))),
        "start_battle" => pick("Jack in! Vào trận thôi!".into(), "Jack in! Let's fight!".into()),
        "play_music" => pick(format!("Đang mở {}!", text("query")), format!("Here comes {}!", text("query"))),
        "search" => pick(format!("Đang tìm {}, cậu chọn kết quả nhé!", text("query")), format!("Searching for {}. Pick the one you want!", text("query"))),
        "show_map" => pick(format!("Mở bản đồ tới {} đây!", text("place")), format!("Opening the map at {}!", text("place"))),
        "dial" => pick(format!("Số {} đã sẵn trên màn hình, cậu bấm gọi nhé!", text("number")), format!("{} is ready. You press call!", text("number"))),
        "draft_message" if !text("number").is_empty() => pick(format!("Tin gửi {} đã soạn sẵn, cậu xem lại rồi bấm gửi nhé!", text("number")), format!("Your message to {} is ready. Check it and press send!", text("number"))),
        "draft_message" => pick("Tin đã soạn sẵn, cậu xem lại rồi bấm gửi nhé!".into(), "Your message is ready. Check it and press send!".into()),
        _ => {
            let levels = quick::percents(done);
            match levels[..] {
                [battery, volume] => pick(format!("Pin còn {battery}%, âm lượng {volume}%."), format!("Battery's at {battery}% and volume at {volume}%.")),
                _ => done.into(),
            }
        }
    }
}

#[cfg(target_os = "android")]
mod imp {
    use std::{sync::{OnceLock, atomic::{AtomicBool, Ordering}}, time::Duration};

    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use tauri::{Wry, plugin::{Builder, PluginHandle, TauriPlugin}};

    use super::{Answer, Status};

    static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();
    /// GPU đã treo một lần: không thử nữa cho tới khi mở lại app.
    static STUCK: AtomicBool = AtomicBool::new(false);
    const STUCK_TEXT: &str = "AI trên máy bị treo. Đóng hẳn NetNavi rồi mở lại giúp tôi nhé.";

    pub fn plugin() -> TauriPlugin<Wry> {
        Builder::new("pocket")
            .setup(|_, api| {
                let _ = HANDLE.set(api.register_android_plugin("vn.personal.netnavi", "PocketPlugin")?);
                Ok(())
            })
            .build()
    }

    async fn run<T: DeserializeOwned>(command: &str, args: Value) -> Result<T, String> {
        let handle = HANDLE.get().ok_or("AI trên máy chưa sẵn sàng")?;
        handle.run_mobile_plugin_async(command, args).await.map_err(|e| e.to_string())
    }

    pub async fn status() -> Result<Status, String> {
        run("state", json!({})).await
    }

    pub async fn download() -> Result<(), String> {
        run::<Value>("download", json!({})).await.map(|_| ())
    }

    pub async fn remove() -> Result<(), String> {
        if STUCK.load(Ordering::Relaxed) {
            return Err(STUCK_TEXT.into());
        }
        let work = run::<Value>("remove", json!({}));
        tokio::time::timeout(Duration::from_secs(60), work).await.unwrap_or_else(|_| Err("AI trên máy đang bận. Tôi sẽ xóa model ngay khi nó xong việc.".into())).map(|_| ())
    }

    pub async fn prepare(system: String, tools: Value) -> Result<(), String> {
        if STUCK.load(Ordering::Relaxed) {
            return Ok(());
        }
        run::<Value>("prepare", json!({"system": system, "tools": tools.to_string()})).await.map(|_| ())
    }

    pub async fn think(system: String, tools: Value, message: String, quiet: bool, limit: usize, loaded: bool) -> Result<Answer, String> {
        if STUCK.load(Ordering::Relaxed) {
            return Err(STUCK_TEXT.into());
        }
        // Lần nạp đầu tiên mất khoảng 35 giây vì phải dịch model cho GPU.
        let wait = Duration::from_secs(if loaded { 60 } else { 140 });
        let work = run("think", json!({"system": system, "tools": tools.to_string(), "message": message, "quiet": quiet, "limit": limit}));
        tokio::time::timeout(wait, work).await.unwrap_or_else(|_| {
            STUCK.store(true, Ordering::Relaxed);
            Err(STUCK_TEXT.into())
        })
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use serde_json::Value;

    use super::{Answer, Status};

    const ONLY_PHONE: &str = "Chỉ dùng được trên điện thoại";

    pub async fn status() -> Result<Status, String> { Err(ONLY_PHONE.into()) }
    pub async fn download() -> Result<(), String> { Err(ONLY_PHONE.into()) }
    pub async fn remove() -> Result<(), String> { Err(ONLY_PHONE.into()) }
    pub async fn prepare(_: String, _: Value) -> Result<(), String> { Ok(()) }
    pub async fn think(_: String, _: Value, _: String, _: bool, _: usize, _: bool) -> Result<Answer, String> { Err(ONLY_PHONE.into()) }
}

pub use imp::*;

#[tauri::command]
pub async fn pocket_state() -> Result<Status, String> {
    status().await
}

#[tauri::command]
pub async fn pocket_download() -> Result<(), String> {
    download().await
}

/// Hủy tải hoặc xóa model.
#[tauri::command]
pub async fn pocket_remove() -> Result<(), String> {
    remove().await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let mut s = State::default();
        s.settings.language = Language::En;
        s.add_task("Call the supplier", None).unwrap();
        s
    }

    fn call(name: &str, arguments: Value) -> Answer {
        Answer { text: String::new(), calls: vec![Call { name: name.into(), arguments }] }
    }

    fn talk(text: &str) -> Answer {
        Answer { text: text.into(), calls: vec![] }
    }

    #[test]
    fn sends_only_hard_work_to_the_cloud() {
        for hard in ["What does DMAIC stand for?", "Translate this to Vietnamese: good morning", "Why is the sky blue", "Write a poem about Chelsea", "What's the weather tomorrow?",
            "Explain ream defects", "Who won the match last night?", "Dịch câu này sang tiếng Anh", "Giải thích DMAIC", "Thủ đô của Pháp là gì"] {
            assert!(too_hard(hard, "Astra"), "{hard}");
        }
        for easy in ["It's too dark in here, give me some light", "Remind me to write a report tomorrow at 3 pm", "What do I have to do today?", "How do I get to Ben Thanh Market?", "I had a rough day at work.",
            "How are you?", "Find the latest Chelsea news on YouTube", "Hey Astra, what's on my task list?", "Let's fight some viruses!", "Nhắc tôi viết báo cáo lúc 9 giờ sáng mai", "Cậu khỏe không?", "Tối quá, soi sáng giúp tôi"] {
            assert!(!too_hard(easy, "Astra"), "{easy}");
        }
        assert!(too_hard(&"word ".repeat(60), "Astra"));
    }

    #[test]
    fn small_talk_stays_but_answers_to_questions_do_not() {
        let s = state();
        assert_eq!(plan(talk("Hang in there, partner!"), "I had a rough day", &s, false), Plan::Say("Hang in there, partner!".into()));
        assert_eq!(plan(talk("It means something."), "What's on the map of Mars?", &s, false), Plan::Pass);
        assert!(matches!(plan(talk("It means something."), "What does DMAIC mean?", &s, true), Plan::Say(t) if t == "It means something."));
        // Lệnh viết hỏng thành chữ: cứu nếu đọc được, còn không thì không bao giờ nói ra.
        assert_eq!(plan(talk("media{action:<|\"|>previous<|\"|>,app:<|\"|>music<|\"|>}"), "Go back one track", &s, true), Plan::Do(vec![("media".into(), json!({"action": "previous"}))]));
        assert_eq!(plan(talk("call:set_timer{label:<|\"|>Tea, hot<|\"|>,seconds:300}"), "5 minute tea timer", &s, true), Plan::Do(vec![("set_timer".into(), json!({"seconds": 300, "label": "Tea, hot"}))]));
        assert_eq!(plan(talk("list_tasks{}"), "What's on my list?", &s, false), Plan::Do(vec![("list_tasks".into(), json!({}))]));
        assert_eq!(plan(talk("media pause"), "Stop the song please", &s, false), Plan::Do(vec![("media".into(), json!({"action": "pause"}))]));
        assert_eq!(plan(talk("media control"), "Go back one track", &s, false), Plan::Pass);
        assert_eq!(plan(talk("A lovely date."), "My daughter's birthday is on May 4th", &s, false), Plan::Pass);
        assert_eq!(plan(talk("media{action:<|\"|>prev"), "Go back one track", &s, false), Plan::Pass);
        for (said, message) in [("I'll wake you at 7!", "Wake me at 7"), ("Seven it is, partner!", "Wake me at 7"), ("Your alarm is set.", "I need to be up at 7"), ("Wi-Fi tắt rồi!", "Tắt wifi")] {
            assert!(matches!(plan(talk(said), message, &s, true), Plan::Say(t) if t.starts_with("[thinking]")), "{message}");
        }
        // Lệnh hỏng kèm lời nói cũng vậy.
        let mixed = Answer { text: "Sure thing!".into(), calls: vec![Call { name: "set_alarm".into(), arguments: json!({"time": "99"}) }] };
        assert!(matches!(plan(mixed, "Wake me at 7", &s, true), Plan::Say(t) if t.starts_with("[thinking]")));
        // Nói suông là đã làm thì không được để lọt, kể cả khi không có mạng.
        assert_eq!(plan(talk("Done! The light is on."), "Light please", &s, false), Plan::Pass);
        assert!(matches!(plan(talk("I'll remind you!"), "Keep me on time", &s, true), Plan::Say(t) if t.starts_with("[thinking]")));
    }

    #[test]
    fn fixes_small_mistakes() {
        let s = state();
        let run = |a: Answer, m: &str| match plan(a, m, &s, false) { Plan::Do(mut c) => c.remove(0).1, other => panic!("{m}: {other:?}") };
        assert_eq!(run(call("set_timer", json!({"seconds": 720.0})), "Tell me when twelve minutes have passed"), json!({"seconds": 720}));
        assert_eq!(run(call("media", json!({"action": "next", "app": "music"})), "Skip this music, I hate it"), json!({"action": "next"}));
        assert_eq!(run(call("play_music", json!({"query": "Numb", "app": "Spotify"})), "Play Numb on spotify"), json!({"query": "Numb", "app": "Spotify"}));
        assert_eq!(run(call("play_music", json!({"query": "Numb", "app": "YouTube Music"})), "Play Numb on YouTube Music"), json!({"query": "Numb", "app": "YouTube Music"}));
        assert_eq!(run(call("add_task", json!({"title": "Buy 5 boxes of tea"})), "Remind me to buy 5 boxes of tea"), json!({"title": "Buy 5 boxes of tea"}));
        assert_eq!(run(call("add_task", json!({"title": "Học tiếng Anh"})), "Nhắc tôi học tiếng Anh"), json!({"title": "Học tiếng Anh"}));
        let twice = Answer { text: String::new(), calls: (0..2).map(|_| Call { name: "set_timer".into(), arguments: json!({"seconds": 300}) }).collect() };
        assert_eq!(plan(twice, "Five minute timer", &s, false), Plan::Do(vec![("set_timer".into(), json!({"seconds": 300}))]));
        assert_eq!(run(call("search_notes", json!({"query": "all notes"})), "What notes do I have?"), json!({"query": ""}));
        assert_eq!(run(call("search_notes", json!({"query": "rollers"})), "Find my rollers note"), json!({"query": "rollers"}));
        assert_eq!(run(call("flashlight", json!({"on": "true", "extra": 1})), "Too dark"), json!({"on": true}));
        assert_eq!(run(call("add_task", json!({"title": "Buy milk and eggs", "due": ""})), "Remind me to buy milk and eggs"), json!({"title": "Buy milk and eggs"}));
        assert_eq!(run(call("draft_message", json!({"text": "Late", "number": "0900000000"})), "Text 0900 000 000 that I'm late")["number"], "0900000000");
    }

    #[test]
    fn refuses_to_guess() {
        let s = state();
        for (answer, message) in [
            (call("format_phone", json!({})), "Clean up"),
            (call("forget", json!({"id": 1})), "Forget it"),
            (call("complete_task", json!({"id": 99})), "I finished it"),
            (call("add_task", json!({"title": "Meet", "due": "2020-01-01T09:00"})), "Remind me to meet at 9 am"),
            (call("add_task", json!({"title": "Meet"})), "Remind me to meet at 9 am"),
            (call("add_task", json!({"title": "Meet", "due": "2099-01-01T09:00"})), "Remind me to meet at 9"),
            (call("set_alarm", json!({"time": "07:00"})), "Wake me at 7"),
            (call("set_alarm", json!({"time": "07:00"})), "Wake me at 7 am every day"),
            (call("add_task", json!({"title": "Meet"})), "Remind me to meet at 9"),
            (call("add_task", json!({"title": "Meet"})), "Remind me to meet at nine o'clock"),
            (call("add_task", json!({"title": "Tea"})), "Remind me about the tea in five minutes"),
            (call("add_task", json!({"title": "Report"})), "Remind me to send the report on Monday"),
            (call("add_task", json!({"title": "Họp"})), "Nhắc tôi họp lúc 9 giờ"),
            (call("add_task", json!({"title": "Họp"})), "Nhắc tôi họp 8h30"),
            (call("add_task", json!({"title": "Họp"})), "Nhắc tôi họp thứ hai"),
            (call("add_task", json!({"title": "Họp"})), "Nhắc tôi họp tuần sau"),
            (call("draft_message", json!({"text": "Late", "number": "090123456"})), "Text 0901234567 that I'm late"),
            (call("draft_message", json!({"text": "Late", "number": "0901234"})), "Text 0901 234 567 that I'm late"),
            (call("search", json!({"query": "blood test", "where": "web"})), "I'm worried about my blood test"),
            (call("set_alarm", json!({"time": "25:00"})), "Wake me at 1 am"),
            (call("set_volume", json!({"percent": 50})), "Make the music quieter"),
            (call("open_link", json!({"url": "evil.com"})), "Open that page"),
            (call("dial", json!({"number": "0911"})), "Call my mom"),
            (call("flashlight", json!({"on": true})), "Turn on the light and open YouTube"),
            (call("set_timer", json!({})), "Start a timer"),
            (call("add_task", json!({"title": "Rest and relax"})), "I'm so tired today"),
        ] {
            assert_eq!(plan(answer, message, &s, false), Plan::Pass, "{message}");
        }
        // Không có ai để nhờ thì nói thật là chưa làm.
        assert!(matches!(plan(call("dial", json!({"number": "0911"})), "Call my mom", &s, true), Plan::Say(_)));
        // Giờ mơ hồ thì vẫn đặt, vì câu báo luôn đọc lại giờ.
        assert!(matches!(plan(call("set_alarm", json!({"time": "07:00"})), "Wake me at 7", &s, true), Plan::Do(_)));
    }

    #[test]
    fn private_talk_stays_off_the_network() {
        let mut s = state();
        s.log("user", "open words");
        s.settings.pocket = crate::store::Pocket::Only;
        s.log("user", "secret words");
        s.settings.pocket = crate::store::Pocket::First;
        // Vẫn đúng sau khi lưu ra file rồi đọc lại.
        let s: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        let sent = crate::agent::system_prompt(&s);
        assert!(sent.contains("open words") && !sent.contains("secret words"));
        assert!(prompt(&s).contains("secret words"));
    }

    #[test]
    fn answers_questions_when_offline() {
        let s = state();
        for q in ["What does DMAIC stand for", "Why is the sky blue?", "Thủ đô của Pháp là gì?", "Translate good morning to French", "What does weather mean?"] {
            assert!(too_hard(q, "Astra") && !needs_news(q, "Astra"), "{q}");
        }
        assert!(!knowledge(&format!("Remind me to {}", "check the lehr ".repeat(20)), "Astra"));
        for q in ["What's the weather tomorrow?", "Any news about Chelsea?", "Thời tiết hôm nay thế nào?", "Tỷ giá đô la bao nhiêu"] {
            assert!(needs_news(q, "Astra"), "{q}");
        }
        assert!(!needs_news("Find the latest Chelsea news on YouTube", "Astra"));
        // Câu trả lời đúng có chữ giống như đã làm một việc thì vẫn được nói ra.
        assert_eq!(answered(&talk("Water is set at 0 degrees. It is done by freezing.")).as_deref(), Some("Water is set at 0 degrees. It is done by freezing."));
        assert_eq!(answered(&talk("<|tool_call>x")), None);
        let prompt = answer_prompt(&s);
        assert!(prompt.contains("offline") && !prompt.contains("tool") && !prompt.contains("Call the supplier"));
    }

    #[test]
    fn alarms_never_land_on_another_day() {
        // 2026-12-25 là thứ Sáu.
        let at = |now: &str, time: &str, line: &str| rings_on_the_right_day(line, NaiveTime::parse_from_str(time, "%H:%M").unwrap(), NaiveDateTime::parse_from_str(now, DUE_FORMAT).unwrap());
        for (now, time, line) in [("2026-12-25T22:00", "07:00", "wake me at 7 am"), ("2026-12-25T22:00", "07:00", "wake me at 7 am tomorrow"), ("2026-12-25T22:00", "07:00", "wake me at 7 am on saturday"),
            ("2026-12-25T05:00", "07:00", "wake me at 7 am today"), ("2026-12-25T22:00", "06:00", "đánh thức tôi 6 giờ sáng mai"), ("2026-12-25T22:00", "06:00", "đánh thức tôi 6 giờ sáng thứ bảy")] {
            assert!(at(now, time, line), "{line}");
        }
        for (now, time, line) in [("2026-12-25T05:00", "07:00", "wake me at 7 am tomorrow"), ("2026-12-24T22:00", "07:00", "wake me at 7 am on saturday"), ("2026-12-25T22:00", "07:00", "wake me at 7 am next saturday"),
            ("2026-12-25T22:00", "07:00", "wake me at 7 am today"), ("2026-12-25T22:00", "06:00", "đánh thức tôi 6 giờ sáng ngày 28"), ("2026-12-25T22:00", "06:00", "đánh thức tôi 6 giờ sáng mỗi ngày")] {
            assert!(!at(now, time, line), "{line}");
        }
    }

    #[test]
    fn every_offered_tool_has_a_spoken_report() {
        let mut s = state();
        for language in [Language::En, Language::Vi] {
            s.settings.language = language;
            for tool in declarations(&s).as_array().unwrap() {
                let name = tool["name"].as_str().unwrap();
                let input = json!({"title": "A", "due": "2026-12-26T15:00", "id": 1, "fact": "A", "text": "A", "url": "a.com", "query": "A", "place": "A", "action": "next", "percent": 30, "seconds": 60, "time": "06:15", "on": true, "name": "A"});
                let line = report(name, &input, "Pin 79%, đang sạc. Âm lượng nhạc và video 40%.", &s);
                assert!(!line.trim().is_empty() && (name == "search_notes" || !line.contains("Âm lượng nhạc và video")), "{name}: {line}");
            }
        }
        s.settings.language = Language::En;
        assert_eq!(report("add_task", &json!({"title": "Call", "due": "2026-12-26T15:00"}), "", &s), "Got it! I'll remind you on Saturday, December 26 at 15:00: Call.");
        assert_eq!(report("set_alarm", &json!({"time": "06:15"}), "", &s), "Sent a 06:15 alarm to your Clock!");
    }

    #[test]
    fn declarations_are_english_and_small() {
        let text = declarations(&state()).to_string();
        assert!(text.is_ascii(), "{text}");
        assert!(!text.contains("forget") && text.len() < 7000, "{}", text.len());
        assert!(prompt(&state()).contains("id 1: Call the supplier"));
        assert_eq!(tidy("Good morning. Time: 06:49."), "Good morning.");
        assert_eq!(tidy("I am ready. 06:49"), "I am ready.");
        assert_eq!(tidy("Good to know. Time: 2026-12-25T07:03:00"), "Good to know.");
        assert_eq!(tidy("Take a moment to rest, partner. 2026-12-25"), "Take a moment to rest, partner.");
        assert_eq!(tidy("Rest up. 2026-12-25 07:51"), "Rest up.");
        assert_eq!(tidy("We won 3-1"), "We won 3-1");
        assert_eq!(tidy("Hello **there**\n(Sent at 08:30.)"), "Hello there");
    }
}
