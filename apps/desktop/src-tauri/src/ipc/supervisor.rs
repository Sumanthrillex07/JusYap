//! Python AI engine sidecar supervisor using line-delimited JSON over stdio.
//!
//! No local HTTP server is used. On Windows, the sidecar is spawned with
//! `CREATE_NO_WINDOW` (0x08000000) so stdin/stdout pipes stay open with no
//! flashing console window.

use super::{EventEnvelope, RequestEnvelope, ResponseEnvelope, IPC_PROTOCOL_VERSION};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub type EventCallback = Arc<dyn Fn(EventEnvelope) + Send + Sync>;
pub type StateCallback = Arc<dyn Fn(EngineLifecycleState) + Send + Sync>;
pub type LogCallback = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineLifecycleState {
    Stopped,
    Starting,
    Ready,
    Crashed,
    ShuttingDown,
}

#[derive(Debug, Error)]
pub enum SupervisorError {
    #[error("Engine sidecar is not running")]
    NotRunning,
    #[error("Failed to spawn engine sidecar: {0}")]
    SpawnFailed(String),
    #[error("IPC write failed: {0}")]
    Io(String),
    #[error("IPC request '{0}' timed out after {1:?}")]
    Timeout(String, Duration),
    #[error("IPC response channel closed unexpectedly")]
    Disconnected,
    #[error("Engine returned error [{code}]: {message}")]
    Remote { code: String, message: String },
}

#[derive(Debug, Clone)]
pub enum SidecarLaunch {
    /// Packaged binary built by PyInstaller (preferred in production).
    Binary(PathBuf),
    /// Direct Python module fallback used in local development when binary is absent.
    PythonModule { python_exe: String, engine_dir: PathBuf },
}

struct SharedState {
    state: EngineLifecycleState,
    stdin: Option<ChildStdin>,
    child: Option<Child>,
    pending: HashMap<String, Sender<ResponseEnvelope>>,
    launch_mode: String,
    last_error: Option<String>,
    recent_stderr: VecDeque<String>,
}

pub struct EngineSupervisor {
    inner: Arc<Mutex<SharedState>>,
    next_id: AtomicU64,
    shutting_down: Arc<AtomicBool>,
    event_cb: Mutex<Option<EventCallback>>,
    state_cb: Mutex<Option<StateCallback>>,
    log_cb: Mutex<Option<LogCallback>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SupervisorStatus {
    pub state: EngineLifecycleState,
    pub launch_mode: String,
    pub last_error: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn plain_sidecar_filename() -> &'static str {
    if cfg!(windows) {
        "jusyap-engine.exe"
    } else {
        "jusyap-engine"
    }
}

/// Resolve the sidecar executable bundled by Tauri (stripped target triple in installed
/// bundles, e.g. `jusyap-engine.exe`), or fall back to `python -m jusyap_engine` in
/// local source checkouts.
pub fn resolve_sidecar_launch(resource_dir: Option<&Path>) -> SidecarLaunch {
    let plain_name = plain_sidecar_filename();
    let triple_name = sidecar_filename();

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            for candidate in [
                dir.join(plain_name),
                dir.join(&triple_name),
                dir.join("binaries").join(plain_name),
                dir.join("binaries").join(&triple_name),
            ] {
                if candidate.is_file() {
                    return SidecarLaunch::Binary(candidate);
                }
            }
        }
    }

    if let Some(res_dir) = resource_dir {
        for candidate in [
            res_dir.join(plain_name),
            res_dir.join(&triple_name),
            res_dir.join("binaries").join(plain_name),
            res_dir.join("binaries").join(&triple_name),
        ] {
            if candidate.is_file() {
                return SidecarLaunch::Binary(candidate);
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dev_bin = manifest_dir.join("binaries").join(&triple_name);
    if dev_bin.is_file() {
        return SidecarLaunch::Binary(dev_bin);
    }

    let engine_dir = manifest_dir
        .join("..")
        .join("..")
        .join("..")
        .join("services")
        .join("ai-engine");

    SidecarLaunch::PythonModule {
        python_exe: std::env::var("JUSYAP_PYTHON").unwrap_or_else(|_| {
            if cfg!(windows) {
                "python".to_string()
            } else {
                "python3".to_string()
            }
        }),
        engine_dir,
    }
}

pub fn sidecar_filename() -> String {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "jusyap-engine-x86_64-pc-windows-msvc.exe".to_string()
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "jusyap-engine-aarch64-apple-darwin".to_string()
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64")
    )))]
    {
        "jusyap-engine".to_string()
    }
}

#[derive(Debug, PartialEq)]
pub enum ParsedLine {
    Response(ResponseEnvelope),
    Event(EventEnvelope),
}

impl PartialEq for ResponseEnvelope {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.ok == other.ok && self.protocol_version == other.protocol_version
    }
}

impl PartialEq for EventEnvelope {
    fn eq(&self, other: &Self) -> bool {
        self.event == other.event && self.operation_id == other.operation_id
    }
}

/// Parse one stdout NDJSON line into either a `ResponseEnvelope` or `EventEnvelope`.
pub fn parse_ipc_line(line: &str) -> Result<ParsedLine, serde_json::Error> {
    let raw: Value = serde_json::from_str(line)?;
    match raw.get("kind").and_then(|v| v.as_str()) {
        Some("response") => Ok(ParsedLine::Response(serde_json::from_value(raw)?)),
        Some("event") => Ok(ParsedLine::Event(serde_json::from_value(raw)?)),
        _ => Err(serde::de::Error::custom("unknown or missing IPC message kind")),
    }
}

impl EngineSupervisor {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(SharedState {
                state: EngineLifecycleState::Stopped,
                stdin: None,
                child: None,
                pending: HashMap::new(),
                launch_mode: "none".to_string(),
                last_error: None,
                recent_stderr: VecDeque::new(),
            })),
            next_id: AtomicU64::new(1),
            shutting_down: Arc::new(AtomicBool::new(false)),
            event_cb: Mutex::new(None),
            state_cb: Mutex::new(None),
            log_cb: Mutex::new(None),
        }
    }

    pub fn set_event_callback(&self, cb: EventCallback) {
        if let Ok(mut guard) = self.event_cb.lock() {
            *guard = Some(cb);
        }
    }

    pub fn set_state_callback(&self, cb: StateCallback) {
        if let Ok(mut guard) = self.state_cb.lock() {
            *guard = Some(cb);
        }
    }

    pub fn set_log_callback(&self, cb: LogCallback) {
        if let Ok(mut guard) = self.log_cb.lock() {
            *guard = Some(cb);
        }
    }

    fn set_state(&self, new_state: EngineLifecycleState, last_error: Option<String>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.state = new_state;
            guard.last_error = last_error;
        }
        if let Ok(cb_guard) = self.state_cb.lock() {
            if let Some(cb) = cb_guard.as_ref() {
                cb(new_state);
            }
        }
    }

    pub fn status(&self) -> SupervisorStatus {
        let guard = self.inner.lock().expect("supervisor mutex poisoned");
        SupervisorStatus {
            state: guard.state,
            launch_mode: guard.launch_mode.clone(),
            last_error: guard.last_error.clone(),
        }
    }

    pub fn start(&self, launch: SidecarLaunch) -> Result<(), SupervisorError> {
        self.shutting_down.store(false, Ordering::SeqCst);
        self.set_state(EngineLifecycleState::Starting, None);

        let (mut cmd, mode_label) = match launch {
            SidecarLaunch::Binary(path) => {
                let label = format!("sidecar:{}", path.file_name().unwrap_or_default().to_string_lossy());
                (Command::new(path), label)
            }
            SidecarLaunch::PythonModule { python_exe, engine_dir } => {
                let mut c = Command::new(&python_exe);
                c.args(["-m", "jusyap_engine"]);
                c.env("PYTHONPATH", &engine_dir);
                c.env("PYTHONUNBUFFERED", "1");
                (c, format!("python:{python_exe}"))
            }
        };

        cmd.env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        {
            let mut guard = self.inner.lock().expect("supervisor mutex poisoned");
            guard.launch_mode = mode_label.clone();
            guard.recent_stderr.clear();
            guard.last_error = None;
        }

        let mut child = cmd.spawn().map_err(|e| {
            let msg = format!("{mode_label}: {e}");
            self.set_state(EngineLifecycleState::Crashed, Some(msg.clone()));
            SupervisorError::SpawnFailed(msg)
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| SupervisorError::SpawnFailed("missing child stdin".to_string()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| SupervisorError::SpawnFailed("missing child stdout".to_string()))?;
        let stderr = child.stderr.take();

        {
            let mut guard = self.inner.lock().expect("supervisor mutex poisoned");
            guard.stdin = Some(stdin);
            guard.child = Some(child);
            guard.launch_mode = mode_label;
            guard.last_error = None;
        }

        // Reader thread for stderr diagnostics (never mixed into stdout IPC).
        if let Some(err_stream) = stderr {
            let inner_err_ref = Arc::clone(&self.inner);
            let log_cb = self.log_cb.lock().ok().and_then(|g| g.clone());
            thread::Builder::new()
                .name("jusyap-engine-stderr".to_string())
                .spawn(move || {
                    let reader = BufReader::new(err_stream);
                    for line in reader.lines().map_while(Result::ok) {
                        eprintln!("[engine stderr] {line}");
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            if let Some(cb) = log_cb.as_ref() {
                                cb(trimmed);
                            }
                            if let Ok(mut guard) = inner_err_ref.lock() {
                                if guard.recent_stderr.len() >= 5 {
                                    guard.recent_stderr.pop_front();
                                }
                                let snippet: String = trimmed.chars().take(240).collect();
                                guard.recent_stderr.push_back(snippet);
                            }
                        }
                    }
                })
                .ok();
        }

        // Reader thread for stdout NDJSON IPC protocol messages.
        let inner_ref = Arc::clone(&self.inner);
        let shutting_down_ref = Arc::clone(&self.shutting_down);
        let event_cb = self.event_cb.lock().ok().and_then(|g| g.clone());
        let state_cb = self.state_cb.lock().ok().and_then(|g| g.clone());

        thread::Builder::new()
            .name("jusyap-engine-stdout".to_string())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    match parse_ipc_line(trimmed) {
                        Ok(ParsedLine::Response(resp)) => {
                            let sender = inner_ref
                                .lock()
                                .ok()
                                .and_then(|mut g| g.pending.remove(&resp.id));
                            if let Some(tx) = sender {
                                let _ = tx.send(resp);
                            }
                        }
                        Ok(ParsedLine::Event(ev)) => {
                            if let Some(cb) = event_cb.as_ref() {
                                cb(ev);
                            }
                        }
                        Err(err) => {
                            eprintln!("[ipc] Failed to parse engine line: {err}");
                        }
                    }
                }

                // EOF reached: clean shutdown vs unexpected crash.
                let new_state = if shutting_down_ref.load(Ordering::SeqCst) {
                    EngineLifecycleState::Stopped
                } else {
                    EngineLifecycleState::Crashed
                };
                if let Ok(mut guard) = inner_ref.lock() {
                    guard.stdin = None;
                    guard.pending.clear();
                    guard.state = new_state;
                    if new_state == EngineLifecycleState::Crashed {
                        let detail = guard.recent_stderr.back().cloned();
                        guard.last_error = Some(match detail {
                            Some(last) => format!(
                                "Engine process exited unexpectedly ({last}). In-memory audio cannot be recovered."
                            ),
                            None => "Engine process exited unexpectedly. In-memory audio cannot be recovered."
                                .to_string(),
                        });
                    }
                }
                if let Some(cb) = state_cb.as_ref() {
                    cb(new_state);
                }
            })
            .map_err(|e| SupervisorError::SpawnFailed(e.to_string()))?;

        // Run handshake & health verification.
        let mut init_params = BTreeMap::new();
        init_params.insert("client_version".to_string(), Value::String(env!("CARGO_PKG_VERSION").to_string()));
        init_params.insert("platform".to_string(), Value::String(std::env::consts::OS.to_string()));
        init_params.insert("arch".to_string(), Value::String(std::env::consts::ARCH.to_string()));

        self.request("engine.init", init_params, Duration::from_secs(10))?;
        self.set_state(EngineLifecycleState::Ready, None);
        Ok(())
    }

    pub fn request(
        &self,
        method: &str,
        params: BTreeMap<String, Value>,
        timeout: Duration,
    ) -> Result<BTreeMap<String, Value>, SupervisorError> {
        let req_id = format!("req-{}", self.next_id.fetch_add(1, Ordering::Relaxed));
        let envelope = RequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION.to_string(),
            kind: "request".to_string(),
            id: req_id.clone(),
            method: method.to_string(),
            params,
            timeout_ms: Some(timeout.as_millis() as u64),
            timestamp_ms: now_ms(),
        };

        let mut encoded = serde_json::to_string(&envelope)
            .map_err(|e| SupervisorError::Io(e.to_string()))?;
        encoded.push('\n');

        let (tx, rx) = mpsc::channel();
        {
            let mut guard = self.inner.lock().expect("supervisor mutex poisoned");
            guard.pending.insert(req_id.clone(), tx);
            if let Some(stdin) = guard.stdin.as_mut() {
                if let Err(err) = stdin.write_all(encoded.as_bytes()).and_then(|_| stdin.flush()) {
                    guard.pending.remove(&req_id);
                    return Err(SupervisorError::Io(err.to_string()));
                }
            } else {
                guard.pending.remove(&req_id);
                return Err(SupervisorError::NotRunning);
            }
        }

        let resp = match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.pending.remove(&req_id);
                }
                return Err(SupervisorError::Timeout(method.to_string(), timeout));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(SupervisorError::Disconnected),
        };

        if resp.ok {
            Ok(resp.result.unwrap_or_default())
        } else if let Some(err) = resp.error {
            Err(SupervisorError::Remote {
                code: format!("{:?}", err.code),
                message: err.message,
            })
        } else {
            Err(SupervisorError::Remote {
                code: "INTERNAL_ERROR".to_string(),
                message: "Engine returned ok=false without error object".to_string(),
            })
        }
    }

    pub fn health(&self) -> Result<BTreeMap<String, Value>, SupervisorError> {
        self.request("engine.health", BTreeMap::new(), Duration::from_secs(5))
    }

    pub fn cancel_operation(&self, operation_id: &str) -> Result<BTreeMap<String, Value>, SupervisorError> {
        let mut params = BTreeMap::new();
        params.insert("operation_id".to_string(), Value::String(operation_id.to_string()));
        self.request("operation.cancel", params, Duration::from_secs(5))
    }

    pub fn shutdown(&self) {
        let has_process = self
            .inner
            .lock()
            .map(|g| g.child.is_some() || g.stdin.is_some())
            .unwrap_or(false);
        if !has_process {
            return;
        }

        self.shutting_down.store(true, Ordering::SeqCst);
        self.set_state(EngineLifecycleState::ShuttingDown, None);

        // Best-effort graceful RPC shutdown with a short cap so closing never freezes the UI.
        let _ = self.request("engine.shutdown", BTreeMap::new(), Duration::from_millis(400));

        let child_opt = {
            let mut guard = self.inner.lock().expect("supervisor mutex poisoned");
            guard.stdin = None;
            guard.pending.clear();
            guard.child.take()
        };

        if let Some(mut child) = child_opt {
            let pid = child.id();
            let deadline = std::time::Instant::now() + Duration::from_millis(400);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if std::time::Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(25));
                    }
                    _ => {
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            // PyInstaller --onefile spawns a parent bootloader + inner Python child;
                            // kill the whole process tree so no inner `jusyap-engine.exe` stays orphaned.
                            let _ = Command::new("taskkill")
                                .args(["/T", "/F", "/PID", &pid.to_string()])
                                .creation_flags(CREATE_NO_WINDOW)
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status();
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }

        self.set_state(EngineLifecycleState::Stopped, None);
    }

    pub fn restart(&self, launch: SidecarLaunch) -> Result<(), SupervisorError> {
        self.shutdown();
        self.start(launch)
    }
}

impl Default for EngineSupervisor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_response_envelope() {
        let raw = r#"{"protocol_version":"1.0.0","kind":"response","id":"req-1","ok":true,"result":{"status":"ready"},"timestamp_ms":10}"#;
        let parsed = parse_ipc_line(raw).expect("valid response");
        match parsed {
            ParsedLine::Response(r) => {
                assert_eq!(r.id, "req-1");
                assert!(r.ok);
            }
            _ => panic!("expected response"),
        }
    }

    #[test]
    fn parses_event_envelope() {
        let raw = r#"{"protocol_version":"1.0.0","kind":"event","event":"engine.ready","payload":{},"timestamp_ms":10}"#;
        let parsed = parse_ipc_line(raw).expect("valid event");
        match parsed {
            ParsedLine::Event(e) => assert_eq!(e.event, "engine.ready"),
            _ => panic!("expected event"),
        }
    }

    #[test]
    fn rejects_unknown_kind() {
        let raw = r#"{"protocol_version":"1.0.0","kind":"mystery","timestamp_ms":10}"#;
        assert!(parse_ipc_line(raw).is_err());
    }

    #[test]
    fn plain_sidecar_filename_matches_platform() {
        if cfg!(windows) {
            assert_eq!(plain_sidecar_filename(), "jusyap-engine.exe");
        } else {
            assert_eq!(plain_sidecar_filename(), "jusyap-engine");
        }
    }

    #[test]
    fn resolve_sidecar_finds_plain_name_in_resource_dir() {
        let unique = std::env::temp_dir().join(format!(
            "jusyap-supervisor-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(&unique).expect("create temp dir");
        let fake_bin = unique.join(plain_sidecar_filename());
        std::fs::write(&fake_bin, b"").expect("write fake sidecar");

        let resolved = resolve_sidecar_launch(Some(&unique));
        let _ = std::fs::remove_dir_all(&unique);

        match resolved {
            SidecarLaunch::Binary(path) => {
                assert_eq!(
                    path.file_name().and_then(|n| n.to_str()),
                    Some(plain_sidecar_filename())
                );
            }
            other => panic!("expected Binary launch, got {other:?}"),
        }
    }
}
