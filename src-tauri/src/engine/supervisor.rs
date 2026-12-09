use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use super::protocol::{
    read_frame, write_frame, DeviceInfo, LoadedModelInfo, WorkerRequest, WorkerResponse,
    WorkerRunConfig,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
fn terminate_pid_out_of_band(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    if pid == 0 {
        return;
    }
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
}

#[cfg(unix)]
fn terminate_pid_out_of_band(pid: u32) {
    if pid == 0 || pid > i32::MAX as u32 {
        return;
    }
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe {
        let _ = kill(pid as i32, 9);
    }
}

const LOAD_TIMEOUT: Duration = Duration::from_secs(180);
const SHORT_TIMEOUT: Duration = Duration::from_secs(30);
const STDERR_TAIL_LINES: usize = 64;

fn format_with_stderr_tail(base_err: String, tail_lock: &Arc<Mutex<VecDeque<String>>>) -> String {
    let tail: Vec<String> = tail_lock
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .cloned()
        .collect();
    if tail.is_empty() {
        return base_err;
    }
    format!(
        "{base_err}\n--- worker stderr (last {} lines) ---\n{}",
        tail.len(),
        tail.join("\n")
    )
}

pub fn compute_run_timeout(audio_samples_16k: usize, is_cpu: bool) -> Duration {
    let audio_secs = (audio_samples_16k as f64 / 16_000.0).ceil() as u64;
    if is_cpu {
        Duration::from_secs(300 + 20 * audio_secs)
    } else {
        Duration::from_secs(60 + 10 * audio_secs)
    }
}

struct WorkerProcess {
    pid: u32,
    active_pid: Arc<AtomicU32>,
    child: Child,
    stdin: Option<ChildStdin>,
    resp_rx: mpsc::Receiver<Result<WorkerResponse, String>>,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
    cpu_only: bool,
    loaded_key: Option<(String, String)>,
    loaded_info: Option<LoadedModelInfo>,
}

impl WorkerProcess {
    fn spawn(cpu_only: bool, active_pid: Arc<AtomicU32>) -> Result<Self, String> {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to locate Voca executable for worker: {e}"))?;

        let mut cmd = Command::new(exe);
        cmd.arg("--voca-worker");
        if cpu_only {
            cmd.arg("--cpu-only");
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn transcription worker: {e}"))?;
        let pid = child.id();
        active_pid.store(pid, Ordering::SeqCst);

        let Some(stdin) = child.stdin.take() else {
            let _ = active_pid.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
            let _ = child.kill();
            let _ = child.wait();
            return Err("Worker stdin pipe missing".to_string());
        };
        let Some(mut stdout) = child.stdout.take() else {
            let _ = active_pid.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
            drop(stdin);
            let _ = child.kill();
            let _ = child.wait();
            return Err("Worker stdout pipe missing".to_string());
        };
        let Some(stderr) = child.stderr.take() else {
            let _ = active_pid.compare_exchange(pid, 0, Ordering::SeqCst, Ordering::SeqCst);
            drop(stdin);
            drop(stdout);
            let _ = child.kill();
            let _ = child.wait();
            return Err("Worker stderr pipe missing".to_string());
        };

        let stderr_tail = Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_TAIL_LINES)));
        let stderr_tail_writer = Arc::clone(&stderr_tail);
        let _ = thread::Builder::new()
            .name("voca-worker-stderr".to_string())
            .spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines() {
                    match line {
                        Ok(text) => {
                            let trimmed = text.trim();
                            if !trimmed.is_empty() {
                                log::warn!("[worker] {trimmed}");
                                let mut buf = stderr_tail_writer
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner);
                                if buf.len() >= STDERR_TAIL_LINES {
                                    buf.pop_front();
                                }
                                buf.push_back(trimmed.to_string());
                            }
                        }
                        Err(_) => break,
                    }
                }
            });

        let (resp_tx, resp_rx) = mpsc::channel::<Result<WorkerResponse, String>>();
        let _ = thread::Builder::new()
            .name("voca-worker-reader".to_string())
            .spawn(move || loop {
                match read_frame::<WorkerResponse, _>(&mut stdout) {
                    Ok(Some((msg, _pcm))) => {
                        if resp_tx.send(Ok(msg)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => {
                        let _ = resp_tx.send(Err("Worker process exited unexpectedly".to_string()));
                        break;
                    }
                    Err(e) => {
                        let _ = resp_tx.send(Err(e));
                        break;
                    }
                }
            });

        Ok(Self {
            pid,
            active_pid,
            child,
            stdin: Some(stdin),
            resp_rx,
            stderr_tail,
            cpu_only,
            loaded_key: None,
            loaded_info: None,
        })
    }

    fn exchange(
        &mut self,
        req: &WorkerRequest,
        pcm: &[f32],
        timeout: Duration,
    ) -> Result<WorkerResponse, String> {
        let stdin = self.stdin.as_mut().ok_or_else(|| {
            format_with_stderr_tail("Worker stdin closed".to_string(), &self.stderr_tail)
        })?;
        if let Err(err) = write_frame(stdin, req, pcm) {
            return Err(format_with_stderr_tail(err, &self.stderr_tail));
        }
        match self.resp_rx.recv_timeout(timeout) {
            Ok(Ok(resp)) => Ok(resp),
            Ok(Err(e)) => Err(format_with_stderr_tail(e, &self.stderr_tail)),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(format_with_stderr_tail(
                format!("Worker timed out after {}s", timeout.as_secs()),
                &self.stderr_tail,
            )),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(format_with_stderr_tail(
                "Worker pipe disconnected".to_string(),
                &self.stderr_tail,
            )),
        }
    }

    fn kill(self) {
        drop(self);
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self
            .active_pid
            .compare_exchange(self.pid, 0, Ordering::SeqCst, Ordering::SeqCst);
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct EngineSupervisor {
    inner: Arc<Mutex<Option<WorkerProcess>>>,
    active_pid: Arc<AtomicU32>,
    gpu_disabled: Arc<AtomicBool>,
    cancel_gen: Arc<AtomicU64>,
}

impl Default for EngineSupervisor {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineSupervisor {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
            active_pid: Arc::new(AtomicU32::new(0)),
            gpu_disabled: Arc::new(AtomicBool::new(false)),
            cancel_gen: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(|w| w.loaded_key.as_ref())
            .is_some()
    }

    pub fn loaded_model_path(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(|w| w.loaded_key.as_ref().map(|k| k.0.clone()))
    }

    pub fn current_cancel_gen(&self) -> u64 {
        self.cancel_gen.load(Ordering::SeqCst)
    }

    pub fn cancel_active(&self) {
        self.cancel_gen.fetch_add(1, Ordering::SeqCst);
        let pid = self.active_pid.swap(0, Ordering::SeqCst);
        if pid != 0 {
            log::info!("Terminating active worker pid={pid} out-of-band");
            terminate_pid_out_of_band(pid);
        }
        if let Ok(mut guard) = self.inner.try_lock() {
            if let Some(proc) = guard.take() {
                proc.kill();
            }
        }
    }

    pub fn unload(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(proc) = guard.take() {
            proc.kill();
        }
    }

    fn effective_cpu_only(&self, requested_backend: &str) -> bool {
        requested_backend.eq_ignore_ascii_case("cpu") || self.gpu_disabled.load(Ordering::SeqCst)
    }

    fn ensure_worker_and_model(
        guard: &mut Option<WorkerProcess>,
        active_pid: &Arc<AtomicU32>,
        model_path: &Path,
        backend: &str,
        n_threads: i32,
        cpu_only: bool,
    ) -> Result<LoadedModelInfo, (String, bool)> {
        let path_str = model_path.to_string_lossy().to_string();
        let effective_backend = if cpu_only {
            "cpu".to_string()
        } else {
            backend.to_string()
        };

        let needs_spawn = guard
            .as_ref()
            .map(|w| w.cpu_only != cpu_only)
            .unwrap_or(true);
        if needs_spawn {
            if let Some(old) = guard.take() {
                old.kill();
            }
            let proc =
                WorkerProcess::spawn(cpu_only, Arc::clone(active_pid)).map_err(|e| (e, false))?;
            *guard = Some(proc);
        }

        let proc = guard.as_mut().unwrap();
        let wanted_key = (path_str.clone(), effective_backend.clone());
        if proc.loaded_key.as_ref() == Some(&wanted_key) {
            if let Some(ref info) = proc.loaded_info {
                return Ok(info.clone());
            }
        }

        let req = WorkerRequest::Load {
            path: path_str,
            backend: effective_backend,
            device: None,
            n_threads,
        };

        match proc.exchange(&req, &[], LOAD_TIMEOUT) {
            Ok(WorkerResponse::Loaded { info }) => {
                proc.loaded_key = Some(wanted_key);
                proc.loaded_info = Some(info.clone());
                Ok(info)
            }
            Ok(WorkerResponse::BackendError(msg)) => Err((msg, true)),
            Ok(WorkerResponse::Error(msg)) => Err((msg, false)),
            Ok(_) => Err(("Unexpected Load response from worker".to_string(), false)),
            Err(e) => Err((e, true)),
        }
    }

    pub fn probe_devices(&self) -> Result<Vec<DeviceInfo>, String> {
        let cpu_only = self.gpu_disabled.load(Ordering::SeqCst);
        let temp_pid = Arc::new(AtomicU32::new(0));
        let mut proc = WorkerProcess::spawn(cpu_only, temp_pid)?;
        let result = match proc.exchange(
            &WorkerRequest::Hello { list_devices: true },
            &[],
            SHORT_TIMEOUT,
        ) {
            Ok(WorkerResponse::Hello { devices }) => Ok(devices),
            Ok(WorkerResponse::BackendError(err)) | Ok(WorkerResponse::Error(err)) => Err(err),
            Ok(_) => Err("Unexpected Hello response from worker".to_string()),
            Err(e) => Err(e),
        };
        proc.kill();
        result
    }

    pub fn ensure_loaded(
        &self,
        model_path: &Path,
        backend: &str,
        n_threads: i32,
    ) -> Result<LoadedModelInfo, String> {
        let gen_start = self.current_cancel_gen();
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if self.current_cancel_gen() != gen_start {
            return Err("Dictation cancelled".to_string());
        }
        let cpu_only = self.effective_cpu_only(backend);

        match Self::ensure_worker_and_model(
            &mut guard,
            &self.active_pid,
            model_path,
            backend,
            n_threads,
            cpu_only,
        ) {
            Ok(info) => Ok(info),
            Err((err, backend_fault)) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                if self.current_cancel_gen() != gen_start {
                    return Err("Dictation cancelled".to_string());
                }
                if backend_fault && !cpu_only {
                    log::warn!("GPU model load fault ({err}); disabling GPU for session and falling back to CPU");
                    self.gpu_disabled.store(true, Ordering::SeqCst);
                    Self::ensure_worker_and_model(
                        &mut guard,
                        &self.active_pid,
                        model_path,
                        "cpu",
                        n_threads,
                        true,
                    )
                    .map_err(|(e2, _)| {
                        if let Some(dead) = guard.take() {
                            dead.kill();
                        }
                        if self.current_cancel_gen() != gen_start {
                            "Dictation cancelled".to_string()
                        } else {
                            e2
                        }
                    })
                } else {
                    Err(err)
                }
            }
        }
    }

    pub fn run_transcribe(
        &self,
        model_path: &Path,
        backend: &str,
        n_threads: i32,
        samples_16k: &[f32],
        options: WorkerRunConfig,
    ) -> Result<(String, Option<String>), String> {
        let gen_start = self.current_cancel_gen();
        let cpu_only = self.effective_cpu_only(backend);

        match self.run_once(
            model_path,
            backend,
            n_threads,
            samples_16k,
            &options,
            cpu_only,
            gen_start,
        ) {
            Ok(res) => Ok(res),
            Err((err, backend_fault)) => {
                if self.current_cancel_gen() != gen_start {
                    return Err("Dictation cancelled".to_string());
                }
                if backend_fault && !cpu_only {
                    log::warn!("GPU inference fault ({err}); retrying transparently on CPU worker");
                    self.gpu_disabled.store(true, Ordering::SeqCst);
                    self.run_once(
                        model_path,
                        "cpu",
                        n_threads,
                        samples_16k,
                        &options,
                        true,
                        gen_start,
                    )
                    .map_err(|(e2, _)| e2)
                } else {
                    Err(err)
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_once(
        &self,
        model_path: &Path,
        backend: &str,
        n_threads: i32,
        samples_16k: &[f32],
        options: &WorkerRunConfig,
        cpu_only: bool,
        gen_start: u64,
    ) -> Result<(String, Option<String>), (String, bool)> {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if self.current_cancel_gen() != gen_start {
            return Err(("Dictation cancelled".to_string(), false));
        }

        let info = Self::ensure_worker_and_model(
            &mut guard,
            &self.active_pid,
            model_path,
            backend,
            n_threads,
            cpu_only,
        )
        .inspect_err(|_| {
            if let Some(dead) = guard.take() {
                dead.kill();
            }
        })?;

        let is_cpu = cpu_only || info.backend.eq_ignore_ascii_case("cpu");
        let timeout = compute_run_timeout(samples_16k.len(), is_cpu);
        let req = WorkerRequest::Run {
            options: options.clone(),
        };

        let proc = guard.as_mut().unwrap();
        match proc.exchange(&req, samples_16k, timeout) {
            Ok(WorkerResponse::Transcript { text, language }) => Ok((text, language)),
            Ok(WorkerResponse::BackendError(msg)) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err((msg, true))
            }
            Ok(WorkerResponse::Error(msg)) => Err((msg, false)),
            Ok(_) => Err(("Unexpected Run response from worker".to_string(), false)),
            Err(e) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err((e, true))
            }
        }
    }

    pub fn stream_begin(
        &self,
        model_path: &Path,
        backend: &str,
        n_threads: i32,
        run: WorkerRunConfig,
        chunk_latency_ms: i32,
    ) -> Result<bool, String> {
        let gen_start = self.current_cancel_gen();
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if self.current_cancel_gen() != gen_start {
            return Err("Dictation cancelled".to_string());
        }
        let cpu_only = self.effective_cpu_only(backend);
        let info = Self::ensure_worker_and_model(
            &mut guard,
            &self.active_pid,
            model_path,
            backend,
            n_threads,
            cpu_only,
        )
        .map_err(|(e, fault)| {
            if let Some(dead) = guard.take() {
                dead.kill();
            }
            if self.current_cancel_gen() != gen_start {
                return "Dictation cancelled".to_string();
            }
            if fault && !cpu_only {
                self.gpu_disabled.store(true, Ordering::SeqCst);
            }
            e
        })?;

        if !info.supports_streaming {
            return Ok(false);
        }

        let proc = guard.as_mut().unwrap();
        let req = WorkerRequest::StreamBegin {
            run,
            chunk_latency_ms,
        };
        match proc.exchange(&req, &[], SHORT_TIMEOUT) {
            Ok(WorkerResponse::Ok) => Ok(true),
            Ok(WorkerResponse::BackendError(e)) | Ok(WorkerResponse::Error(e)) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err(e)
            }
            Ok(_) => Err("Unexpected StreamBegin response".to_string()),
            Err(e) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err(e)
            }
        }
    }

    pub fn stream_feed(&self, pcm: &[f32]) -> Result<(String, String), String> {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let proc = guard
            .as_mut()
            .ok_or_else(|| "No active worker for stream feed".to_string())?;
        match proc.exchange(&WorkerRequest::Feed, pcm, SHORT_TIMEOUT) {
            Ok(WorkerResponse::Fed {
                committed,
                tentative,
            }) => Ok((committed, tentative)),
            Ok(WorkerResponse::BackendError(e)) | Ok(WorkerResponse::Error(e)) => Err(e),
            Ok(_) => Err("Unexpected Feed response".to_string()),
            Err(e) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err(e)
            }
        }
    }

    pub fn stream_finalize(&self) -> Result<(String, Option<String>), String> {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let proc = guard
            .as_mut()
            .ok_or_else(|| "No active worker for stream finalize".to_string())?;
        match proc.exchange(&WorkerRequest::Finalize, &[], LOAD_TIMEOUT) {
            Ok(WorkerResponse::Finalized { text, language }) => Ok((text, language)),
            Ok(WorkerResponse::BackendError(e)) | Ok(WorkerResponse::Error(e)) => Err(e),
            Ok(_) => Err("Unexpected Finalize response".to_string()),
            Err(e) => {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
                Err(e)
            }
        }
    }

    pub fn stream_reset(&self) {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(proc) = guard.as_mut() {
            if proc
                .exchange(&WorkerRequest::StreamReset, &[], SHORT_TIMEOUT)
                .is_err()
            {
                if let Some(dead) = guard.take() {
                    dead.kill();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn dynamic_timeouts_scale_with_audio_duration() {
        assert_eq!(compute_run_timeout(0, false), Duration::from_secs(60));
        assert_eq!(
            compute_run_timeout(16_000 * 12, false),
            Duration::from_secs(180)
        );
        assert_eq!(
            compute_run_timeout(16_000 * 12, true),
            Duration::from_secs(540)
        );
    }

    #[test]
    fn cancel_active_does_not_block_when_inner_locked() {
        let sup = Arc::new(EngineSupervisor::new());
        let _guard = sup.inner.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        let sup_clone = Arc::clone(&sup);
        let handle = thread::spawn(move || {
            sup_clone.cancel_active();
            let _ = tx.send(());
        });

        assert!(
            rx.recv_timeout(Duration::from_secs(1)).is_ok(),
            "cancel_active blocked while inner mutex was held"
        );
        assert_eq!(sup.current_cancel_gen(), 1);
        let _ = handle.join();
    }

    #[test]
    fn out_of_band_cancel_terminates_running_pid() {
        let mut cmd = {
            #[cfg(windows)]
            {
                let mut c = Command::new("ping");
                c.args(["-n", "30", "127.0.0.1"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW);
                c
            }
            #[cfg(unix)]
            {
                let mut c = Command::new("sleep");
                c.arg("30").stdout(Stdio::null()).stderr(Stdio::null());
                c
            }
        };

        let mut child = cmd.spawn().expect("spawn sleep child for cancel test");
        let sup = EngineSupervisor::new();
        sup.active_pid.store(child.id(), Ordering::SeqCst);

        let _guard = sup.inner.lock().unwrap();
        sup.cancel_active();
        assert_eq!(sup.active_pid.load(Ordering::SeqCst), 0);

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut exited = false;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                exited = true;
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        if !exited {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert!(
            exited,
            "child process did not terminate promptly on out-of-band cancel"
        );
    }
}
