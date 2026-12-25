//! Kết nối kiểu Chat Completions: OpenRouter, hoặc máy chủ chạy ngay trên máy (LM Studio, Ollama).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, json};

use crate::{store::{Provider, State}, tools};

pub const OPENROUTER: &str = "https://openrouter.ai/api/v1";
/// Đủ cho tính cách, công cụ và vài lượt, mà model 8B vẫn nằm gọn trong 8 GB VRAM.
const LOCAL_CONTEXT: u32 = 8192;

#[derive(Debug, PartialEq, Serialize)]
pub struct Model {
    id: String,
    name: String,
    /// USD cho 1 triệu token; `None` nếu giá thay đổi theo model được chọn hộ.
    input: Option<f64>,
    output: Option<f64>,
    free: bool,
}

/// Các model trả lời bằng chữ và gọi được công cụ, xếp theo tên.
pub async fn models(http: &reqwest::Client) -> Result<Vec<Model>, String> {
    let fail = |e: reqwest::Error| format!("Không tải được danh sách model: {e}");
    let body: Value = http.get(format!("{OPENROUTER}/models")).send().await.and_then(|r| r.error_for_status()).map_err(fail)?.json().await.map_err(fail)?;
    Ok(parse_models(&body))
}

/// Chỉ nhận địa chỉ của chính máy này, để đúng lời hứa dữ liệu không rời máy.
pub fn check_local_url(url: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(url).map_err(|_| "Địa chỉ máy chủ local không hợp lệ")?;
    if url.scheme() == "http" && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) {
        Ok(())
    } else {
        Err("Máy chủ local phải có dạng http://localhost:cổng/v1".into())
    }
}

pub const OFFLINE: &str = "Chưa thấy máy chủ AI trên máy này. Bật llama-server, LM Studio hoặc Ollama rồi thử lại nhé.";

fn offline(_: reqwest::Error) -> String {
    OFFLINE.into()
}

pub async fn local_models(http: &reqwest::Client, base: &str) -> Result<Vec<Model>, String> {
    check_local_url(base)?;
    let body: Value = http.get(format!("{}/models", base.trim_end_matches('/'))).send().await.and_then(|r| r.error_for_status()).map_err(offline)?
        .json().await.map_err(offline)?;
    Ok(body["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str())
        .filter(|id| !id.contains("embed"))
        .map(|id| Model { id: id.into(), name: id.into(), input: Some(0.0), output: Some(0.0), free: true }).collect())
}

/// LM Studio mặc định nạp model với ngữ cảnh ngắn, nên nạp sẵn với `LOCAL_CONTEXT`.
/// Máy chủ khác không có API này: bỏ qua và để nó tự nạp.
pub async fn wake_local(http: &reqwest::Client, base: &str, model: &str, on_load: impl Fn()) -> Result<(), String> {
    let root = base.trim_end_matches('/').trim_end_matches("/v1");
    let response = http.get(format!("{root}/api/v1/models")).send().await.map_err(offline)?;
    let list: Value = response.json().await.unwrap_or_default();
    let Some(found) = list["models"].as_array().and_then(|l| l.iter().find(|m| m["key"] == model)) else {
        return Ok(());
    };
    if found["loaded_instances"].as_array().is_some_and(|l| !l.is_empty()) {
        return Ok(());
    }
    on_load();
    let context = found["max_context_length"].as_u64().unwrap_or(LOCAL_CONTEXT.into()).min(LOCAL_CONTEXT.into());
    let response = http.post(format!("{root}/api/v1/models/load")).json(&json!({"model": model, "context_length": context})).send().await.map_err(offline)?;
    if response.status().is_success() { Ok(()) } else { Err("LM Studio không nạp được model này, có thể do thiếu VRAM hoặc RAM.".into()) }
}

fn parse_models(body: &Value) -> Vec<Model> {
    let has = |list: &Value, item: &str| list.as_array().is_some_and(|l| l.iter().any(|v| v == item));
    let price = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).filter(|p| *p >= 0.0).map(|p| p * 1e6);
    let mut found: Vec<Model> = body["data"].as_array().into_iter().flatten()
        .filter(|m| has(&m["supported_parameters"], "tools") && has(&m["architecture"]["output_modalities"], "text"))
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            let (input, output) = (price(&m["pricing"]["prompt"]), price(&m["pricing"]["completion"]));
            // Biến thể :batch trả kết quả trễ, không hợp để trò chuyện.
            (!id.ends_with(":batch")).then(|| Model {
                id: id.into(), name: m["name"].as_str().unwrap_or(id).into(), input, output, free: input == Some(0.0) && output == Some(0.0),
            })
        })
        .collect();
    found.sort_by_key(|m| m.name.to_lowercase());
    found
}

#[derive(Clone)]
pub struct Talk {
    local: bool,
    /// Trong lượt hiện tại đã gọi công cụ, hoặc đã bị nhắc làm lại.
    checked: bool,
    model: String,
    tools: Vec<Value>,
    messages: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

pub struct Reply {
    pub text: String,
    pub calls: Vec<Call>,
    /// Câu trả lời bị bỏ vì hứa suông; gọi `step` lần nữa.
    pub again: bool,
}

impl Talk {
    pub fn new(state: &State, mut system: String) -> Self {
        let local = state.settings.provider == Provider::Local;
        let mut tools: Vec<Value> = tools::definitions(state).into_iter()
            .map(|(name, description, parameters)| json!({"type": "function", "function": {"name": name, "description": description, "parameters": parameters}}))
            .collect();
        let model = if local { &state.settings.local_model } else { &state.settings.openrouter_model }.clone();
        // Qwen3 mặc định suy luận rất dài; tắt đi để trả lời nhanh trên máy cá nhân.
        if local && model.to_lowercase().contains("qwen3") {
            system.push_str("\n\n/no_think");
        }
        // Tra web tính phí riêng theo lượt, nên không bật cho model miễn phí.
        if !local && !model.ends_with(":free") {
            tools.push(json!({"type": "openrouter:web_search", "parameters": {"max_results": 5, "max_uses": 3}}));
        }
        Self { local, checked: false, model, tools, messages: vec![json!({"role": "system", "content": system})] }
    }

    pub fn push_user(&mut self, text: String) {
        self.checked = false;
        self.messages.push(json!({"role": "user", "content": text}));
    }

    pub fn push_result(&mut self, id: &str, result: Result<String, String>) {
        let content = result.unwrap_or_else(|e| format!("LỖI: {e}"));
        self.messages.push(json!({"role": "tool", "tool_call_id": id, "content": content}));
    }

    /// Một lượt gọi model. Câu trả lời được nối vào hội thoại nguyên vẹn, gồm cả phần suy luận.
    pub async fn step(&mut self, http: &reqwest::Client, base: &str, key: &str, on_text: impl Fn(&str)) -> Result<Reply, String> {
        let mut body = json!({
            "model": self.model, "messages": self.messages, "tools": self.tools,
            "stream": true, "max_tokens": if self.local { 2000 } else { 8000 },
        });
        if !self.local {
            body["reasoning"] = json!({"effort": "low"});
        } else {
            body["temperature"] = json!(0.3);
        }
        if self.model.starts_with("anthropic/") {
            body["cache_control"] = json!({"type": "ephemeral"});
        }
        let mut response = http.post(format!("{base}/chat/completions")).bearer_auth(key).json(&body).send().await
            .map_err(|e| if self.local { offline(e) } else { format!("Không kết nối được với OpenRouter: {e}") })?;
        let status = response.status().as_u16();
        if status != 200 {
            let error: Value = response.json().await.unwrap_or_default();
            return Err(self.explain(status, &error["error"]));
        }

        let mut parts = Parts::default();
        let mut pending = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| format!("Mất kết nối giữa chừng: {e}"))? {
            pending.extend_from_slice(&chunk);
            // Cắt theo dòng trên byte, vì một ký tự tiếng Việt có thể nằm ở hai gói.
            while let Some(end) = pending.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = pending.drain(..=end).collect();
                parts.line(&String::from_utf8_lossy(&line), &on_text).map_err(|(s, e)| self.explain(s, &e))?;
            }
        }
        parts.line(&String::from_utf8_lossy(&pending), &on_text).map_err(|(s, e)| self.explain(s, &e))?;
        let (message, reply) = rescue(parts.finish()?);
        if self.local && !self.checked && reply.calls.is_empty() && claims_action(&reply.text) {
            self.checked = true;
            self.messages.push(json!({"role": "user", "content": "[App check] Your draft reply claimed something was saved, scheduled or finished, but no tool was called, so nothing happened. If the user's last message needs an action, call the right tool now. Otherwise just answer it. Do not mention this check."}));
            return Ok(Reply { again: true, ..reply });
        }
        self.checked |= !reply.calls.is_empty();
        self.messages.push(message);
        Ok(reply)
    }

    fn explain(&self, status: u16, error: &Value) -> String {
        let detail = error["message"].as_str().or(error.as_str()).unwrap_or("không rõ lý do");
        if self.local {
            return if detail.contains("context") {
                "Cuộc trò chuyện dài hơn sức nhớ của model local. Lưu lại Cài đặt để bắt đầu mới, hoặc nạp model với context lớn hơn.".into()
            } else {
                format!("Model local báo lỗi: {detail}")
            };
        }
        explain(status, detail)
    }
}

/// Câu trả lời có vẻ nói rằng một việc đã được làm. Bắt nhầm chỉ tốn thêm một lượt gọi model local.
fn claims_action(text: &str) -> bool {
    let text = text.to_lowercase();
    ["remember", "remind", "noted", "saved", "marked", "added", "scheduled", "ghi nhớ", "sẽ nhớ", "đã nhớ", "nhắc", "đã ghi", "đã lưu", "đánh dấu", "đã thêm"]
        .iter().any(|w| text.contains(w))
}

/// Model nhỏ đôi khi viết `[start_battle]` thành chữ thay vì gọi công cụ.
/// Chỉ cứu các công cụ không cần tham số, vì không phải đoán gì thêm.
fn rescue((message, reply): (Value, Reply)) -> (Value, Reply) {
    let written = reply.text.trim_start().strip_prefix('[').and_then(|t| t.split_once(']')).map(|(name, _)| name);
    let Some(name) = written.filter(|n| reply.calls.is_empty() && ["start_battle", "list_tasks"].contains(n)) else {
        return (message, reply);
    };
    let call = Call { id: format!("call_{name}"), name: name.into(), arguments: "{}".into() };
    let message = json!({"role": "assistant", "content": "", "tool_calls": [{"id": call.id, "type": "function", "function": {"name": name, "arguments": "{}"}}]});
    (message, Reply { text: String::new(), calls: vec![call], again: false })
}

/// Bỏ đoạn `<think>…</think>` mà một số model local viết lẫn vào câu trả lời.
fn visible(raw: &str) -> &str {
    let text = raw.trim_start();
    match text.strip_prefix("<think>") {
        Some(rest) => rest.split_once("</think>").map_or("", |(_, answer)| answer.trim_start()),
        None if "<think>".starts_with(text) => "",
        None => text,
    }
}

/// Gom các mảnh của một câu trả lời đang truyền.
#[derive(Default)]
struct Parts {
    raw: String,
    shown: usize,
    calls: BTreeMap<u64, Call>,
    reasoning: Vec<Value>,
    finish: Option<String>,
}

impl Parts {
    fn line(&mut self, line: &str, on_text: &impl Fn(&str)) -> Result<(), (u16, Value)> {
        let Some(data) = line.trim().strip_prefix("data:").map(str::trim).filter(|d| *d != "[DONE]") else {
            return Ok(());
        };
        let chunk: Value = serde_json::from_str(data).map_err(|_| (0, json!({"message": "dữ liệu trả về không đọc được"})))?;
        if chunk["error"].is_object() {
            return Err((chunk["error"]["code"].as_u64().unwrap_or(0) as u16, chunk["error"].clone()));
        }
        let choice = &chunk["choices"][0];
        let delta = &choice["delta"];
        if let Some(text) = delta["content"].as_str().filter(|t| !t.is_empty()) {
            self.raw.push_str(text);
            let answer = visible(&self.raw);
            if answer.len() > self.shown {
                on_text(&answer[self.shown..]);
                self.shown = answer.len();
            }
        }
        for (position, piece) in delta["tool_calls"].as_array().into_iter().flatten().enumerate() {
            let call = self.calls.entry(piece["index"].as_u64().unwrap_or(position as u64)).or_default();
            if let Some(id) = piece["id"].as_str().filter(|s| !s.is_empty()) {
                call.id = id.into();
            }
            if let Some(name) = piece["function"]["name"].as_str().filter(|s| !s.is_empty()) {
                call.name = name.into();
            }
            call.arguments.push_str(piece["function"]["arguments"].as_str().unwrap_or(""));
        }
        self.reasoning.extend(delta["reasoning_details"].as_array().into_iter().flatten().cloned());
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.finish = Some(reason.into());
        }
        Ok(())
    }

    fn finish(self) -> Result<(Value, Reply), String> {
        match self.finish.as_deref() {
            Some("length") => return Err("Câu trả lời quá dài nên bị cắt. Thử hỏi hẹp hơn.".into()),
            Some("content_filter") => return Err("Model từ chối trả lời yêu cầu này.".into()),
            Some("error") | None => return Err("Model dừng giữa chừng. Thử lại hoặc đổi model nhé.".into()),
            _ => {}
        }
        let text = visible(&self.raw).to_string();
        // Một số model không gửi mã cho lời gọi công cụ.
        let calls: Vec<Call> = self.calls.into_iter()
            .map(|(i, c)| Call { id: if c.id.is_empty() { format!("call_{i}") } else { c.id }, ..c }).collect();
        if text.trim().is_empty() && calls.is_empty() {
            return Err("Model không trả lời gì. Thử lại hoặc đổi model nhé.".into());
        }
        let mut message = json!({"role": "assistant", "content": text});
        if !calls.is_empty() {
            message["tool_calls"] = calls.iter()
                .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": if c.arguments.trim().is_empty() { "{}" } else { &c.arguments }}})).collect();
        }
        if !self.reasoning.is_empty() {
            message["reasoning_details"] = self.reasoning.into();
        }
        Ok((message, Reply { text, calls, again: false }))
    }
}

fn explain(status: u16, detail: &str) -> String {
    match status {
        401 => "Key OpenRouter không hợp lệ. Kiểm tra lại trong Cài đặt.".into(),
        402 => "Tài khoản OpenRouter không đủ số dư cho model này. Nạp thêm hoặc chọn model miễn phí.".into(),
        404 => format!("Model này hiện không dùng được, hãy chọn model khác ({detail})."),
        429 => "Model này đang hết lượt. Đợi một lát hoặc đổi model khác nhé.".into(),
        _ => format!("OpenRouter báo lỗi {status}: {detail}"),
    }
}

#[cfg(test)]
mod tests {
    use std::{io::{Read, Write}, net::TcpListener, sync::Mutex};

    use super::*;

    /// Máy chủ giả: trả về `body`, cắt thành gói 7 byte để thử ký tự bị chia đôi.
    fn serve(status: &'static str, body: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let (mut seen, mut buffer) = (Vec::new(), [0; 65536]);
            loop {
                let n = socket.read(&mut buffer).unwrap();
                seen.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&seen).to_lowercase();
                if let Some((head, _)) = text.split_once("\r\n\r\n") {
                    let need: usize = head.split("content-length: ").nth(1).unwrap().lines().next().unwrap().parse().unwrap();
                    if seen.len() >= head.len() + 4 + need { break; }
                }
            }
            write!(socket, "HTTP/1.1 {status}\r\ncontent-length: {}\r\n\r\n", body.len()).unwrap();
            for piece in body.as_bytes().chunks(7) {
                socket.write_all(piece).unwrap();
                socket.flush().unwrap();
            }
        });
        base
    }

    fn talk() -> Talk {
        let mut state = State::default();
        state.settings.provider = Provider::OpenRouter;
        state.settings.openrouter_model = "test/model:free".into();
        let mut talk = Talk::new(&state, "hệ thống".into());
        talk.push_user("chào".into());
        talk
    }

    fn step(talk: &mut Talk, base: &str) -> (Result<Reply, String>, String) {
        let heard = Mutex::new(String::new());
        let reply = tauri::async_runtime::block_on(talk.step(&reqwest::Client::new(), base, "k", |t| heard.lock().unwrap().push_str(t)));
        (reply, heard.into_inner().unwrap())
    }

    #[test]
    fn streams_text_then_tool_call() {
        let body = [
            ": OPENROUTER PROCESSING\n\n",
            "data: {\"choices\":[{\"delta\":{\"reasoning_details\":[{\"type\":\"reasoning.text\",\"text\":\"a\",\"index\":0}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Để tôi \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"nhận việc\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"add_task\",\"arguments\":\"{\\\"tit\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"le\\\":\\\"Họp\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n",
        ].concat();
        let mut talk = talk();
        let (reply, heard) = step(&mut talk, &serve("200 OK", body));
        let reply = reply.unwrap();
        assert_eq!(heard, "Để tôi nhận việc");
        assert_eq!(reply.calls, [Call { id: "c1".into(), name: "add_task".into(), arguments: "{\"title\":\"Họp\"}".into() }]);
        let sent = talk.messages.last().unwrap();
        assert_eq!(sent["tool_calls"][0]["function"]["name"], "add_task");
        assert_eq!(sent["reasoning_details"][0]["text"], "a");
    }

    #[test]
    fn errors_are_clear_and_leave_no_message() {
        for (status, body, expect) in [
            ("402 Payment Required", "{\"error\":{\"code\":402,\"message\":\"x\"}}", "số dư"),
            ("200 OK", "data: {\"error\":{\"code\":429,\"message\":\"x\"},\"choices\":[{\"delta\":{},\"finish_reason\":\"error\"}]}\n\n", "hết lượt"),
            ("200 OK", "data: {\"choices\":[{\"delta\":{\"content\":\"dở\"}}]}\n\n", "giữa chừng"),
        ] {
            let mut talk = talk();
            let (reply, _) = step(&mut talk, &serve(status, body.into()));
            assert!(reply.err().unwrap().contains(expect));
            assert_eq!(talk.messages.len(), 2);
        }
    }

    #[test]
    fn hides_thinking_and_guards_local_address() {
        for (raw, shown) in [("<think>\nab", ""), ("<thi", ""), ("<think>a</think>\n\n[happy] Hi", "[happy] Hi"), (" Hi", "Hi"), ("<b>", "<b>")] {
            assert_eq!(visible(raw), shown);
        }
        assert!(check_local_url("http://localhost:1234/v1").is_ok());
        for bad in ["http://example.com/v1", "https://localhost.evil.com/v1", "http://localhost@evil.com/v1", "abc"] {
            assert!(check_local_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rescues_tool_written_as_text() {
        let reply = |t: &str| rescue((json!({}), Reply { text: t.into(), calls: vec![], again: false })).1;
        assert_eq!(reply("[start_battle] Let's go!").calls[0].name, "start_battle");
        assert!(reply("[happy] Let's go!").calls.is_empty());
        assert!(reply("[complete_task] ok").calls.is_empty());
    }

    /// Đo tỉ lệ gọi đúng công cụ trên hội thoại thật với LM Studio.
    #[test]
    #[ignore = "cần LM Studio và Qwen3 8B"]
    fn live_local_qwen() {
        const RUNS: usize = 3;
        const SCRIPT: [(&str, &str); 8] = [
            ("Hey, who are you?", ""),
            ("Remind me to check the lehr temperature tomorrow at 8am", "add_task"),
            ("By the way I drink black coffee, no sugar.", "remember"),
            ("My daughter Linh turns six in March, I am so proud of her!", "remember"),
            ("What's on my task list?", "list_tasks"),
            ("I finished the lehr check already, mark it done", "complete_task"),
            ("Let's fight a virus!", "start_battle"),
            ("What is 17 times 23?", ""),
        ];
        let http = reqwest::Client::new();
        let (mut good, mut again, mut slowest) = ([0; SCRIPT.len()], 0, 0f32);
        let start = std::time::Instant::now();
        tauri::async_runtime::block_on(async {
            for _ in 0..RUNS {
                let mut state = State::default();
                state.settings.provider = Provider::Local;
                state.settings.local_model = "qwen/qwen3-8b".into();
                state.settings.language = crate::store::Language::En;
                let base = state.settings.local_url.clone();
                wake_local(&http, &base, "qwen/qwen3-8b", || ()).await.unwrap();
                let mut talk = Talk::new(&state, crate::agent::system_prompt(&state));
                for (i, (line, expect)) in SCRIPT.iter().enumerate() {
                    let turn = std::time::Instant::now();
                    let mut used = Vec::new();
                    talk.push_user(format!("[Thursday, 2026-12-24 10:30] {line}"));
                    let text = loop {
                        let reply = talk.step(&http, &base, "", |_| {}).await.unwrap();
                        if reply.again { again += 1; continue; }
                        if reply.calls.is_empty() { break reply.text; }
                        for call in reply.calls {
                            let result = tools::run(&mut state, &call.name, &serde_json::from_str(&call.arguments).unwrap()).map(|o| o.text);
                            if result.is_ok() { used.push(call.name.clone()); }
                            talk.push_result(&call.id, result);
                        }
                        assert!(used.len() < 8, "lặp công cụ: {used:?}");
                    };
                    slowest = slowest.max(turn.elapsed().as_secs_f32());
                    let ok = if expect.is_empty() { used.is_empty() } else { used == [*expect] };
                    if ok { good[i] += 1 } else { println!("SAI: {line} | {used:?} | {text}"); }
                }
            }
        });
        for (count, (line, expect)) in good.iter().zip(SCRIPT) { println!("{count}/{RUNS} {expect:14} {line}"); }
        println!("bị bắt làm lại {again} lần, câu chậm nhất {slowest:.1}s, trung bình {:.1}s", start.elapsed().as_secs_f32() / (RUNS * SCRIPT.len()) as f32);
    }

    /// Cần NAVI_KHO là thư mục Markdown thật có chương coating; in ra để đọc bằng mắt.
    #[test]
    #[ignore = "cần máy chủ local và Qwen3 8B"]
    fn live_local_uses_the_vault() {
        let mut state = State::default();
        state.settings.provider = Provider::Local;
        state.settings.local_model = "unsloth/qwen3-8b".into();
        state.settings.knowledge_dir = std::env::var("NAVI_KHO").unwrap();
        let base = state.settings.local_url.clone();
        let http = reqwest::Client::new();
        for line in ["Tra kho kiến thức: nguyên nhân gây salt crystal void ở run 1501 là gì?", "Tra kho kiến thức: tin drip trên kính coating do đâu mà có?"] {
            let mut talk = Talk::new(&state, crate::agent::system_prompt(&state));
            talk.push_user(format!("[Thứ Sáu, 2026-12-25 10:30] {line}"));
            let start = std::time::Instant::now();
            let mut steps = 0;
            tauri::async_runtime::block_on(async {
                loop {
                    steps += 1;
                    assert!(steps < 8, "lặp công cụ");
                    let reply = talk.step(&http, &base, "", |_| {}).await.unwrap();
                    if reply.again { continue; }
                    if reply.calls.is_empty() { println!("=> {} ({:.0}s)\n", reply.text, start.elapsed().as_secs_f32()); break; }
                    for call in reply.calls {
                        println!("{} {}", call.name, call.arguments);
                        talk.push_result(&call.id, tools::run(&mut state, &call.name, &serde_json::from_str(&call.arguments).unwrap()).map(|o| o.text));
                    }
                }
            });
        }
    }

    #[test]
    fn web_search_only_for_paid_models() {
        let mut state = State::default();
        let has_web = |s: &State| Talk::new(s, String::new()).tools.iter().any(|t| t["type"] == "openrouter:web_search");
        state.settings.openrouter_model = "a/b:free".into();
        assert!(!has_web(&state));
        state.settings.openrouter_model = "a/b".into();
        assert!(has_web(&state));
    }

    #[test]
    #[ignore = "gọi mạng thật"]
    fn live_model_list_and_bad_key() {
        let http = reqwest::Client::new();
        let list = tauri::async_runtime::block_on(models(&http)).unwrap();
        println!("{} model, {} miễn phí", list.len(), list.iter().filter(|m| m.free).count());
        assert!(list.iter().any(|m| m.free) && list.iter().any(|m| m.id == "anthropic/claude-opus-5.6"));
        let error = step(&mut talk(), OPENROUTER).0.err().unwrap();
        assert!(error.contains("không hợp lệ"), "{error}");
    }
}
