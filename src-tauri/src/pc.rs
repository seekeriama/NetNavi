//! Điều khiển máy tính Windows. Cùng tên kỹ năng với `PhonePlugin.kt` để dùng chung lệnh nhanh và phần khai báo cho AI.
//!
//! Chỉ mở được ứng dụng có trong Start menu, không nhận đường dẫn, tham số hay lệnh tùy ý.

use serde_json::Value;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Player, GlobalSystemMediaTransportControlsSessionManager as Players,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
        System::{
            Com::{CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        },
        UI::{
            Shell::{
                BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteExW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// Trùng với tên trong `tools::device_definitions`.
pub const NAMES: [&str; 6] = ["open_app", "set_volume", "media", "phone_status", "search", "show_map"];

/// Tên người Việt hay gọi, và tên trong Windows bản tiếng Anh. Chỉ dùng khi Start menu không có tên được gọi.
const ALIASES: [(&str, &str); 14] = [
    ("may tinh", "calculator"), ("may tinh bo tui", "calculator"), ("cai dat", "settings"), ("may anh", "camera"), ("dong ho", "clock"), ("lich", "calendar"),
    ("cua hang", "microsoft store"), ("quan ly tac vu", "task manager"), ("trinh quan ly tac vu", "task manager"), ("thu muc", "file explorer"),
    ("quan ly file", "file explorer"), ("vs code", "visual studio code"), ("bang dieu khien", "control panel"), ("ve", "paint"),
];

/// Từ cho thấy đây là mục đi kèm, chỉ chọn khi người dùng gọi đúng từ đó.
const EXTRAS: [&str; 20] = [
    "reset", "utility", "read only", "help", "documentation", "manual", "readme", "guide", "release notes", "x86", "ise", "developer", "troubleshooter", "repair", "safe mode", "website", "command prompt", "import", "export", "settings",
];

type Done = Result<String, String>;

/// Chạy trên luồng riêng, vì các thành phần của Windows cần khởi tạo theo luồng và có thể chậm.
pub async fn run(name: &str, input: &Value) -> Done {
    let (name, input) = (name.to_string(), input.clone());
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        // SAFETY: mỗi lần khởi tạo thành công đi kèm đúng một lần đóng, trên cùng một luồng.
        let ready = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let _ = tx.send(work(&name, &input));
        if ready {
            unsafe { CoUninitialize() };
        }
    });
    rx.await.unwrap_or_else(|_| Err("Windows không trả lời".into()))
}

fn work(name: &str, input: &Value) -> Done {
    let text = |key: &str| input[key].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or(format!("Thiếu '{key}'"));
    match name {
        "open_app" => open_app(text("name")?),
        "set_volume" => set_volume(input),
        "media" => media(text("action")?, input["app"].as_str().unwrap_or("")),
        "phone_status" => status(),
        "search" => search(text("query")?, input["where"].as_str().unwrap_or("web")),
        "show_map" => {
            browse("https://www.google.com/maps/search/", &[("api", "1"), ("query", text("place")?)])?;
            Ok("Đã mở bản đồ trong trình duyệt.".into())
        }
        other => Err(format!("Không có kỹ năng '{other}' trên máy tính")),
    }
}

fn broken(e: windows::core::Error) -> String {
    format!("Windows báo lỗi: {}", e.message())
}

// ---- Ứng dụng ----

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    label: String,
    id: String,
}

/// Chữ thường, bỏ dấu tiếng Việt, mọi ký hiệu thành dấu cách.
fn plain(text: &str) -> String {
    const MARKS: [(&str, char); 7] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'), ("èéẻẽẹêềếểễệ", 'e'), ("ìíỉĩị", 'i'), ("òóỏõọôồốổỗộơờớởỡợ", 'o'), ("ùúủũụưừứửữự", 'u'), ("ỳýỷỹỵ", 'y'), ("đ", 'd'),
    ];
    let bare: String = text.to_lowercase().chars()
        .map(|c| MARKS.iter().find(|(set, _)| set.contains(c)).map_or(c, |(_, to)| *to))
        .map(|c| if c.is_alphanumeric() || c == '+' || c == '#' { c } else { ' ' }).collect();
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bỏ mục gỡ cài đặt và mục chỉ là trang web hay tài liệu đi kèm.
fn is_app(entry: &Entry) -> bool {
    let (label, id) = (plain(&entry.label), entry.id.to_lowercase());
    let removes = ["uninstall", "go cai dat", "go bo"].iter().any(|w| label.contains(w)) || label.starts_with("remove ") || id.contains("unins");
    let page = id.contains("://") || [".url", ".htm", ".html", ".pdf", ".txt", ".chm", ".rtf"].iter().any(|e| id.ends_with(e));
    !removes && !page && !label.is_empty()
}

fn installed() -> windows::core::Result<Vec<Entry>> {
    // SAFETY: gọi COM theo đúng tài liệu; chuỗi Windows cấp được trả lại ngay sau khi chép.
    unsafe {
        let name = |item: &IShellItem, kind: SIGDN| -> windows::core::Result<String> {
            let raw = item.GetDisplayName(kind)?;
            let text = String::from_utf16_lossy(raw.as_wide());
            CoTaskMemFree(Some(raw.0 as _));
            Ok(text)
        };
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut all = Vec::new();
        loop {
            let mut next = [None];
            let mut count = 0;
            if items.Next(&mut next, Some(&mut count)).is_err() || count == 0 {
                return Ok(all);
            }
            if let Some(item) = &next[0] && let (Ok(label), Ok(id)) = (name(item, SIGDN_NORMALDISPLAY), name(item, SIGDN_PARENTRELATIVEPARSING)) {
                all.push(Entry { label, id });
            }
        }
    }
}

/// Có trọn các từ này, đứng liền nhau.
fn has(label: &str, words: &str) -> bool {
    format!(" {label} ").contains(&format!(" {words} "))
}

/// Tên khớp hẳn trước, rồi ứng dụng chính có trọn các từ đó, rồi mục phụ, cuối cùng mới tới một phần của từ.
fn pick(all: &[Entry], name: &str) -> Result<Entry, String> {
    let wanted = plain(name);
    if wanted.is_empty() {
        return Err("Tên ứng dụng không hợp lệ".into());
    }
    let apps: Vec<(String, &Entry)> = all.iter().filter(|e| is_app(e)).map(|e| (plain(&e.label), e)).collect();
    let look = |wanted: &str| {
        let main = |label: &str| !EXTRAS.iter().any(|e| has(label, e) && !has(wanted, e));
        let tests: [&dyn Fn(&str) -> bool; 4] = [
            &|label| label == wanted,
            &|label| has(label, wanted) && main(label),
            &|label| has(label, wanted),
            // Từ quá ngắn thì khớp bừa vào giữa chữ khác.
            &|label| wanted.len() >= 4 && label.replace(' ', "").contains(&wanted.replace(' ', "")),
        ];
        tests.iter().map(|test| {
            let mut found: Vec<(String, Entry)> = apps.iter().filter(|(label, _)| test(label)).map(|(l, e)| (l.clone(), (*e).clone())).collect();
            // Một ứng dụng có thể có hai lối tắt cùng tên.
            let mut seen = std::collections::HashSet::new();
            found.retain(|(label, _)| seen.insert(label.clone()));
            found
        }).find(|found| !found.is_empty())
    };
    let alias = ALIASES.iter().find(|(from, _)| *from == wanted).map(|(_, to)| *to);
    let found = look(&wanted).filter(|_| alias.is_none()).or_else(|| alias.and_then(look)).or_else(|| look(&wanted))
        .ok_or_else(|| format!("Không thấy ứng dụng '{name}' trong Start menu. Có thể máy dùng tên khác, thử một lần với tên tiếng Anh hoặc tên đầy đủ."))?;
    match &found[..] {
        [(_, one)] => Ok(one.clone()),
        many => Err(format!("Có nhiều ứng dụng khớp, hỏi người dùng muốn mở cái nào: {}", many.iter().take(6).map(|(_, e)| e.label.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

fn open_app(name: &str) -> Done {
    let app = pick(&installed().map_err(broken)?, name)?;
    let target = HSTRING::from(format!("shell:AppsFolder\\{}", app.id));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(target.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `target` sống tới hết lời gọi. Mã ứng dụng lấy từ chính Start menu, không từ người dùng hay AI.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| format!("Không mở được {}: {}", app.label, e.message()))?;
    Ok(format!("Đã mở {}.", app.label))
}

// ---- Âm lượng ----

fn speaker() -> windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: gọi COM theo đúng tài liệu.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

fn level(speaker: &IAudioEndpointVolume) -> windows::core::Result<i64> {
    // SAFETY: chỉ đọc trạng thái loa.
    let (muted, scalar) = unsafe { (speaker.GetMute()?.as_bool(), speaker.GetMasterVolumeLevelScalar()?) };
    Ok(if muted { 0 } else { (scalar * 100.0).round() as i64 })
}

/// 0 nghĩa là tắt tiếng, giữ nguyên mức cũ để lệnh bật tiếng trả lại đúng mức đó.
fn set_volume(input: &Value) -> Done {
    let speaker = speaker().map_err(|_| "Không tìm thấy loa")?;
    let percent = input["percent"].as_i64();
    let loud = input["unmute"] == true;
    if !loud && !percent.is_some_and(|p| (0..=100).contains(&p)) {
        return Err("Âm lượng phải từ 0 tới 100".into());
    }
    // SAFETY: giá trị đã nằm trong 0 tới 1.
    unsafe {
        if let Some(p) = percent.filter(|p| *p > 0) {
            speaker.SetMasterVolumeLevelScalar(p as f32 / 100.0, std::ptr::null()).map_err(broken)?;
        }
        speaker.SetMute((!loud && percent == Some(0)).into(), std::ptr::null()).map_err(broken)?;
    }
    Ok(format!("Âm lượng máy tính đang ở {}%.", level(&speaker).map_err(broken)?))
}

fn status() -> Done {
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: Windows chỉ ghi vào `power`.
    let known = unsafe { GetSystemPowerStatus(&mut power) }.is_ok();
    // Cờ 128: máy không có pin; 255: không rõ.
    let battery = if known && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100 {
        format!("Pin {}%, {}.", power.BatteryLifePercent, if power.ACLineStatus == 1 { "đang sạc" } else { "không sạc" })
    } else {
        "Máy không có pin.".into()
    };
    let volume = speaker().and_then(|s| level(&s)).map_or("Không tìm thấy loa.".into(), |v| format!("Âm lượng máy tính {v}%."));
    Ok(format!("{battery} {volume}"))
}

// ---- Nhạc và video ----

/// Ra lệnh thẳng cho trình phát. Phím nhạc của bàn phím chỉ có một nút phát/dừng, nên "tạm dừng" lúc đang im có thể lại bật nhạc lên.
fn media(action: &str, app: &str) -> Done {
    if !["play", "pause", "next", "previous"].contains(&action) {
        return Err("'action' phải là play, pause, next hoặc previous".into());
    }
    let manager = Players::RequestAsync().and_then(|m| m.join()).map_err(broken)?;
    let name = |p: &Player| p.SourceAppUserModelId().map(|s| plain(&s.to_string())).unwrap_or_default();
    let status = |p: &Player| p.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).unwrap_or(Status::Closed);
    let mut players: Vec<Player> = manager.GetSessions().map_err(broken)?.into_iter().collect();
    // Trình phát Windows coi là đang dùng thì đứng đầu.
    if let Ok(current) = manager.GetCurrentSession().map(|c| name(&c)) {
        players.sort_by_key(|p| name(p) != current);
    }
    if !app.trim().is_empty() {
        let wanted = plain(app).replace(' ', "");
        players.retain(|p| name(p).replace(' ', "").contains(&wanted));
    }
    if players.is_empty() {
        return Err("Không có trình phát nhạc hay video nào đang mở. Hỏi người dùng muốn mở ứng dụng nào, hoặc dùng search với YouTube.".into());
    }
    let playing: Vec<Player> = players.iter().filter(|p| status(p) == Status::Playing).cloned().collect();
    let targets = match action {
        "pause" if playing.is_empty() => return Ok("Đã dừng nhạc.".into()),
        "pause" => playing,
        "play" if !playing.is_empty() => return Ok("Nhạc đang phát.".into()),
        _ => vec![playing.first().or(players.first()).cloned().ok_or("Không có trình phát")?],
    };
    for player in &targets {
        let asked = match action {
            "play" => player.TryPlayAsync(),
            "pause" => player.TryPauseAsync(),
            "next" => player.TrySkipNextAsync(),
            _ => player.TrySkipPreviousAsync(),
        };
        if !asked.and_then(|a| a.join()).map_err(broken)? {
            return Err("Trình phát không nhận lệnh này".into());
        }
    }
    Ok(match action {
        "play" => "Nhạc đang phát.",
        "pause" => "Đã dừng nhạc.",
        _ => "Đã gửi lệnh chuyển bài.",
    }.into())
}

// ---- Trình duyệt ----

/// Địa chỉ trang luôn cố định trong code; chữ người dùng chỉ nằm trong tham số đã mã hóa.
fn address(base: &str, query: &[(&str, &str)]) -> Result<String, String> {
    reqwest::Url::parse_with_params(base, query).map(Into::into).map_err(|e| e.to_string())
}

fn browse(base: &str, query: &[(&str, &str)]) -> Result<(), String> {
    tauri_plugin_opener::open_url(address(base, query)?, None::<&str>).map_err(|e| e.to_string())
}

fn search(query: &str, place: &str) -> Done {
    if place == "youtube" {
        browse("https://www.youtube.com/results", &[("search_query", query)])?;
        return Ok(format!("Đã mở YouTube tìm '{query}' trong trình duyệt. Bạn không nhìn thấy màn hình, nên chỉ nói là đang tìm và nhờ người dùng chọn."));
    }
    browse("https://www.google.com/search", &[("q", query)])?;
    Ok(format!("Đã mở trình duyệt tìm '{query}'. Bạn không nhìn thấy kết quả, đừng tự kể nội dung."))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn menu() -> Vec<Entry> {
        [
            ("Word", "Microsoft.Office.WINWORD.EXE.15"), ("Excel", "Microsoft.Office.EXCEL.EXE.15"), ("WordPad", "wordpad"), ("Google Chrome", "Chrome"),
            ("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), ("Notepad++", "npp"), ("Calculator", "calc!App"), ("Bambu Studio", "bambu"),
            ("Visual Studio Code", "Microsoft.VisualStudioCode"), ("Visual Studio 2026", "vs"), ("Uninstall Bambu Studio", "{x}\\bambu\\unins000.exe"),
            ("Bambu Help", "https://bambulab.com"), ("JMP Pro 18", "jmp"), ("Autodesk Inventor Professional 2020", "inv"), ("Inventor Reset Utility", "inv-r"), ("Inventor Read-only Mode 2020", "inv-o"), ("Zalo", "zalo"), ("Zalo", "zalo-2"), ("Trình phát đa phương tiện", "media"),
        ].map(|(label, id)| Entry { label: label.into(), id: id.into() }).into()
    }

    #[test]
    fn finds_the_app_people_mean() {
        for (say, want) in [
            ("word", "Word"), ("EXCEL", "Excel"), ("chrome", "Google Chrome"), ("notepad", "Notepad"), ("notepad++", "Notepad++"), ("bambu", "Bambu Studio"), ("jmp", "JMP Pro 18"),
            ("inventor", "Autodesk Inventor Professional 2020"), ("inventor reset", "Inventor Reset Utility"), ("zalo", "Zalo"), ("máy tính", "Calculator"), ("vs code", "Visual Studio Code"), ("trinh phat da phuong tien", "Trình phát đa phương tiện"),
        ] {
            assert_eq!(pick(&menu(), say).map(|e| e.label), Ok(want.to_string()), "{say}");
        }
    }

    #[test]
    fn asks_instead_of_guessing() {
        let several = pick(&menu(), "visual studio").unwrap_err();
        assert!(several.contains("Visual Studio Code") && several.contains("Visual Studio 2026"), "{several}");
        for missing in ["photoshop", "", "or", "uninstall bambu studio", "bambu help", "C:\\Windows\\System32\\cmd.exe", "..\\cmd.exe /c del"] {
            assert!(pick(&menu(), missing).is_err(), "{missing}");
        }
    }

    #[test]
    fn user_words_stay_inside_the_query() {
        assert_eq!(address("https://www.google.com/search", &[("q", "a&b=c #x")]).unwrap(), "https://www.google.com/search?q=a%26b%3Dc+%23x");
    }

    /// Chỉ tìm trong Start menu thật rồi in ra, không mở gì.
    #[test]
    #[ignore]
    fn looks_up_real_start_menu() {
        let all = std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            installed().unwrap()
        }).join().unwrap();
        println!("{} mục, dùng được {}", all.len(), all.iter().filter(|e| is_app(e)).count());
        for say in ["excel", "word", "chrome", "firefox", "edge", "notepad", "máy tính", "cài đặt", "quản lý tác vụ", "thư mục", "zalo", "autocad", "inventor", "jmp", "bambu studio", "lm studio", "paint", "minitab", "vs code", "powershell", "calibre", "netnavi"] {
            println!("  {say} -> {}", pick(&all, say).map_or_else(|e| format!("({e})"), |e| e.label));
        }
        assert!(all.len() > 20);
    }

    /// Đụng tới loa và mở Notepad thật, nên chỉ chạy khi được gọi đích danh. Trả lại mức âm lượng cũ.
    #[test]
    #[ignore]
    fn live_controls_this_computer() {
        tauri::async_runtime::block_on(control());
    }

    async fn control() {
        let go = |name: &'static str, input: Value| async move { let done = run(name, &input).await; println!("{name} {input}: {done:?}"); done };
        let before = std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let s = speaker().unwrap();
            (s.GetMute().unwrap().as_bool(), s.GetMasterVolumeLevelScalar().unwrap())
        }).join().unwrap();
        println!("trước: {before:?}");
        let quiet = go("set_volume", json!({"percent": 12})).await;
        let muted = go("set_volume", json!({"percent": 0})).await;
        let status = go("phone_status", json!({})).await;
        let back = go("set_volume", json!({"unmute": true})).await;
        let bad = go("set_volume", json!({"percent": 150})).await;
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let s = speaker().unwrap();
            s.SetMasterVolumeLevelScalar(before.1, std::ptr::null()).unwrap();
            s.SetMute(before.0.into(), std::ptr::null()).unwrap();
            println!("trả lại: {:?} {:?}", s.GetMute().unwrap(), s.GetMasterVolumeLevelScalar().unwrap());
        }).join().unwrap();
        assert!(quiet.unwrap().contains("12%") && muted.unwrap().contains(" 0%") && status.unwrap().contains(" 0%") && back.unwrap().contains("12%") && bad.is_err());
        assert!(go("open_app", json!({"name": "ứng dụng không có thật"})).await.is_err());
        assert_eq!(go("open_app", json!({"name": "notepad"})).await.unwrap(), "Đã mở Notepad.");
    }
}
