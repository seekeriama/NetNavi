//! Nghe trên máy tính: chờ "OK Navi", ghi câu lệnh rồi chuyển thành chữ. Mọi bước chạy ngay trên máy.
//!
//! Âm thanh chỉ nằm trong RAM: không ghi ra file, không gửi đi đâu. Khi đang chờ chỉ có bộ dò từ khóa chạy;
//! bộ nhận dạng câu chỉ chạy trên đoạn nói sau "OK Navi" hoặc sau khi bấm nút Nói.

use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Mic {
    id: String,
    name: String,
}

#[cfg(windows)]
mod imp {
    use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::{Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, time::Duration};

    use cpal::{ErrorKind, SampleFormat, SizedSample, traits::{DeviceTrait, HostTrait, StreamTrait}};
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use sherpa_onnx::{
        KeywordSpotter, KeywordSpotterConfig, LinearResampler, OfflineRecognizer, OfflineRecognizerConfig, OnlineStream,
        SileroVadModelConfig, VadModelConfig, VoiceActivityDetector,
    };
    use tauri::{AppHandle, Emitter, Manager};

    use super::Mic;
    use crate::store::{Sensitivity, Settings};

    const RATE: usize = 16_000;
    /// Silero VAD nhận đúng 512 mẫu mỗi lần.
    const WINDOW: usize = 512;
    /// Giữ lại một chút tiếng ngay trước lúc nhận ra từ khóa, để không mất chữ đầu khi nói liền "OK Navi mở…".
    const PREROLL: usize = RATE * 3 / 10;
    /// Đuôi chữ "Navi" lọt vào đoạn ghi ngắn hơn mức này nên không bị coi là câu lệnh.
    const MIN_VOICE: usize = RATE * 4 / 10;
    /// Im lặng để coi là nói xong. VAD báo hết tiếng chậm 0,25 giây nên tổng cộng khoảng 1 giây.
    const END_SILENCE: usize = RATE * 3 / 4;
    const WAIT_LIMIT: usize = RATE * 7;
    const LENGTH_LIMIT: usize = RATE * 15;
    const RETRY: Duration = Duration::from_secs(5);

    /// File model và mã SHA-256. Sai mã thì không nạp, để file bị tráo hay hỏng không được chạy.
    const FILES: [(&str, &str); 9] = [
        ("wake/encoder.onnx", "1e721676515bcd42a186979733981213c66c80db680e1cc582dfedf3be76e678"),
        ("wake/decoder.onnx", "e40ff43297abe815e8898494c17e71bba2152d9d40fa3eb803f75d0f7533329a"),
        ("wake/joiner.onnx", "eae9da0c7e1e6c6a3f4cc42d167899c388f6c6701b94cb96320e4f55df79624c"),
        ("wake/tokens.txt", "fd2ded4050a55d2b1578870ba8697d02371980217806b7558bd0a5cc60f3ba53"),
        ("vi/encoder.onnx", "b3abdef7a660fea7faf5e076b3c7613b0fc98406707103784d018189bb522124"),
        ("vi/decoder.onnx", "d1d27cca84c824a8acf5ce6edf0f2c0880cfe295d2e69b95134de1707e1d9998"),
        ("vi/joiner.onnx", "38ec49e1c18e4feb0cad4de13e25c83a866cf56f4a66f22e8ff579d591a69a46"),
        ("vi/tokens.txt", "f536d03c2e95ebd2930cf0abec88e823bd17d3c1933da7ae6a82db3b80605e15"),
        ("vad.onnx", "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"),
    ];

    /// Model từ khóa học từ tiếng Anh; đây là các cách nó "nghe" người Việt nói "OK Navi".
    const HEADS: [&str; 6] = ["▁OKAY", "▁O K", "▁O K A Y", "▁OH ▁K", "▁OH ▁K A Y", "▁O K E"];
    const TAILS: [&str; 9] = ["▁NA V I", "▁NA V Y", "▁NA VI", "▁NA ▁VI", "▁NA VE", "▁NA V E E", "▁NA V E", "▁NO V I", "▁NO VI"];

    fn keywords(sensitivity: Sensitivity) -> String {
        let (boost, threshold) = match sensitivity {
            Sensitivity::Low => (1.0, 0.35),
            Sensitivity::Medium => (2.5, 0.05),
            Sensitivity::High => (4.0, 0.05),
        };
        HEADS.iter().flat_map(|h| TAILS.iter().map(move |t| format!("{h} {t} :{boost:.1} #{threshold:.2} @OK_NAVI\n"))).collect()
    }

    fn check_models(dir: &Path) -> Result<(), String> {
        for (name, sha) in FILES {
            let data = fs::read(dir.join(name)).map_err(|_| "Chưa có model nghe. Chạy models.ps1 trong thư mục dự án để tải.".to_string())?;
            let found: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
            if found != sha {
                return Err(format!("File model {name} không đúng bản gốc nên tôi không dùng. Chạy lại models.ps1."));
            }
        }
        Ok(())
    }

    #[derive(Debug, PartialEq)]
    pub enum Heard {
        /// Vừa nghe thấy "OK Navi", bắt đầu ghi câu lệnh.
        Wake,
        /// Câu lệnh, rỗng nếu không ai nói gì.
        Command(String),
    }

    struct Recording {
        samples: Vec<f32>,
        voiced: usize,
        silence: usize,
    }

    /// Phần xử lý âm thanh 16 kHz, không dính tới micro hay cửa sổ.
    pub struct Ears {
        spotter: KeywordSpotter,
        stream: OnlineStream,
        vad: VoiceActivityDetector,
        recognizer: OfflineRecognizer,
        pending: Vec<f32>,
        preroll: VecDeque<f32>,
        recording: Option<Recording>,
    }

    impl Ears {
        pub fn new(dir: &Path, sensitivity: Sensitivity) -> Result<Self, String> {
            check_models(dir)?;
            let file = |i: usize| Some(dir.join(FILES[i].0).to_string_lossy().into_owned());
            let cpu = || Some("cpu".to_string());

            let mut kws = KeywordSpotterConfig::default();
            kws.model_config.transducer.encoder = file(0);
            kws.model_config.transducer.decoder = file(1);
            kws.model_config.transducer.joiner = file(2);
            kws.model_config.tokens = file(3);
            kws.model_config.num_threads = 1;
            kws.model_config.provider = cpu();
            kws.keywords_buf = Some(keywords(sensitivity));
            let spotter = KeywordSpotter::create(&kws).ok_or("Không nạp được bộ dò từ khóa")?;

            let mut asr = OfflineRecognizerConfig::default();
            asr.model_config.transducer.encoder = file(4);
            asr.model_config.transducer.decoder = file(5);
            asr.model_config.transducer.joiner = file(6);
            asr.model_config.tokens = file(7);
            asr.model_config.num_threads = 4;
            asr.model_config.provider = cpu();
            let recognizer = OfflineRecognizer::create(&asr).ok_or("Không nạp được bộ nhận dạng tiếng Việt")?;

            let vad = VadModelConfig {
                silero_vad: SileroVadModelConfig {
                    model: file(8),
                    threshold: 0.5,
                    min_silence_duration: 0.25,
                    min_speech_duration: 0.1,
                    window_size: WINDOW as i32,
                    max_speech_duration: 30.0,
                },
                sample_rate: RATE as i32,
                num_threads: 1,
                provider: cpu(),
                ..Default::default()
            };
            let vad = VoiceActivityDetector::create(&vad, 30.0).ok_or("Không nạp được bộ phát hiện tiếng nói")?;
            let stream = spotter.create_stream();
            Ok(Self { spotter, stream, vad, recognizer, pending: Vec::new(), preroll: VecDeque::new(), recording: None })
        }

        /// Quên hết âm thanh đang giữ và quay về trạng thái chờ.
        pub fn reset(&mut self) {
            self.recording = None;
            self.pending.clear();
            self.preroll.clear();
            self.stream = self.spotter.create_stream();
        }

        pub fn recording(&self) -> bool {
            self.recording.is_some()
        }

        pub fn listen(&mut self) {
            self.vad.reset();
            self.vad.clear();
            self.pending = self.preroll.drain(..).collect();
            self.recording = Some(Recording { samples: Vec::new(), voiced: 0, silence: 0 });
        }

        /// Dừng ghi ngay và nhận dạng phần đã có.
        pub fn finish(&mut self) -> String {
            let text = match self.recording.take() {
                Some(r) if r.voiced >= MIN_VOICE => self.recognize(&r.samples),
                _ => String::new(),
            };
            self.reset();
            text
        }

        pub fn hear(&mut self, samples: &[f32]) -> Option<Heard> {
            if self.recording.is_some() {
                self.pending.extend_from_slice(samples);
                return self.record().then(|| Heard::Command(self.finish()));
            }
            self.preroll.extend(samples);
            let extra = self.preroll.len().saturating_sub(PREROLL);
            self.preroll.drain(..extra);
            self.stream.accept_waveform(RATE as i32, samples);
            while self.spotter.is_ready(&self.stream) {
                self.spotter.decode(&self.stream);
                if self.spotter.get_result(&self.stream).is_some_and(|r| !r.keyword.is_empty()) {
                    self.spotter.reset(&self.stream);
                    self.listen();
                    return Some(Heard::Wake);
                }
            }
            None
        }

        /// Trả về `true` khi câu lệnh đã xong.
        fn record(&mut self) -> bool {
            let Some(r) = self.recording.as_mut() else { return false };
            let whole = self.pending.len() / WINDOW * WINDOW;
            for window in self.pending[..whole].chunks_exact(WINDOW) {
                self.vad.accept_waveform(window);
                r.samples.extend_from_slice(window);
                if self.vad.detected() {
                    r.voiced += WINDOW;
                    r.silence = 0;
                } else {
                    r.silence += WINDOW;
                }
            }
            // VAD giữ lại các đoạn đã cắt; ta không dùng nên bỏ ngay.
            while !self.vad.is_empty() {
                self.vad.pop();
            }
            self.pending.drain(..whole);
            let spoke = r.voiced >= MIN_VOICE;
            (spoke && r.silence >= END_SILENCE) || (!spoke && r.samples.len() >= WAIT_LIMIT) || r.samples.len() >= LENGTH_LIMIT
        }

        fn recognize(&self, samples: &[f32]) -> String {
            let stream = self.recognizer.create_stream();
            stream.accept_waveform(RATE as i32, samples);
            self.recognizer.decode(&stream);
            tidy(&stream.get_result().map(|r| r.text).unwrap_or_default())
        }
    }

    /// Model trả chữ in hoa, đôi khi còn đuôi của chữ "Navi" ở đầu câu.
    pub fn tidy(text: &str) -> String {
        let lower = text.trim().to_lowercase();
        let mut words: Vec<&str> = lower.split_whitespace().collect();
        for tail in [&["ô", "kê", "na", "vi"][..], &["na", "vi"], &["navi"], &["vi"]] {
            if words.starts_with(tail) {
                words.drain(..tail.len());
                break;
            }
        }
        let text = words.join(" ");
        let mut letters = text.chars();
        letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
    }

    enum Msg {
        Audio(u32, Vec<f32>),
        Lost(u32),
        Setup(bool, String, Sensitivity),
        Pause(bool),
        Mute(bool),
        Listen,
        Stop,
    }

    pub struct Wake {
        tx: Sender<Msg>,
        state: Mutex<String>,
    }

    impl Wake {
        fn send(&self, msg: Msg) {
            let _ = self.tx.send(msg);
        }
    }

    struct Micro {
        _stream: cpal::Stream,
        resampler: Option<LinearResampler>,
    }

    /// Mở micro. `id` rỗng, hoặc micro đã rút ra, thì dùng micro mặc định của Windows.
    fn open(id: &str, turn: u32, tx: &Sender<Msg>) -> Result<Micro, String> {
        let host = cpal::default_host();
        let chosen = id.parse().ok().and_then(|id| host.device_by_id(&id));
        let device = chosen.or_else(|| host.default_input_device()).ok_or("Không tìm thấy micro nào")?;
        let config = device.default_input_config().map_err(|e| format!("Không dùng được micro: {e}"))?;
        let rate = config.sample_rate() as i32;
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.into(), turn, tx, |s| s),
            SampleFormat::I16 => build::<i16>(&device, config.into(), turn, tx, |s| f32::from(s) / 32_768.0),
            SampleFormat::I32 => build::<i32>(&device, config.into(), turn, tx, |s| s as f32 / 2_147_483_648.0),
            other => return Err(format!("Micro dùng định dạng {other} chưa hỗ trợ")),
        };
        let stream = stream.and_then(|s| s.play().map(|()| s)).map_err(|e| match e.kind() {
            ErrorKind::PermissionDenied => "Windows đang chặn micro. Bật trong Settings, Privacy & security, Microphone.".to_string(),
            _ => format!("Không mở được micro: {e}"),
        })?;
        let resampler = if rate as usize == RATE { None } else { Some(LinearResampler::create(rate, RATE as i32).ok_or("Không đổi được tần số micro")?) };
        Ok(Micro { _stream: stream, resampler })
    }

    fn build<T: SizedSample + Send + 'static>(device: &cpal::Device, config: cpal::StreamConfig, turn: u32, tx: &Sender<Msg>, to: fn(T) -> f32) -> Result<cpal::Stream, cpal::Error> {
        let channels = config.channels.max(1) as usize;
        let (audio, lost) = (tx.clone(), tx.clone());
        device.build_input_stream(
            config,
            move |data: &[T], _| {
                let mono = data.chunks(channels).map(|f| f.iter().map(|s| to(*s)).sum::<f32>() / f.len() as f32).collect();
                let _ = audio.send(Msg::Audio(turn, mono));
            },
            move |e| {
                if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged) {
                    let _ = lost.send(Msg::Lost(turn));
                }
            },
            None,
        )
    }

    struct Engine {
        app: AppHandle,
        tx: Sender<Msg>,
        models: PathBuf,
        enabled: bool,
        paused: bool,
        muted: bool,
        mic: String,
        sensitivity: Sensitivity,
        ears: Option<Ears>,
        micro: Option<Micro>,
        /// Số thứ tự lần mở micro, để bỏ qua âm thanh còn sót của lần trước.
        turn: u32,
    }

    impl Engine {
        fn say(&self, state: &str) {
            let wake = self.app.state::<Wake>();
            // Nhả khóa trước khi gọi sang luồng giao diện, vì luồng đó cũng đọc trạng thái này.
            let old = std::mem::replace(&mut *wake.state.lock().unwrap(), state.into());
            if old != state {
                let _ = self.app.emit("wake-state", state);
                crate::tray::tell(&self.app, state);
            }
        }

        fn heard(&self, text: &str, error: &str) {
            let _ = self.app.emit("wake-heard", json!({"text": text, "error": error}));
        }

        fn close(&mut self) {
            self.micro = None;
            self.turn += 1;
            if let Some(ears) = &mut self.ears {
                ears.reset();
            }
        }

        fn ready(&mut self) -> Result<(), String> {
            if self.ears.is_none() {
                self.ears = Some(Ears::new(&self.models, self.sensitivity)?);
            }
            if self.micro.is_none() {
                self.turn += 1;
                self.micro = Some(open(&self.mic, self.turn, &self.tx)?);
            }
            Ok(())
        }

        fn recording(&self) -> bool {
            self.ears.as_ref().is_some_and(Ears::recording)
        }

        /// Micro chỉ mở khi đang chờ "OK Navi" hoặc đang ghi câu lệnh; còn lại tắt hẳn.
        fn settle(&mut self) {
            if self.recording() {
                return self.say("listening");
            }
            if self.enabled && !self.paused {
                match self.ready() {
                    Ok(()) => self.say("waiting"),
                    Err(e) => self.say(&format!("error:{e}")),
                }
            } else {
                self.close();
                self.say(if self.enabled { "paused" } else { "off" });
            }
        }

        fn audio(&mut self, samples: &[f32]) {
            let (Some(ears), Some(micro)) = (&mut self.ears, &self.micro) else { return };
            if self.muted && !ears.recording() {
                return;
            }
            let heard = match &micro.resampler {
                Some(r) => ears.hear(&r.resample(samples, false)),
                None => ears.hear(samples),
            };
            match heard {
                Some(Heard::Wake) => {
                    crate::tray::raise(&self.app);
                    let _ = self.app.emit("wake-word", ());
                    self.say("listening");
                }
                Some(Heard::Command(text)) => {
                    self.heard(&text, "");
                    self.settle();
                }
                None => {}
            }
        }

        fn run(mut self, rx: Receiver<Msg>) {
            loop {
                match rx.recv_timeout(RETRY) {
                    Ok(Msg::Audio(turn, samples)) if turn == self.turn => self.audio(&samples),
                    Ok(Msg::Audio(..)) => {}
                    Ok(Msg::Lost(turn)) => {
                        if turn == self.turn {
                            if self.recording() {
                                self.heard("", "mic");
                            }
                            self.close();
                            self.say("error:Mất kết nối micro, tôi đang thử lại.");
                        }
                    }
                    Ok(Msg::Setup(enabled, mic, sensitivity)) => {
                        if self.recording() {
                            self.heard("", "aborted");
                        }
                        if !enabled || sensitivity != self.sensitivity {
                            self.ears = None;
                        }
                        (self.enabled, self.mic, self.sensitivity) = (enabled, mic, sensitivity);
                        self.close();
                        self.settle();
                    }
                    Ok(Msg::Pause(paused)) => {
                        self.paused = paused;
                        self.settle();
                    }
                    Ok(Msg::Mute(muted)) => {
                        self.muted = muted;
                        if let Some(ears) = self.ears.as_mut().filter(|e| !e.recording()) {
                            ears.reset();
                        }
                    }
                    Ok(Msg::Listen) => match self.ready() {
                        Ok(()) => {
                            self.ears.as_mut().unwrap().listen();
                            self.say("listening");
                        }
                        Err(e) => {
                            self.heard("", &e);
                            self.settle();
                        }
                    },
                    Ok(Msg::Stop) => {
                        if self.recording() {
                            let text = self.ears.as_mut().unwrap().finish();
                            self.heard(&text, "");
                        }
                        self.settle();
                    }
                    // Đang mở mà 5 giây không có mẫu nào (máy vừa ngủ dậy, micro bị rút): mở lại.
                    Err(RecvTimeoutError::Timeout) => {
                        if self.micro.is_some() || (self.enabled && !self.paused) {
                            if self.recording() {
                                self.heard("", "mic");
                            }
                            self.close();
                            self.settle();
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    pub fn start(app: &AppHandle, data: &Path, settings: &Settings) {
        let (tx, rx) = channel();
        app.manage(Wake { tx: tx.clone(), state: Mutex::new("off".into()) });
        let engine = Engine {
            app: app.clone(), tx, models: data.join("models"), enabled: false, paused: false, muted: false,
            mic: String::new(), sensitivity: settings.sensitivity, ears: None, micro: None, turn: 0,
        };
        std::thread::spawn(move || engine.run(rx));
        setup(app, settings);
    }

    pub fn setup(app: &AppHandle, s: &Settings) {
        app.state::<Wake>().send(Msg::Setup(s.wake, s.mic.clone(), s.sensitivity));
    }

    pub fn pause(app: &AppHandle, paused: bool) {
        app.state::<Wake>().send(Msg::Pause(paused));
    }

    pub fn state(app: &AppHandle) -> String {
        app.state::<Wake>().state.lock().unwrap().clone()
    }

    pub fn listen(app: &AppHandle) {
        app.state::<Wake>().send(Msg::Listen);
    }

    pub fn stop(app: &AppHandle) {
        app.state::<Wake>().send(Msg::Stop);
    }

    pub fn mute(app: &AppHandle, muted: bool) {
        app.state::<Wake>().send(Msg::Mute(muted));
    }

    pub fn mics() -> Vec<Mic> {
        let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
        devices.filter_map(|d| {
            let about = d.description().ok()?;
            Some(Mic { id: d.id().ok()?.to_string(), name: about.extended().next().unwrap_or(about.name()).to_string() })
        }).collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tidies_recognized_text() {
            assert_eq!(tidy(" VI MỞ YOUTUBE "), "Mở youtube");
            assert_eq!(tidy("Ô KÊ NA VI MẤY GIỜ RỒI"), "Mấy giờ rồi");
            assert_eq!(tidy("VIỆC HÔM NAY"), "Việc hôm nay");
            assert_eq!(tidy("VI"), "");
            assert_eq!(tidy(""), "");
        }

        #[test]
        fn refuses_missing_or_altered_models() {
            let dir = tempfile::tempdir().unwrap();
            assert!(check_models(dir.path()).unwrap_err().contains("models.ps1"));
            for (name, _) in FILES {
                fs::create_dir_all(dir.path().join(name).parent().unwrap()).unwrap();
                fs::write(dir.path().join(name), "giả").unwrap();
            }
            assert!(check_models(dir.path()).unwrap_err().contains("không đúng bản gốc"));
        }

        fn wav(path: &str) -> Vec<f32> {
            let w = sherpa_onnx::Wave::read(path).expect(path);
            assert_eq!(w.sample_rate() as usize, RATE);
            w.samples().to_vec()
        }

        fn feed(ears: &mut Ears, audio: &[f32]) -> Vec<Heard> {
            audio.chunks(160).filter_map(|c| ears.hear(c)).collect()
        }

        /// Cần model và file mẫu: đặt NAVI_MODELS và NAVI_WAVS (thư mục có wake*.wav, other*.wav, command.wav), rồi chạy với `--ignored`.
        #[test]
        #[ignore]
        fn hears_wake_word_then_command() {
            let (models, wavs) = (std::env::var("NAVI_MODELS").unwrap(), std::env::var("NAVI_WAVS").unwrap());
            let mut ears = Ears::new(Path::new(&models), Sensitivity::Medium).unwrap();
            let quiet = |ms: usize| vec![0.0; RATE * ms / 1000];
            let command = wav(&format!("{wavs}/command.wav"));

            // Nói câu lệnh mà không gọi "OK Navi" thì không có gì xảy ra.
            assert_eq!(feed(&mut ears, &[quiet(500), command.clone(), quiet(1500)].concat()), []);
            assert!(!ears.recording());

            ears.listen();
            let plain = feed(&mut ears, &[quiet(300), command.clone(), quiet(1500)].concat());
            println!("bấm nút: {plain:?}");
            assert!(matches!(&plain[..], [Heard::Command(t)] if !t.is_empty()));

            for gap in [150, 600, 3000] {
                for name in ["wake1", "wake2"] {
                    ears.reset();
                    let all = [quiet(500), wav(&format!("{wavs}/{name}.wav")), quiet(gap), command.clone(), quiet(2000)].concat();
                    let heard = feed(&mut ears, &all);
                    println!("{name}, nghỉ {gap} ms: {heard:?}");
                    assert_eq!(heard.first(), Some(&Heard::Wake));
                    assert!(matches!(&heard[1], Heard::Command(t) if !t.is_empty()));
                    assert_eq!(heard.len(), 2);
                }
            }
            // Gọi rồi im lặng: hết giờ, trả câu rỗng, quay về chờ.
            ears.reset();
            let heard = feed(&mut ears, &[wav(&format!("{wavs}/wake1.wav")), quiet(9000)].concat());
            assert_eq!(heard, [Heard::Wake, Heard::Command(String::new())]);
            assert!(!ears.recording());

            for name in ["other1", "other2"] {
                assert_eq!(feed(&mut ears, &wav(&format!("{wavs}/{name}.wav"))), [], "{name}");
            }
        }
    }
}

#[cfg(windows)]
pub use imp::{pause, setup, start};
#[cfg(all(windows, test))]
pub use imp::{Ears, Heard};

#[cfg(not(windows))]
mod imp {
    use tauri::AppHandle;

    pub fn state(_: &AppHandle) -> String { "off".into() }
    pub fn listen(_: &AppHandle) {}
    pub fn stop(_: &AppHandle) {}
    pub fn mute(_: &AppHandle, _: bool) {}
    pub fn mics() -> Vec<super::Mic> { Vec::new() }
}

/// `off`, `waiting`, `paused`, `listening` hoặc `error:<lý do>`. Thay đổi được báo qua sự kiện `wake-state`.
#[tauri::command]
pub fn wake_state(app: tauri::AppHandle) -> String {
    imp::state(&app)
}

/// Ghi một câu mà không cần "OK Navi" (nút Nói). Kết quả về qua sự kiện `wake-heard`.
#[tauri::command]
pub fn wake_listen(app: tauri::AppHandle) {
    imp::listen(&app);
}

#[tauri::command]
pub fn wake_stop(app: tauri::AppHandle) {
    imp::stop(&app);
}

/// Bỏ qua micro trong lúc navi nói hoặc đang bận, để không tự nghe chính mình.
#[tauri::command]
pub fn wake_mute(app: tauri::AppHandle, muted: bool) {
    imp::mute(&app, muted);
}

#[tauri::command(async)]
pub fn wake_mics() -> Vec<Mic> {
    imp::mics()
}
