//! Bật máy chủ AI (llama-server) cùng NetNavi bằng một script PowerShell, và tắt khi NetNavi thoát.
//! Máy chủ có sẵn do người dùng tự bật thì chỉ dùng nhờ, không tắt.

use std::{path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};

use crate::chat;

/// Nạp model từ ổ cứng chậm có thể mất gần một phút.
const START_LIMIT: Duration = Duration::from_secs(90);

pub struct LocalServer {
    running: Mutex<Option<os::Running>>,
    log: PathBuf,
}

#[derive(PartialEq)]
enum Status { Up, Loading, Down }

async fn status(http: &reqwest::Client, base: &str) -> Status {
    match http.get(format!("{}/models", base.trim_end_matches('/'))).timeout(Duration::from_secs(5)).send().await {
        Ok(r) if r.status().as_u16() == 503 => Status::Loading,
        Ok(_) => Status::Up,
        Err(e) if e.is_connect() => Status::Down,
        Err(_) => Status::Loading,
    }
}

/// Rỗng là không tự bật.
pub fn check_script(script: &str) -> Result<(), String> {
    let path = Path::new(script);
    if script.is_empty() || (path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ps1"))) {
        Ok(())
    } else {
        Err("Không tìm thấy script bật máy chủ AI (file .ps1)".into())
    }
}

impl LocalServer {
    pub fn new(log: PathBuf) -> Self {
        Self { running: Mutex::new(None), log }
    }

    /// Chờ tới khi máy chủ trả lời, bật nó lên nếu chưa có. `on_start` được gọi khi phải chờ.
    pub async fn ensure(&self, http: &reqwest::Client, base: &str, script: &str, on_start: impl Fn()) -> Result<(), String> {
        chat::check_local_url(base)?;
        match status(http, base).await {
            Status::Up => return Ok(()),
            Status::Down if script.is_empty() => return Err(chat::OFFLINE.into()),
            Status::Down => {
                check_script(script)?;
                let port = reqwest::Url::parse(base).ok().and_then(|u| u.port_or_known_default()).ok_or(chat::OFFLINE)?;
                self.start(script, port)?;
            }
            Status::Loading => {}
        }
        on_start();
        let begun = Instant::now();
        while begun.elapsed() < START_LIMIT {
            tokio::time::sleep(Duration::from_millis(300)).await;
            match status(http, base).await {
                Status::Up => return Ok(()),
                Status::Down if !self.alive() => return Err(format!("Máy chủ AI tắt ngay khi bật. Xem nhật ký: {}", self.log.display())),
                _ => {}
            }
        }
        Err(format!("Máy chủ AI chưa sẵn sàng sau {} giây. Xem nhật ký: {}", START_LIMIT.as_secs(), self.log.display()))
    }

    /// Chỉ tắt máy chủ do NetNavi bật.
    pub fn stop(&self) {
        *self.running.lock().unwrap() = None;
    }

    fn alive(&self) -> bool {
        self.running.lock().unwrap().as_mut().is_some_and(os::Running::alive)
    }

    fn start(&self, script: &str, port: u16) -> Result<(), String> {
        let mut running = self.running.lock().unwrap();
        // Hai yêu cầu cùng lúc chỉ bật một máy chủ.
        if !running.as_mut().is_some_and(os::Running::alive) {
            *running = Some(os::Running::start(script, port, &self.log).map_err(|e| format!("Không bật được máy chủ AI: {e}"))?);
        }
        Ok(())
    }
}

#[cfg(windows)]
mod os {
    use std::{ffi::c_void, fs::File, io, mem::size_of, os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::CommandExt}, path::Path, process::{Child, Command, Stdio}, ptr::null};

    use windows_sys::Win32::System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
        Threading::CREATE_NO_WINDOW,
    };

    pub struct Running {
        child: Child,
        /// Đóng handle này thì Windows tắt cả script lẫn llama-server. Windows tự đóng nó khi NetNavi thoát, kể cả khi bị lỗi.
        _job: OwnedHandle,
    }

    impl Running {
        pub fn start(script: &str, port: u16, log: &Path) -> io::Result<Self> {
            let job = job()?;
            let log = File::create(log)?;
            let mut child = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, "-Port", &port.to_string()])
                .stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()?;
            if unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } == 0 {
                let error = io::Error::last_os_error();
                let _ = child.kill();
                return Err(error);
            }
            Ok(Self { child, _job: job })
        }

        pub fn alive(&mut self) -> bool {
            matches!(self.child.try_wait(), Ok(None))
        }
    }

    fn job() -> io::Result<OwnedHandle> {
        unsafe {
            let raw = CreateJobObjectW(null(), null());
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = OwnedHandle::from_raw_handle(raw);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            if SetInformationJobObject(raw, JobObjectExtendedLimitInformation, (&raw const info).cast::<c_void>(), size) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }
    }
}

#[cfg(not(windows))]
mod os {
    use std::{io, path::Path};

    pub struct Running;

    impl Running {
        pub fn start(_: &str, _: u16, _: &Path) -> io::Result<Self> {
            Err(io::Error::new(io::ErrorKind::Unsupported, "chỉ hỗ trợ Windows"))
        }

        pub fn alive(&mut self) -> bool {
            false
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{fs, net::{TcpListener, TcpStream}};

    /// Máy chủ giả chạy trong tiến trình cháu, giống llama-server chạy dưới script.
    const FAKE: &str = r#"param([int]$Port, [switch]$Inner)
if (-not $Inner) { & powershell -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath -Port $Port -Inner; exit }
$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, $Port); $l.Start()
while ($true) {
  $c = $l.AcceptTcpClient(); $s = $c.GetStream(); [void]$s.Read((New-Object byte[] 4096), 0, 4096)
  $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"); $s.Write($b, 0, $b.Length); $c.Close()
}"#;

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn run(body: &str, port: u16) -> (LocalServer, Result<(), String>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("co dau cach.ps1");
        fs::write(&script, body).unwrap();
        let server = LocalServer::new(dir.path().join("server.log"));
        let result = tauri::async_runtime::block_on(server.ensure(&reqwest::Client::new(), &format!("http://127.0.0.1:{port}/v1"), script.to_str().unwrap(), || {}));
        (server, result, dir)
    }

    #[test]
    fn starts_and_stops_whole_tree() {
        let port = free_port();
        let (server, result, _dir) = run(FAKE, port);
        assert_eq!(result, Ok(()));
        server.stop();
        let begun = Instant::now();
        while TcpStream::connect(("127.0.0.1", port)).is_ok() {
            assert!(begun.elapsed() < Duration::from_secs(5), "máy chủ vẫn còn sống");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn reports_script_that_dies() {
        let (_, result, _dir) = run("param([int]$Port) throw 'thieu model'", free_port());
        assert!(result.unwrap_err().contains("server.log"));
    }

    #[test]
    fn checks_script_path() {
        assert!(check_script("").is_ok());
        assert!(check_script(r"C:\khong\co.ps1").is_err());
        assert!(check_script(r"C:\Windows\System32\cmd.exe").is_err());
    }
}
