//! Đọc tiếng Việt trên Windows bằng giọng Piper, chạy ngay trên máy. Chữ được đọc không gửi đi đâu.

use std::{
    collections::VecDeque, fs, path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, atomic::{AtomicU32, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}},
    time::Duration,
};

use cpal::{SampleFormat, SizedSample, traits::{DeviceTrait, HostTrait, StreamTrait}};
use sha2::{Digest, Sha256};
use sherpa_onnx::{GenerationConfig, LinearResampler, OfflineTts, OfflineTtsConfig};
use tokio::sync::oneshot;

/// File giọng và mã SHA-256. Mục cuối là cả thư mục phiên âm, xem `digest`.
const FILES: [(&str, &str); 3] = [
    ("voice.onnx", "df1512ef3265609f147ae23726b8c8867c6d28e60acb9ffca3545e11783b809f"),
    ("tokens.txt", "87c8ef66eae5473ed0cc0366b3964c736ca6c5f676c979522ea31234e47430b9"),
    ("espeak-ng-data", "c6a99f8711cee3bd7cc023a3e91f6ee2f3001e65e98e885511e62cf8bc8b8530"),
];

/// Lâu không đọc thì nhả model để đỡ tốn RAM. Nạp lại mất chưa tới một giây.
const KEEP: Duration = Duration::from_secs(120);

struct Say {
    turn: u32,
    text: String,
    done: oneshot::Sender<Result<(), String>>,
}

struct Speaker {
    dir: PathBuf,
    tx: Sender<Say>,
}

static SPEAKER: OnceLock<Speaker> = OnceLock::new();
/// Tăng lên mỗi khi có câu mới hoặc bị ngắt; câu mang số cũ thì dừng ngay.
static TURN: AtomicU32 = AtomicU32::new(0);

pub fn start(data: &Path) {
    let (tx, rx) = channel();
    let dir = data.join("models").join("speech");
    if SPEAKER.set(Speaker { dir: dir.clone(), tx }).is_ok() {
        std::thread::spawn(move || run(&dir, rx));
    }
}

/// Có giọng cho ngôn ngữ này chưa. Mã SHA-256 được kiểm khi nạp, lần đọc đầu tiên.
pub fn ready(language: &str) -> bool {
    language.starts_with("vi") && SPEAKER.get().is_some_and(|s| FILES.iter().all(|(name, _)| s.dir.join(name).exists()))
}

/// Xong khi đọc hết câu hoặc bị ngắt.
pub async fn speak(text: String) -> Result<(), String> {
    let speaker = SPEAKER.get().ok_or("Chưa có giọng đọc")?;
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let (done, wait) = oneshot::channel();
    speaker.tx.send(Say { turn, text, done }).map_err(|_| "Giọng đọc đã dừng")?;
    wait.await.unwrap_or(Ok(()))
}

pub fn hush() {
    TURN.fetch_add(1, Ordering::SeqCst);
}

fn stale(turn: u32) -> bool {
    TURN.load(Ordering::SeqCst) != turn
}

fn run(dir: &Path, rx: Receiver<Say>) {
    let mut voice = None;
    loop {
        let say = match rx.recv_timeout(KEEP) {
            Ok(say) => say,
            Err(RecvTimeoutError::Timeout) => {
                voice = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let result = if stale(say.turn) { Ok(()) } else {
            if voice.is_none() {
                voice = load(dir).map_err(|e| eprintln!("{e}")).ok();
            }
            match &voice {
                Some(v) => play(v, &say.text, say.turn),
                None => Err("Không nạp được giọng đọc. Chạy lại models.ps1.".into()),
            }
        };
        let _ = say.done.send(result);
    }
}

/// Mã của một file, hoặc của cả thư mục: tên, độ dài rồi nội dung từng file, xếp theo tên.
fn digest(path: &Path) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    if path.is_dir() {
        let root = path.parent().unwrap_or(path);
        let mut files: Vec<(String, PathBuf)> = walkdir::WalkDir::new(path).into_iter().flatten().filter(|e| e.file_type().is_file())
            .map(|e| (e.path().strip_prefix(root).unwrap_or(e.path()).to_string_lossy().replace('\\', "/"), e.into_path())).collect();
        files.sort();
        for (name, file) in files {
            let data = fs::read(file)?;
            hash.update(name.as_bytes());
            hash.update((data.len() as u64).to_le_bytes());
            hash.update(data);
        }
    } else {
        hash.update(fs::read(path)?);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn load(dir: &Path) -> Result<OfflineTts, String> {
    for (name, sha) in FILES {
        if digest(&dir.join(name)).map_err(|e| format!("Không đọc được giọng {name}: {e}"))? != sha {
            return Err(format!("Giọng đọc {name} không đúng bản gốc nên tôi không dùng."));
        }
    }
    let file = |i: usize| Some(dir.join(FILES[i].0).to_string_lossy().into_owned());
    let mut config = OfflineTtsConfig { max_num_sentences: 1, silence_scale: 0.2, ..Default::default() };
    config.model.vits.model = file(0);
    config.model.vits.tokens = file(1);
    config.model.vits.data_dir = file(2);
    // Mức của chính giọng này, theo MODEL_CARD.
    config.model.vits.noise_scale = 0.5;
    config.model.vits.noise_scale_w = 0.333;
    config.model.num_threads = 2;
    config.model.provider = Some("cpu".into());
    OfflineTts::create(&config).ok_or_else(|| "Không nạp được giọng đọc".into())
}

/// Cắt theo câu để đọc được câu đầu ngay, không chờ tạo xong cả đoạn.
fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut letters = text.chars().filter(|c| *c != '\0').peekable();
    while let Some(c) = letters.next() {
        let end = c == '\n' || (matches!(c, '.' | '!' | '?' | '…' | ':' | ';') && letters.peek().is_none_or(|n| n.is_whitespace()));
        out.last_mut().unwrap().push(if c == '\n' { ' ' } else { c });
        if end {
            out.push(String::new());
        }
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| s.chars().any(char::is_alphanumeric)).collect()
}

fn generate(voice: &OfflineTts, text: &str) -> Option<Vec<f32>> {
    voice.generate_with_config(text, &GenerationConfig::default(), None::<fn(&[f32], f32) -> bool>).map(|a| a.samples().to_vec())
}

fn play(voice: &OfflineTts, text: &str, turn: u32) -> Result<(), String> {
    let device = cpal::default_host().default_output_device().ok_or("Không tìm thấy loa")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let resampler = LinearResampler::create(voice.sample_rate(), config.sample_rate() as i32).ok_or("Không đổi được tần số loa")?;
    let queue = Arc::new(Mutex::new(VecDeque::new()));
    let lost = Arc::new(AtomicU32::new(0));
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config.into(), &queue, &lost, turn, |s| s),
        SampleFormat::I16 => build::<i16>(&device, config.into(), &queue, &lost, turn, |s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16),
        SampleFormat::I32 => build::<i32>(&device, config.into(), &queue, &lost, turn, |s| (f64::from(s.clamp(-1.0, 1.0)) * 2_147_483_647.0) as i32),
        other => return Err(format!("Loa dùng định dạng {other} chưa hỗ trợ")),
    }.map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    for sentence in sentences(text) {
        if stale(turn) {
            return Ok(());
        }
        let Some(samples) = generate(voice, &sentence) else { continue };
        queue.lock().unwrap().extend(resampler.resample(&samples, true));
        resampler.reset();
    }
    while !stale(turn) && !queue.lock().unwrap().is_empty() {
        if lost.load(Ordering::Relaxed) > 0 {
            return Err("Loa vừa mất kết nối".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Mẫu cuối còn nằm trong bộ đệm của loa.
    std::thread::sleep(Duration::from_millis(if stale(turn) { 0 } else { 150 }));
    Ok(())
}

fn build<T: SizedSample + Send + 'static>(device: &cpal::Device, config: cpal::StreamConfig, queue: &Arc<Mutex<VecDeque<f32>>>, lost: &Arc<AtomicU32>, turn: u32, to: fn(f32) -> T) -> Result<cpal::Stream, cpal::Error> {
    let channels = config.channels.max(1) as usize;
    let (queue, lost) = (queue.clone(), lost.clone());
    device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            let mut queue = queue.lock().unwrap();
            if stale(turn) {
                queue.clear();
            }
            for frame in out.chunks_mut(channels) {
                frame.fill(to(queue.pop_front().unwrap_or(0.0)));
            }
        },
        move |e| {
            if !matches!(e.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::DeviceChanged) {
                lost.store(1, Ordering::Relaxed);
            }
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sentences_but_not_numbers() {
        assert_eq!(sentences("Đến giờ rồi: uống nước. Cậu nhớ nhé!"), ["Đến giờ rồi:", "uống nước.", "Cậu nhớ nhé!"]);
        assert_eq!(sentences("Dày 3.5 mm\nXong"), ["Dày 3.5 mm", "Xong"]);
        assert!(sentences(" … \n").is_empty());
    }

    #[test]
    fn refuses_missing_or_altered_voice() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).is_err());
        fs::write(dir.path().join("voice.onnx"), "giả").unwrap();
        assert!(load(dir.path()).err().unwrap().contains("không đúng bản gốc"));
    }

    /// Tạo tiếng nói rồi cho bộ nhận dạng nghe lại, không phát ra loa. Cần NAVI_MODELS.
    #[test]
    #[ignore]
    fn speech_is_understood_by_recognizer() {
        let models = PathBuf::from(std::env::var("NAVI_MODELS").unwrap());
        let voice = load(&models.join("speech")).unwrap();
        let mut ears = crate::wake::Ears::new(&models, crate::store::Sensitivity::Medium).unwrap();
        for (say, expect) in [("Đến giờ rồi, uống nước nhé.", "uống nước"), ("Ba giờ chiều nay cậu có cuộc họp.", "cuộc họp"), ("Có 25 việc cần làm.", "hai mươi lăm")] {
            let begun = std::time::Instant::now();
            let samples = generate(&voice, say).unwrap();
            let seconds = samples.len() as f32 / voice.sample_rate() as f32;
            let took = begun.elapsed();
            let resampler = LinearResampler::create(voice.sample_rate(), 16_000).unwrap();
            ears.listen();
            let mut audio = resampler.resample(&samples, true);
            audio.extend(vec![0.0; 24_000]);
            let heard = audio.chunks(160).find_map(|c| ears.hear(c));
            println!("đọc '{say}' ({seconds:.1} giây, tạo trong {took:?}), nghe lại: {heard:?}");
            assert!(matches!(heard, Some(crate::wake::Heard::Command(t)) if t.to_lowercase().contains(expect)));
        }
    }
}
