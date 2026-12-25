//! Các kỹ năng của navi. `definitions` khai báo cho model, `run` thực thi trên `State`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use walkdir::WalkDir;

use crate::{phone, store::{Language, Provider, State}};

const MAX_READ: usize = 12_000;
const MAX_READ_LOCAL: usize = 4_000;
const MAX_HITS: usize = 8;
const MAX_PASSAGES: usize = 6;
const MAX_PIECE: usize = 600;

/// Việc giao diện phải làm sau khi công cụ chạy xong.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    StateChanged,
    Battle,
}

pub struct Outcome {
    pub text: String,
    pub effect: Option<Effect>,
}

fn changed(text: String) -> Result<Outcome, String> {
    Ok(Outcome { text, effect: Some(Effect::StateChanged) })
}

fn info(text: String) -> Result<Outcome, String> {
    Ok(Outcome { text, effect: None })
}

/// (tên, mô tả, JSON schema). `open_link` do agent xử lý vì cần người dùng đồng ý.
pub fn definitions(state: &State) -> Vec<(&'static str, &'static str, Value)> {
    definitions_with(state, phone::NAMES)
}

/// `device`: tên những kỹ năng điều khiển thiết bị được dùng.
pub fn definitions_with(state: &State, device: &[&str]) -> Vec<(&'static str, &'static str, Value)> {
    let object = |props: Value, required: Value| json!({"type": "object", "properties": props, "required": required, "additionalProperties": false});
    let id = json!({"type": "integer", "description": "Mã số"});
    let mut tools = vec![
        ("add_task", "Nhận một nhiệm vụ hoặc lời nhắc. Nếu người dùng nêu thời gian, đổi sang giờ địa phương tuyệt đối dựa vào thời điểm ghi ở đầu tin nhắn.",
            object(json!({"title": {"type": "string"}, "due": {"type": "string", "description": "YYYY-MM-DDTHH:MM, giờ địa phương. Bỏ qua nếu không có hạn."}}), json!(["title"]))),
        ("list_tasks", "Xem các nhiệm vụ đang mở kèm mã số.", object(json!({}), json!([]))),
        ("complete_task", "Đánh dấu nhiệm vụ đã xong khi người dùng nói đã làm xong.", object(json!({"id": id}), json!(["id"]))),
        ("remember", "Ghi nhớ lâu dài một sự thật về người dùng (sở thích, thói quen, người thân, công việc). Không lưu mật khẩu, số thẻ hay thông tin nhạy cảm.",
            object(json!({"fact": {"type": "string"}}), json!(["fact"]))),
        ("forget", "Xóa một điều đã nhớ khi người dùng yêu cầu.", object(json!({"id": id}), json!(["id"]))),
        ("add_note", "Ghi lại một ghi chú người dùng đọc cho.", object(json!({"text": {"type": "string"}}), json!(["text"]))),
        ("search_notes", "Tìm trong ghi chú đã lưu. Để trống query để xem tất cả.", object(json!({"query": {"type": "string"}}), json!(["query"]))),
        ("open_link", "Mở một trang web, ví dụ vnexpress.net hay wikipedia.org. Ứng dụng tự hỏi người dùng trước khi mở.", object(json!({"url": {"type": "string"}}), json!(["url"]))),
        ("start_battle", "Mở trận chiến với virus khi người dùng muốn chơi hoặc chiến đấu.", object(json!({}), json!([]))),
    ];
    if !state.settings.knowledge_dir.trim().is_empty() {
        tools.push(("search_knowledge", "Tìm trong kho kiến thức Markdown của người dùng (công việc, kỹ thuật). Dùng trước khi trả lời câu hỏi chuyên môn. Dùng vài từ khóa ngắn.",
            object(json!({"query": {"type": "string"}}), json!(["query"]))));
        tools.push(("read_knowledge", "Đọc một file từ kết quả search_knowledge. File dài chỉ trả về các đoạn quanh từ khóa trong query; cần phần khác thì đọc lại với từ khóa khác.",
            object(json!({"path": {"type": "string"}, "query": {"type": "string"}}), json!(["path", "query"]))));
    }
    tools.extend(device_definitions().into_iter().filter(|t| device.contains(&t.0)));
    if state.settings.language == Language::En {
        for tool in &mut tools {
            tool.1 = english(tool.0);
        }
    }
    tools
}

/// Kỹ năng điều khiển thiết bị. Mỗi nền tảng chỉ dùng những tên có trong `phone::NAMES`.
fn device_definitions() -> Vec<(&'static str, &'static str, Value)> {
    let object = |props: Value, required: Value| json!({"type": "object", "properties": props, "required": required, "additionalProperties": false});
    vec![
        ("open_app", "Mở một ứng dụng đã cài trên thiết bị này theo tên.", object(json!({"name": {"type": "string"}}), json!(["name"]))),
        ("set_alarm", "Đặt báo thức reo chuông trong ứng dụng Đồng hồ, cho lần kế tiếp tới giờ đó. Lời nhắc có nội dung hoặc có ngày thì dùng add_task.",
            object(json!({"time": {"type": "string", "description": "HH:MM, 24 giờ"}, "label": {"type": "string"}}), json!(["time"]))),
        ("set_timer", "Hẹn giờ đếm ngược trong ứng dụng Đồng hồ.", object(json!({"seconds": {"type": "integer"}, "label": {"type": "string"}}), json!(["seconds"]))),
        ("flashlight", "Bật hoặc tắt đèn pin.", object(json!({"on": {"type": "boolean"}}), json!(["on"]))),
        ("set_volume", "Đặt âm lượng, 0 là tắt tiếng. Muốn to hơn hoặc nhỏ hơn thì xem mức hiện tại bằng phone_status trước.",
            object(json!({"percent": {"type": "integer", "description": "0 đến 100"}}), json!(["percent"]))),
        ("media", "Phát tiếp, tạm dừng hoặc chuyển bài trong ứng dụng nhạc. Muốn một bài hay ca sĩ cụ thể thì dùng play_music.",
            object(json!({"action": {"type": "string", "enum": ["play", "pause", "next", "previous"]}, "app": {"type": "string", "description": "Chỉ điền khi người dùng nêu tên ứng dụng"}}), json!(["action"]))),
        ("play_music", "Tìm và phát một bài, ca sĩ hoặc album.",
            object(json!({"query": {"type": "string"}, "app": {"type": "string", "description": "Chỉ điền khi người dùng nêu tên ứng dụng"}}), json!(["query"]))),
        ("phone_status", "Xem mức pin và âm lượng hiện tại.", object(json!({}), json!([]))),
        ("search", "Mở kết quả tìm kiếm cho người dùng xem: video hoặc kênh trong YouTube, hay trên web khi không biết địa chỉ trang.",
            object(json!({"query": {"type": "string"}, "where": {"type": "string", "enum": ["youtube", "web"]}}), json!(["query", "where"]))),
        ("show_map", "Mở bản đồ tại một địa điểm hoặc địa chỉ để xem hoặc tìm đường.", object(json!({"place": {"type": "string"}}), json!(["place"]))),
        ("dial", "Điền số vào màn hình gọi. Người dùng tự bấm gọi. Chỉ dùng số người dùng đưa, không tự đoán.", object(json!({"number": {"type": "string"}}), json!(["number"]))),
        ("draft_message", "Soạn sẵn tin nhắn. Người dùng tự bấm gửi. Bỏ trống number để người dùng chọn ứng dụng và người nhận.",
            object(json!({"text": {"type": "string"}, "number": {"type": "string"}}), json!(["text"]))),
    ]
}

fn english(name: &str) -> &'static str {
    match name {
        "add_task" => "Save a task or reminder. Convert any time the user gives to absolute local time, using the timestamp at the start of their message.",
        "list_tasks" => "List open tasks with their ids.",
        "complete_task" => "Mark a task done when the user says they finished it.",
        "remember" => "Permanently save a fact about the user: preferences, habits, family, work. Call it whenever they share such a fact, even in passing. Never save passwords or card numbers.",
        "forget" => "Delete a remembered fact when the user asks.",
        "add_note" => "Save a note the user dictates.",
        "search_notes" => "Search saved notes. Empty query lists all.",
        "open_link" => "Open a website, such as bbc.com or wikipedia.org. The app asks the user first.",
        "start_battle" => "Open the virus battle game. Call it when the user wants to fight or play.",
        "search_knowledge" => "Search the user's Markdown knowledge base (work, technical). Use it before answering specialist questions. Use a few short keywords.",
        "read_knowledge" => "Read one file found by search_knowledge. A long file returns only the passages around the keywords in query; read again with other keywords for other parts.",
        "open_app" => "Open an app installed on this device by name.",
        "set_alarm" => "Set a ringing alarm in the Clock app for the next time that hour comes. For a reminder with content or a date, use add_task.",
        "set_timer" => "Start a countdown timer in the Clock app.",
        "flashlight" => "Turn the flashlight on or off.",
        "set_volume" => "Set the volume; 0 mutes. For louder or quieter, check the current level with phone_status first.",
        "media" => "Resume, pause or skip tracks in the music app. For a specific song or artist, use play_music. Fill app only if the user names one.",
        "play_music" => "Find and play a song, artist or album. Fill app only if the user names one.",
        "phone_status" => "Check battery level and current volume.",
        "search" => "Show the user search results: videos or channels in YouTube, or the web when you do not know a site's address.",
        "show_map" => "Open the map at a place or address, to view it or get directions.",
        "dial" => "Put a number on the dial screen. The user presses call. Use only a number the user gave you, never guess one.",
        "draft_message" => "Prepare a message. The user presses send. Leave number out to let the user pick the app and recipient.",
        _ => "",
    }
}

pub fn run(state: &mut State, name: &str, input: &Value) -> Result<Outcome, String> {
    let text = |key: &str| input[key].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or(format!("Thiếu '{key}'"));
    let id = || input["id"].as_u64().ok_or("Thiếu 'id'".to_string());
    match name {
        "add_task" => {
            let due = input["due"].as_str().filter(|s| !s.is_empty());
            let task = state.add_task(text("title")?, due)?;
            changed(format!("Đã nhận nhiệm vụ số {}: {} (hạn: {})", task.id, task.title, task.due.as_deref().unwrap_or("không")))
        }
        "list_tasks" => {
            let open: Vec<_> = state.tasks.iter().filter(|t| !t.done)
                .map(|t| format!("{}. {} (hạn: {})", t.id, t.title, t.due.as_deref().unwrap_or("không"))).collect();
            info(if open.is_empty() { "Không có nhiệm vụ đang mở.".into() } else { open.join("\n") })
        }
        "complete_task" => {
            let (title, reward) = state.complete_task(id()?)?;
            changed(format!("Hoàn thành '{title}', +20 XP, nhận {reward}. Cấp hiện tại: {}", state.level()))
        }
        "remember" => {
            let id = state.remember(text("fact")?);
            changed(format!("Đã nhớ (mã {id})."))
        }
        "forget" => {
            let id = id()?;
            let before = state.memories.len();
            state.memories.retain(|m| m.id != id);
            if state.memories.len() == before { Err(format!("Không có điều đã nhớ mang mã {id}")) } else { changed("Đã quên.".into()) }
        }
        "add_note" => {
            let id = state.add_note(text("text")?);
            changed(format!("Đã ghi chú (mã {id})."))
        }
        "search_notes" => {
            let query = input["query"].as_str().unwrap_or("").to_lowercase();
            let hits: Vec<_> = state.notes.iter().filter(|n| n.text.to_lowercase().contains(&query))
                .map(|n| format!("[{}] {}", n.at, n.text)).collect();
            info(if hits.is_empty() { "Không tìm thấy ghi chú.".into() } else { hits.join("\n") })
        }
        "start_battle" => Ok(Outcome { text: "Đã mở trận chiến.".into(), effect: Some(Effect::Battle) }),
        "search_knowledge" => info(search_knowledge(&knowledge_root(state)?, text("query")?)),
        "read_knowledge" => info(read_knowledge(&knowledge_root(state)?, text("path")?, input["query"].as_str().unwrap_or(""), if state.settings.provider == Provider::Local { MAX_READ_LOCAL } else { MAX_READ })?),
        other => Err(format!("Không có kỹ năng '{other}'")),
    }
}

fn knowledge_root(state: &State) -> Result<PathBuf, String> {
    let dir = state.settings.knowledge_dir.trim();
    if dir.is_empty() {
        return Err("Kho kiến thức đang tắt".into());
    }
    Path::new(dir).canonicalize().map_err(|_| "Không mở được thư mục kho kiến thức".into())
}

fn search_knowledge(root: &Path, query: &str) -> String {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(Into::into).collect();
    let mut hits: Vec<(usize, String)> = WalkDir::new(root).into_iter().flatten()
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "md"))
        .filter_map(|e| {
            let body = std::fs::read_to_string(e.path()).ok()?;
            let relative = e.path().strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            let (name, lower) = (relative.to_lowercase(), body.to_lowercase());
            let score: usize = words.iter()
                .map(|w| if name.contains(w) { 5 } else { 0 } + lower.matches(w.as_str()).count().min(3)
                    + if lower.contains(w) { 4 } else { 0 }).sum();
            let line = body.lines().find(|l| { let l = l.to_lowercase(); words.iter().any(|w| l.contains(w)) }).unwrap_or("");
            (score > 0).then(|| (score, format!("{relative}: {}", line.trim().chars().take(200).collect::<String>())))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    hits.truncate(MAX_HITS);
    if hits.is_empty() { "Không tìm thấy tài liệu phù hợp.".into() } else { hits.into_iter().map(|h| h.1).collect::<Vec<_>>().join("\n") }
}

/// Chỉ đọc file .md nằm trong kho, kể cả khi đường dẫn chứa `..` hoặc liên kết.
fn read_knowledge(root: &Path, relative: &str, query: &str, limit: usize) -> Result<String, String> {
    let path = root.join(relative).canonicalize().map_err(|_| format!("Không có file '{relative}'"))?;
    if !path.starts_with(root) || path.extension().is_none_or(|x| x != "md") {
        return Err("Chỉ được đọc file .md trong kho kiến thức".into());
    }
    let body = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let total = body.chars().count();
    if total <= limit {
        return Ok(body);
    }
    let (out, what) = match passages(&body, query, limit) {
        Some(found) => (found, "các đoạn quanh từ khóa"),
        None => (body.chars().take(limit).collect(), "phần đầu file"),
    };
    Ok(format!("{out}\n\n[Đã cắt: chỉ hiển thị {what}, file dài {total} ký tự]"))
}

/// Các đoạn khớp từ khóa nhất, kèm tiêu đề mục và phần chung quanh, theo thứ tự trong file.
/// `None` khi không dòng nào khớp.
fn passages(body: &str, query: &str, limit: usize) -> Option<String> {
    let mut words: Vec<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1).map(Into::into).collect();
    words.sort();
    words.dedup();

    // Khối YAML đầu file chỉ lặp lại tiêu đề và nhãn.
    let mut lines: Vec<&str> = body.lines().collect();
    if lines.first() == Some(&"---") && let Some(end) = lines.iter().skip(1).position(|l| *l == "---") {
        lines.drain(..end + 2);
    }
    // Dòng quá dài (bảng, đoạn văn liền) được chia nhỏ để một dòng không chiếm hết chỗ.
    let pieces: Vec<String> = lines.iter().flat_map(|line| {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() { vec![String::new()] } else { chars.chunks(MAX_PIECE).map(|c| c.iter().collect()).collect() }
    }).collect();
    let lower: Vec<String> = pieces.iter().map(|p| p.to_lowercase()).collect();
    // Từ có ở khắp nơi ("là", "the") gần như không tính điểm; từ hiếm tính nhiều.
    let weights: Vec<f64> = words.iter()
        .map(|w| (lower.len() as f64 / lower.iter().filter(|p| p.contains(w)).count().max(1) as f64).ln()).collect();
    let scores: Vec<f64> = lower.iter()
        .map(|p| words.iter().zip(&weights).filter(|(w, _)| p.contains(w.as_str())).map(|(_, v)| v).sum()).collect();
    let mut hits: Vec<usize> = (0..pieces.len()).filter(|&i| scores[i] > 0.0).collect();
    hits.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    hits.truncate(MAX_PASSAGES);
    if hits.is_empty() {
        return None;
    }

    let mut kept = vec![false; pieces.len()];
    let mut left = limit;
    let mut keep = |i: usize| {
        // +5: dấu xuống dòng và dấu "[…]" nếu đoạn đứng riêng.
        let cost = pieces[i].chars().count() + 5;
        if !kept[i] && cost <= left {
            kept[i] = true;
            left -= cost;
        }
        kept[i]
    };
    for &hit in &hits {
        if keep(hit) && let Some(title) = (0..hit).rev().find(|&i| pieces[i].starts_with('#')) {
            keep(title);
        }
    }
    // Mở rộng đều quanh từng đoạn đến khi gặp chỗ không còn vừa.
    let mut edges: Vec<(usize, isize)> = hits.iter().flat_map(|&h| [(h, 1), (h, -1)]).collect();
    while !edges.is_empty() {
        edges.retain_mut(|(at, step)| match at.checked_add_signed(*step).filter(|&i| i < pieces.len()) {
            Some(next) if keep(next) => { *at = next; true }
            _ => false,
        });
    }

    let mut out = String::new();
    let mut last = None;
    for i in (0..pieces.len()).filter(|&i| kept[i]) {
        if last.map_or(i > 0, |l| l + 1 != i) {
            out.push_str("[…]\n");
        }
        out.push_str(&pieces[i]);
        out.push('\n');
        last = Some(i);
    }
    Some(out.trim_end().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_an_english_description() {
        let mut s = State::default();
        s.settings.knowledge_dir = "x".into();
        s.settings.language = Language::En;
        assert!(definitions(&s).iter().all(|t| !t.1.is_empty()));
    }

    #[test]
    fn phone_tools_match_their_names() {
        assert!(phone::NAMES.iter().all(|n| phone::ALL.contains(n)));
        assert!(device_definitions().iter().map(|t| t.0).eq(phone::ALL));
    }

    #[test]
    fn task_flow_through_tools() {
        let mut s = State::default();
        let out = run(&mut s, "add_task", &json!({"title": "Kiểm tra lehr", "due": "2026-12-25T08:00"})).unwrap();
        assert_eq!(out.effect, Some(Effect::StateChanged));
        assert!(run(&mut s, "list_tasks", &json!({})).unwrap().text.contains("Kiểm tra lehr"));
        assert!(run(&mut s, "complete_task", &json!({"id": 1})).is_ok());
        assert!(run(&mut s, "add_task", &json!({})).is_err());
        assert!(run(&mut s, "không có", &json!({})).is_err());
    }

    #[test]
    fn knowledge_stays_inside_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("kho");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("ream.md"), "# Ream\nNguyên nhân ream do khuấy.").unwrap();
        std::fs::write(dir.path().join("secret.md"), "bí mật").unwrap();
        let mut s = State::default();
        assert!(run(&mut s, "search_knowledge", &json!({"query": "ream"})).is_err(), "tắt mặc định");
        s.settings.knowledge_dir = root.to_string_lossy().into();
        assert!(run(&mut s, "search_knowledge", &json!({"query": "ream"})).unwrap().text.starts_with("ream.md"));
        assert!(run(&mut s, "read_knowledge", &json!({"path": "ream.md"})).unwrap().text.contains("khuấy"));
        assert!(run(&mut s, "read_knowledge", &json!({"path": "../secret.md"})).is_err());
    }

    #[test]
    fn long_files_are_read_around_the_keywords() {
        let filler = "Dòng này là phần chung của tài liệu.\n".repeat(400);
        let body = format!("# Sổ tay\n{filler}## Khử bọt\nNguyên nhân là seed còn sót.\nTăng nhiệt fining.\n{filler}");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), &body).unwrap();
        let root = dir.path().canonicalize().unwrap();
        let read = |query: &str| read_knowledge(&root, "a.md", query, 1_000).unwrap();

        let out = read("nguyên nhân là SEED?");
        assert!(out.contains("## Khử bọt") && out.contains("seed còn sót") && out.contains("Tăng nhiệt fining"), "{out}");
        assert!(out.chars().count() < 1_100 && out.contains("quanh từ khóa"));
        for query in ["", "không-có-từ-này-xyz", "?!"] {
            assert!(read(query).starts_with("# Sổ tay"), "không khớp thì đọc từ đầu");
        }
        std::fs::write(dir.path().join("a.md"), format!("---\ntitle: seed\n---\n{body}")).unwrap();
        assert!(!read("seed").contains("title:"), "bỏ khối YAML");
        // Một dòng dài hơn cả giới hạn, từ khóa nằm giữa.
        std::fs::write(dir.path().join("a.md"), format!("{}đốm đen{}", "ậ ".repeat(5_000), " ậ".repeat(5_000))).unwrap();
        let out = read("đốm đen");
        assert!(out.contains("đốm đen") && out.chars().count() < 1_100);
    }

    /// Cần NAVI_KHO là thư mục Markdown thật; in ra để đọc bằng mắt.
    #[test]
    #[ignore]
    fn live_reads_a_real_vault() {
        let root = PathBuf::from(std::env::var("NAVI_KHO").unwrap()).canonicalize().unwrap();
        for (path, query) in [("coating/ch20-black-void-mechanism-analysis.md", "salt crystal cause"), ("coating/ch23-bath-chemistry-tin-drip.md", "tin drip prevention")] {
            let out = read_knowledge(&root, path, query, MAX_READ_LOCAL).unwrap();
            println!("=== {query}: {} ký tự\n{out}\n", out.chars().count());
        }
    }
}
