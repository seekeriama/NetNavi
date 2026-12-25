//! Lệnh thường ngày làm ngay trên thiết bị, không cần AI hay mạng.
//!
//! Chỉ nhận khi hiểu trọn cả câu. Câu lạ, thiếu thông tin hoặc mơ hồ trả về `None` để AI xử lý.

use serde_json::{Value, json};

use crate::{phone, store::Language};

const VOLUME_STEP: i64 = 20;

#[derive(Debug, PartialEq)]
pub enum Command {
    Flashlight(bool),
    Volume(i64),
    VolumeBy(i64),
    Unmute,
    Media(&'static str),
    Timer(u64),
    Alarm(u32, u32),
    OpenApp(String),
    Battery,
}

/// Chữ thường, bỏ dấu câu, bỏ lời gọi tên và từ lịch sự ở hai đầu.
pub fn words(text: &str, navi: &str) -> Vec<String> {
    let clean: String = text.to_lowercase().replace("a.m", "am").replace("p.m", "pm").replace("what's", "what is").replace('%', " percent ")
        .chars().map(|c| if c.is_alphanumeric() || c == ':' { c } else { ' ' }).collect();
    let mut words: Vec<String> = clean.split_whitespace().map(Into::into).collect();
    let navi = navi.to_lowercase();
    let before = ["hey", "ok", "okay", "hi", "please", "can you", "could you", "would you", "navi", navi.as_str(), "hãy", "làm ơn", "cậu", "bạn", "giúp tôi", "giúp mình"];
    let after = ["please", "for me", "now", "right now", "navi", navi.as_str(), "đi", "nhé", "nha", "với", "giúp tôi", "giúp mình", "giùm tôi", "ngay"];
    loop {
        let size = words.len();
        for phrase in before {
            let n = phrase.split_whitespace().count();
            if n > 0 && words.len() > n && words[..n].join(" ") == phrase {
                words.drain(..n);
            }
        }
        for phrase in after {
            let n = phrase.split_whitespace().count();
            if n > 0 && words.len() > n && words[words.len() - n..].join(" ") == phrase {
                words.truncate(words.len() - n);
            }
        }
        if words.len() == size {
            return words;
        }
    }
}

pub fn parse(text: &str, navi: &str) -> Option<Command> {
    // Có dấu chấm giữa chữ là địa chỉ web, không phải tên ứng dụng.
    let web = text.trim().trim_end_matches(['.', '!', '?']).split_whitespace()
        .any(|w| w.contains("://") || (w.contains('.') && !w.to_lowercase().trim_end_matches('.').ends_with(".m")));
    if web {
        return None;
    }
    let words = words(text, navi);
    let line = words.join(" ");
    fixed(&line).or_else(|| volume(&line)).or_else(|| timer(&line)).or_else(|| alarm(&line)).or_else(|| open(&line))
}

fn fixed(line: &str) -> Option<Command> {
    let bare = line.split(' ').filter(|w| !matches!(*w, "the" | "my")).collect::<Vec<_>>().join(" ").replace("flash light", "flashlight").replace("torch", "flashlight");
    Some(match bare.as_str() {
        "turn on flashlight" | "turn flashlight on" | "switch on flashlight" | "switch flashlight on" | "flashlight on" | "open flashlight" | "bật đèn pin" | "mở đèn pin" => Command::Flashlight(true),
        "turn off flashlight" | "turn flashlight off" | "switch off flashlight" | "switch flashlight off" | "flashlight off" | "close flashlight" | "tắt đèn pin" => Command::Flashlight(false),
        "pause" | "pause music" | "pause song" | "pause video" | "stop music" | "stop song" | "stop playing" | "stop playing music" | "turn off music" | "turn music off"
        | "tạm dừng" | "tạm dừng nhạc" | "dừng nhạc" | "tắt nhạc" | "ngừng nhạc" => Command::Media("pause"),
        "resume" | "resume music" | "resume song" | "resume playing" | "continue music" | "continue playing" | "play music" | "play some music"
        | "phát nhạc" | "mở nhạc" | "bật nhạc" | "phát tiếp" | "tiếp tục phát nhạc" => Command::Media("play"),
        "next" | "next song" | "next track" | "play next song" | "play next track" | "skip" | "skip song" | "skip this song" | "skip track"
        | "bài tiếp theo" | "bài kế tiếp" | "chuyển bài" | "qua bài khác" => Command::Media("next"),
        "previous song" | "previous track" | "play previous song" | "play previous track" | "last song" | "bài trước" | "quay lại bài trước" => Command::Media("previous"),
        "mute" | "mute music" | "mute volume" | "tắt tiếng" | "tắt âm thanh" => Command::Volume(0),
        "unmute" | "unmute volume" | "turn sound on" | "turn sound back on" | "bật tiếng" | "bật tiếng lên" | "mở tiếng" | "bật âm thanh" | "bật lại tiếng" => Command::Unmute,
        "max volume" | "maximum volume" | "full volume" | "turn volume to max" | "set volume to max" | "set volume to maximum" | "âm lượng tối đa" | "mở to hết cỡ" => Command::Volume(100),
        "volume up" | "turn up volume" | "turn volume up" | "turn it up" | "raise volume" | "increase volume" | "louder" | "turn up music" | "turn music up"
        | "tăng âm lượng" | "tăng âm lượng lên" | "to lên" | "mở to lên" => Command::VolumeBy(VOLUME_STEP),
        "volume down" | "turn down volume" | "turn volume down" | "turn it down" | "lower volume" | "decrease volume" | "reduce volume" | "quieter" | "turn down music" | "turn music down"
        | "giảm âm lượng" | "giảm âm lượng xuống" | "nhỏ lại" | "mở nhỏ lại" => Command::VolumeBy(-VOLUME_STEP),
        "battery" | "battery level" | "battery status" | "check battery" | "check battery level" | "what is battery level" | "what is battery" | "how much battery" | "how much battery left"
        | "how much battery is left" | "how much battery do i have" | "how much battery do i have left"
        | "pin còn bao nhiêu" | "còn bao nhiêu pin" | "pin bao nhiêu phần trăm" | "pin còn bao nhiêu phần trăm" | "mức pin" | "kiểm tra pin" | "xem pin" => Command::Battery,
        _ => return None,
    })
}

/// Bỏ phần mở đầu dài nhất khớp với câu.
fn after<'a>(line: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts.iter().filter_map(|s| line.strip_prefix(s)?.strip_prefix(' ').map(|rest| (s.len(), rest))).max_by_key(|(n, _)| *n).map(|(_, rest)| rest)
}

fn volume(line: &str) -> Option<Command> {
    let rest = after(line, &["volume", "volume to", "volume at", "set volume to", "set the volume to", "set volume at", "set the volume at", "turn volume to", "turn the volume to", "turn the volume up to",
        "turn the volume down to", "âm lượng", "đặt âm lượng", "chỉnh âm lượng", "để âm lượng", "đặt âm lượng ở mức", "chỉnh âm lượng xuống", "chỉnh âm lượng lên", "tăng âm lượng lên", "giảm âm lượng xuống"])?;
    let value = rest.strip_suffix(" percent").or_else(|| rest.strip_suffix(" phần trăm")).unwrap_or(rest);
    let percent = number(value)?;
    (percent <= 100).then_some(Command::Volume(percent as i64))
}

/// Số viết bằng chữ số, hoặc chữ tiếng Anh dưới một trăm. Bộ nhận giọng tiếng Việt vốn trả về chữ số.
pub fn number(text: &str) -> Option<u64> {
    const SMALL: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    if text.chars().all(|c| c.is_ascii_digit()) {
        return text.parse().ok();
    }
    let small = |w: &str| SMALL.iter().position(|s| *s == w).map(|n| n as u64);
    let tens = |w: &str| TENS.iter().position(|s| *s == w).map(|n| (n as u64 + 2) * 10);
    match text.split(' ').collect::<Vec<_>>()[..] {
        ["a" | "an"] => Some(1),
        ["one" | "a", "hundred"] => Some(100),
        [one] => small(one).or_else(|| tens(one)),
        [ten, one] => Some(tens(ten)? + small(one).filter(|n| (1..10).contains(n))?),
        _ => None,
    }
}

fn unit(word: &str) -> Option<u64> {
    match word {
        "second" | "seconds" | "sec" | "secs" | "giây" => Some(1),
        "minute" | "minutes" | "min" | "mins" | "phút" => Some(60),
        // "giờ" cũng có nghĩa là mấy giờ trong ngày, nên để AI hỏi lại.
        "hour" | "hours" | "tiếng" => Some(3600),
        _ => None,
    }
}

fn duration(text: &str) -> Option<u64> {
    if matches!(text, "half an hour" | "half hour" | "a half hour" | "nửa tiếng") {
        return Some(1800);
    }
    let (mut total, mut last, mut count) = (0, u64::MAX, Vec::new());
    for word in text.split(' ') {
        if let Some(size) = unit(word) {
            // Đơn vị phải nhỏ dần: 1 giờ 30 phút.
            if size >= last {
                return None;
            }
            total += number(&count.join(" "))?.checked_mul(size)?;
            last = size;
            count.clear();
        } else if word != "and" || !count.is_empty() || total == 0 {
            count.push(word);
        }
    }
    (count.is_empty() && (1..=86_400).contains(&total)).then_some(total)
}

fn timer(line: &str) -> Option<Command> {
    let starts = ["set a timer for", "set timer for", "set the timer for", "set a timer to", "start a timer for", "start timer for", "timer for", "timer", "set timer", "countdown", "count down", "countdown for",
        "hẹn giờ", "đặt hẹn giờ", "đặt giờ đếm ngược", "đếm ngược", "hẹn giờ đếm ngược"];
    if let Some(seconds) = after(line, &starts).and_then(duration) {
        return Some(Command::Timer(seconds));
    }
    let middle = after(line, &["set", "start", "set a", "set an", "start a", "start an"])?.strip_suffix(" timer")?;
    duration(middle).map(Command::Timer)
}

fn alarm(line: &str) -> Option<Command> {
    let rest = after(line, &["set an alarm for", "set alarm for", "set the alarm for", "set my alarm for", "set an alarm at", "set alarm at", "alarm for", "alarm at", "wake me up at", "wake me at",
        "đặt báo thức", "đặt báo thức lúc", "báo thức", "báo thức lúc", "đánh thức tôi lúc", "gọi tôi dậy lúc"])?;
    let (hour, minute) = clock(rest)?;
    Some(Command::Alarm(hour, minute))
}

/// Giờ trong ngày. Không rõ sáng hay chiều thì trả về `None`.
fn clock(text: &str) -> Option<(u32, u32)> {
    let mut parts: Vec<&str> = text.split(' ').collect();
    let mut tail = parts.last()?.to_string();
    // "7am" viết liền
    for half in ["am", "pm"] {
        if let Some(digits) = tail.strip_suffix(half).filter(|d| !d.is_empty()).map(str::to_string) {
            parts.pop();
            tail = half.into();
            return time(&parts.into_iter().chain([digits.as_str()]).collect::<Vec<_>>().join(" "), Some(&tail));
        }
    }
    if matches!(tail.as_str(), "am" | "pm" | "sáng" | "trưa" | "chiều" | "tối") {
        parts.pop();
        return time(&parts.join(" "), Some(&tail));
    }
    time(text, None)
}

fn time(text: &str, half: Option<&str>) -> Option<(u32, u32)> {
    let (hour, minute) = if let Some((h, m)) = text.split_once(':') {
        if m.len() != 2 {
            return None;
        }
        (number(h)?, number(m)?)
    } else if let Some((h, m)) = text.split_once(" giờ").or_else(|| text.split_once('h')).filter(|(h, _)| h.chars().all(|c| c.is_ascii_digit())) {
        let m = m.trim().trim_end_matches("phút").trim();
        (number(h)?, match m { "" => 0, "rưỡi" => 30, m => number(m)? })
    } else if let Some(n) = number(text) {
        (n, 0)
    } else {
        // "seven thirty"
        let (h, m) = text.split_once(' ')?;
        (number(h)?, number(m).filter(|m| *m >= 10)?)
    };
    let hour = match (half, hour) {
        (Some("am"), 12) => 0,
        (Some("am" | "sáng"), 1..=11) => hour,
        (Some("pm"), 12) => 12,
        (Some("pm"), 1..=11) => hour + 12,
        (Some("trưa"), 11 | 12) => hour,
        (Some("trưa"), 1) => 13,
        (Some("chiều"), 1..=6) => hour + 12,
        (Some("tối"), 6..=11) => hour + 12,
        (_, 13..=23) => hour,
        (None, 0) => 0,
        _ => return None,
    };
    (minute < 60).then_some((hour as u32, minute as u32))
}

fn open(line: &str) -> Option<Command> {
    let rest = after(line, &["open", "open the", "open my", "open up", "launch", "launch the", "mở", "mở ứng dụng", "mở app", "mở phần mềm", "khởi động"])?;
    let name = rest.strip_suffix(" app").or_else(|| rest.strip_suffix(" application")).or_else(|| rest.strip_suffix(" lên")).unwrap_or(rest);
    let list: Vec<&str> = name.split(' ').collect();
    // Những từ cho thấy người dùng muốn nhiều hơn là mở một ứng dụng.
    const MORE: [&str; 42] = ["and", "then", "or", "in", "on", "with", "for", "to", "of", "about", "a", "an", "it", "this", "that", "some", "website", "site", "page", "web", "link", "video", "channel", "song", "playlist", "battle",
        "và", "rồi", "hoặc", "trong", "trên", "để", "cho", "trang", "kênh", "bài", "nhạc", "phim", "trận", "cái", "này", "đó"];
    let simple = list.len() <= 3 && !name.contains(':') && !list.iter().any(|w| MORE.contains(w));
    simple.then(|| Command::OpenApp(name.into()))
}

impl Command {
    /// Lệnh do AI trên máy chọn, để dùng chung câu báo kết quả.
    pub fn from_call(name: &str, input: &Value) -> Option<Self> {
        Some(match name {
            "flashlight" => Self::Flashlight(input["on"].as_bool()?),
            "set_volume" => Self::Volume(input["percent"].as_i64()?),
            "media" => Self::Media(["play", "pause", "next", "previous"].into_iter().find(|a| input["action"] == *a)?),
            "set_timer" => Self::Timer(input["seconds"].as_u64()?),
            "set_alarm" => {
                let (hour, minute) = input["time"].as_str()?.split_once(':')?;
                Self::Alarm(hour.parse().ok()?, minute.parse().ok()?)
            }
            "open_app" => Self::OpenApp(input["name"].as_str()?.into()),
            _ => return None,
        })
    }

    fn call(&self) -> (&'static str, Value) {
        match self {
            Self::Flashlight(on) => ("flashlight", json!({"on": on})),
            Self::Volume(percent) => ("set_volume", json!({"percent": percent})),
            // Android không nhận mục này nên câu đó vẫn chuyển cho AI.
            Self::Unmute => ("set_volume", json!({"unmute": true})),
            Self::VolumeBy(_) | Self::Battery => ("phone_status", json!({})),
            Self::Media(action) => ("media", json!({"action": action})),
            Self::Timer(seconds) => ("set_timer", json!({"seconds": seconds})),
            Self::Alarm(hour, minute) => ("set_alarm", json!({"time": format!("{hour:02}:{minute:02}")})),
            Self::OpenApp(name) => ("open_app", json!({"name": name})),
        }
    }

    pub fn skill(&self) -> &'static str {
        self.call().0
    }

    /// Làm lệnh rồi trả về câu nói của navi. `Err` nghĩa là chưa làm được, nên chuyển cho AI.
    pub async fn run(&self, language: Language) -> Result<String, String> {
        let (name, input) = self.call();
        let mut done = phone::run(name, &input).await?;
        if let Self::VolumeBy(step) = self {
            let now = *percents(&done).last().ok_or("Không đọc được âm lượng")?;
            done = phone::run("set_volume", &json!({"percent": (now + step).clamp(0, 100)})).await?;
        }
        Ok(format!("[happy] {}", self.line(&done, language == Language::En)))
    }

    /// `done` là câu báo kết quả của `PhonePlugin.kt` hoặc `pc.rs`.
    pub fn line(&self, done: &str, english: bool) -> String {
        let pick = |vi: String, en: String| if english { en } else { vi };
        match self {
            Self::Flashlight(true) => pick("Đèn pin bật rồi!".into(), "Flashlight's on!".into()),
            Self::Flashlight(false) => pick("Đèn pin tắt rồi!".into(), "Flashlight's off!".into()),
            Self::Volume(_) | Self::VolumeBy(_) | Self::Unmute => {
                let level = percents(done).last().copied().unwrap_or_default();
                pick(format!("Âm lượng đang ở {level}%!"), format!("Volume is at {level}%!"))
            }
            Self::Media("play") => pick("Nhạc lên rồi!".into(), "Music's playing!".into()),
            Self::Media("pause") => pick("Đã dừng nhạc!".into(), "Music's stopped!".into()),
            Self::Media("next") => pick("Đã gửi lệnh qua bài tiếp theo!".into(), "Skipping to the next track!".into()),
            Self::Media(_) => pick("Đã gửi lệnh về bài trước!".into(), "Going back a track!".into()),
            Self::Timer(seconds) => pick(format!("Đã gửi hẹn giờ {} cho Đồng hồ!", spell(*seconds, false)), format!("Sent a timer for {} to your Clock!", spell(*seconds, true))),
            Self::Alarm(h, m) => pick(format!("Đã gửi báo thức {h:02}:{m:02} cho Đồng hồ!"), format!("Sent a {h:02}:{m:02} alarm to your Clock!")),
            Self::OpenApp(name) => {
                let label = done.strip_prefix("Đã mở ").map_or(name.as_str(), |l| l.trim_end_matches('.'));
                pick(format!("Mở {label} đây!"), format!("Opening {label}!"))
            }
            Self::Battery if done.starts_with("Máy không có pin") => pick("Máy này không dùng pin.".into(), "This computer has no battery.".into()),
            Self::Battery => {
                let level = percents(done).first().copied().unwrap_or_default();
                let charging = done.contains("đang sạc");
                pick(format!("Pin còn {level}%{}.", if charging { ", đang sạc" } else { "" }), format!("Battery's at {level}%{}.", if charging { " and charging" } else { "" }))
            }
        }
    }
}

pub fn percents(text: &str) -> Vec<i64> {
    text.split('%').filter_map(|part| part.rsplit(' ').next()?.parse().ok()).collect()
}

fn spell(seconds: u64, english: bool) -> String {
    [(seconds / 3600, "tiếng", "hour"), (seconds / 60 % 60, "phút", "minute"), (seconds % 60, "giây", "second")].into_iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, vi, en)| if english { format!("{n} {en}{}", if n == 1 { "" } else { "s" }) } else { format!("{n} {vi}") })
        .collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_everyday_commands() {
        use Command::*;
        let app = |s: &str| OpenApp(s.into());
        for (text, want) in [
            ("Turn on the flashlight", Flashlight(true)), ("Hey Astra, can you turn the torch off please?", Flashlight(false)), ("Bật đèn pin giúp tôi nhé", Flashlight(true)),
            ("Set the volume to 50%", Volume(50)), ("volume thirty five percent", Volume(35)), ("Đặt âm lượng 40 phần trăm", Volume(40)), ("Mute", Volume(0)),
            ("Bật tiếng lên", Unmute), ("Mở Excel lên đi", app("excel")), ("khởi động Bambu Studio", app("bambu studio")), ("Turn it up", VolumeBy(20)), ("giảm âm lượng", VolumeBy(-20)),
            ("Pause the music.", Media("pause")), ("next song", Media("next")), ("mở nhạc đi", Media("play")),
            ("Set a timer for 5 minutes", Timer(300)), ("set a ten minute timer", Timer(600)), ("Set a timer for 1 hour and 30 minutes", Timer(5400)),
            ("timer for half an hour", Timer(1800)), ("Set a timer for an hour", Timer(3600)), ("hẹn giờ 1 tiếng 15 phút", Timer(4500)),
            ("Set an alarm for 7 a.m.", Alarm(7, 0)), ("wake me up at 6:30 am", Alarm(6, 30)), ("set an alarm for 7pm", Alarm(19, 0)), ("set an alarm for seven thirty pm", Alarm(19, 30)),
            ("set an alarm for 12 am", Alarm(0, 0)), ("Set an alarm for 18:45", Alarm(18, 45)), ("đặt báo thức 6 giờ rưỡi sáng", Alarm(6, 30)), ("báo thức lúc 5h15 chiều", Alarm(17, 15)),
            ("Open YouTube", app("youtube")), ("open the Google Maps app", app("google maps")), ("Mở Zalo", app("zalo")),
            ("How much battery do I have left?", Battery), ("What's my battery level?", Battery), ("pin còn bao nhiêu", Battery),
        ] {
            assert_eq!(parse(text, "Astra"), Some(want), "{text}");
        }
    }

    #[test]
    fn leaves_the_rest_to_the_ai() {
        for text in [
            "", "Astra", "Don't turn on the flashlight", "turn on the flashlight and open YouTube", "How does a flashlight work?", "turn on the lights",
            "set the volume to 150", "volume", "stop", "play Numb by Linkin Park", "why did the music stop",
            // Thiếu sáng hay chiều, hoặc có ngày.
            "set an alarm for 7", "wake me up at 6:30", "set an alarm for 7 am tomorrow", "set an alarm for 25:00", "đặt báo thức 6 giờ", "set an alarm for 7:5 am", "set an alarm for 13 am and noon",
            "set a timer", "set a timer for 5", "set a timer for 30 minutes to boil eggs", "set a timer for 30 hours", "hẹn giờ 5 giờ", "set a timer for 5 minutes 2 hours",
            "open vnexpress.net", "open https://bbc.com", "open YouTube and search for Chelsea", "open a website", "open the BBC website", "mở trang vnexpress", "mở bài Numb", "open the Linkin Park channel on YouTube",
            "remind me to call mom at 7 pm", "battery life tips",
        ] {
            assert_eq!(parse(text, "Astra"), None, "{text}");
        }
    }

    #[test]
    fn reports_what_the_phone_said() {
        assert_eq!(Command::Battery.line("Máy không có pin. Âm lượng máy tính 46%.", false), "Máy này không dùng pin.");
        assert_eq!(percents("Máy không có pin. Âm lượng máy tính 46%.").last(), Some(&46));
        assert_eq!(Command::Battery.line("Pin 80%, đang sạc. Âm lượng nhạc và video 46%.", true), "Battery's at 80% and charging.");
        assert_eq!(percents("Pin 80%, không sạc. Âm lượng nhạc và video 46%.").last(), Some(&46));
        assert_eq!(Command::Volume(50).line("Âm lượng nhạc và video đang ở 53%.", false), "Âm lượng đang ở 53%!");
        assert_eq!(Command::OpenApp("youtube".into()).line("Đã mở YouTube.", true), "Opening YouTube!");
        assert_eq!(Command::Timer(5401).line("", true), "Sent a timer for 1 hour 30 minutes 1 second to your Clock!");
    }
}
