use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc;
use std::thread;

use transcribe_cpp::{
    devices, init_backends_default, init_backends_with, Backend, BackendMask, CommitPolicy, Error,
    Feature, Itn, Model, ModelOptions, Pnc, Role, RunExtension, RunOptions, Session,
    SessionOptions, StreamOptions, Task, WhisperRunOptions,
};

use super::protocol::{
    read_frame, write_frame, DeviceInfo, LoadedModelInfo, WorkerRequest, WorkerResponse,
    WorkerRunConfig,
};

struct FdWriter {
    fd: i32,
}

impl Write for FdWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        #[cfg(windows)]
        {
            extern "C" {
                fn _write(fd: i32, buf: *const std::ffi::c_void, count: u32) -> i32;
            }
            let chunk = buf.len().min(i32::MAX as usize) as u32;
            let n = unsafe { _write(self.fd, buf.as_ptr().cast(), chunk) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(n as usize)
        }
        #[cfg(unix)]
        {
            extern "C" {
                fn write(fd: i32, buf: *const std::ffi::c_void, count: usize) -> isize;
            }
            let n = unsafe { write(self.fd, buf.as_ptr().cast(), buf.len()) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(n as usize)
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn redirect_stdout_for_ipc() -> FdWriter {
    #[cfg(windows)]
    {
        extern "C" {
            fn _dup(fd: i32) -> i32;
            fn _dup2(fd1: i32, fd2: i32) -> i32;
        }
        unsafe {
            let ipc_fd = _dup(1);
            if ipc_fd >= 0 {
                let _ = _dup2(2, 1);
                return FdWriter { fd: ipc_fd };
            }
        }
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn dup(fd: i32) -> i32;
            fn dup2(fd1: i32, fd2: i32) -> i32;
        }
        unsafe {
            let ipc_fd = dup(1);
            if ipc_fd >= 0 {
                let _ = dup2(2, 1);
                return FdWriter { fd: ipc_fd };
            }
        }
    }
    FdWriter { fd: 1 }
}

struct LoadedSlot {
    path: String,
    model: Model,
    session: Session,
    info: LoadedModelInfo,
}

fn parse_backend(name: &str, cpu_only: bool) -> Backend {
    if cpu_only {
        return Backend::Cpu;
    }
    match name.trim().to_ascii_lowercase().as_str() {
        "cpu" => Backend::Cpu,
        "vulkan" | "gpu" => Backend::Auto,
        "metal" => Backend::Metal,
        "cuda" => Backend::Cuda,
        "rocm" => Backend::Rocm,
        _ => Backend::Auto,
    }
}

fn map_error(err: Error) -> WorkerResponse {
    match err {
        Error::Backend(msg) | Error::OutOfMemory(msg) => WorkerResponse::BackendError(msg),
        other => WorkerResponse::Error(other.to_string()),
    }
}

fn to_engine_language_code(canonical: &str, supported_languages: &[String]) -> String {
    let norm = crate::catalog::canonicalize_language_code(canonical);
    if norm == "zh-TW" {
        return "zh".to_string();
    }
    if !supported_languages.is_empty()
        && supported_languages
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&norm))
    {
        return norm;
    }
    match norm.as_str() {
        "nb" => "no".to_string(),
        "fil" => "tl".to_string(),
        "jv" => "jw".to_string(),
        _ => norm,
    }
}

fn resolve_language_for_model(
    requested: Option<&str>,
    preferred_languages: &[String],
    supports_language_detect: bool,
    supported_languages: &[String],
) -> Option<String> {
    if let Some(lang) = requested {
        let normalized = lang.trim();
        if !normalized.is_empty() && !normalized.eq_ignore_ascii_case("auto") {
            let canon = crate::catalog::canonicalize_language_code(normalized);
            if !canon.is_empty() {
                return Some(to_engine_language_code(&canon, supported_languages));
            }
        }
    }

    if supports_language_detect {
        return None;
    }

    for pref in preferred_languages {
        let trimmed = pref.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            continue;
        }
        let pref_canon = crate::catalog::canonicalize_language_code(trimmed);
        if pref_canon.is_empty() {
            continue;
        }
        if supported_languages.is_empty()
            || supported_languages
                .iter()
                .any(|s| crate::catalog::canonicalize_language_code(s) == pref_canon)
        {
            return Some(to_engine_language_code(&pref_canon, supported_languages));
        }
    }

    if supported_languages.is_empty()
        || supported_languages
            .iter()
            .any(|s| crate::catalog::canonicalize_language_code(s) == "en")
    {
        Some("en".to_string())
    } else {
        supported_languages
            .first()
            .map(|s| to_engine_language_code(s, supported_languages))
            .or_else(|| Some("en".to_string()))
    }
}

fn build_whisper_initial_prompt(base_prompt: &str, custom_words: &[String]) -> Option<String> {
    let base = base_prompt.trim();
    let mut vocab: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for raw in custom_words {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_lowercase();
        if seen.contains(&lower) {
            continue;
        }
        seen.push(lower);
        vocab.push(trimmed.to_string());
        if vocab.len() >= 40 {
            break;
        }
    }

    match (base.is_empty(), vocab.is_empty()) {
        (true, true) => None,
        (false, true) => Some(base.to_string()),
        (true, false) => Some(vocab.join(", ")),
        (false, false) => {
            let joined = vocab.join(", ");
            if base.ends_with('.')
                || base.ends_with('!')
                || base.ends_with('?')
                || base.ends_with(',')
            {
                Some(format!("{base} {joined}"))
            } else {
                Some(format!("{base}. {joined}"))
            }
        }
    }
}

fn build_run_options(model: &Model, cfg: &WorkerRunConfig) -> RunOptions {
    let caps = model.capabilities().ok();
    let arch = model.arch();

    let mut opts = RunOptions::default();
    let can_translate = caps.as_ref().map(|c| c.supports_translate).unwrap_or(false);
    opts.task = if cfg.translate && can_translate {
        Task::Translate
    } else {
        Task::Transcribe
    };

    let supports_detect = caps
        .as_ref()
        .map(|c| c.supports_language_detect)
        .unwrap_or(true);
    let supported_langs: &[String] = caps.as_ref().map(|c| c.languages.as_slice()).unwrap_or(&[]);

    opts.language = resolve_language_for_model(
        cfg.language.as_deref(),
        &cfg.preferred_languages,
        supports_detect,
        supported_langs,
    );

    if model.supports(Feature::Pnc) {
        opts.pnc = if cfg.smart_punctuation {
            Pnc::On
        } else {
            Pnc::Off
        };
    }

    if model.supports(Feature::Itn) {
        opts.itn = if cfg.itn { Itn::On } else { Itn::Off };
    }

    if arch == "whisper" {
        let mut wopts = WhisperRunOptions::default();
        if model.supports(Feature::InitialPrompt) {
            wopts.initial_prompt =
                build_whisper_initial_prompt(&cfg.initial_prompt, &cfg.custom_words);
        }
        wopts.temperature = Some(cfg.temperature);
        opts.family = Some(RunExtension::Whisper(wopts));
    } else {
        if !cfg.custom_words.is_empty() && model.supports(Feature::Vocabulary) {
            opts.vocabulary = cfg.custom_words.clone();
        }
        if !cfg.initial_prompt.trim().is_empty() && model.supports(Feature::ContextPrompt) {
            opts.prompt = Some(cfg.initial_prompt.trim().to_string());
        }
    }

    opts
}

pub fn run_worker(cpu_only: bool) -> i32 {
    let mut ipc_out = redirect_stdout_for_ipc();

    let init_res = if cpu_only {
        init_backends_with(None::<&Path>, BackendMask::for_backend(Backend::Cpu))
    } else {
        init_backends_default()
    };
    let backend_init_err = init_res.err().map(|e| e.to_string());

    let (tx, rx) = mpsc::sync_channel::<(WorkerRequest, Vec<f32>)>(8);
    let _ = thread::Builder::new()
        .name("voca-worker-stdin".to_string())
        .spawn(move || {
            let mut stdin = io::stdin().lock();
            loop {
                match read_frame::<WorkerRequest, _>(&mut stdin) {
                    Ok(Some(item)) => {
                        if tx.send(item).is_err() {
                            std::process::exit(0);
                        }
                    }
                    Ok(None) => {
                        std::process::exit(0);
                    }
                    Err(err) => {
                        eprintln!("voca-worker stdin protocol error: {err}");
                        std::process::exit(2);
                    }
                }
            }
        });

    let mut loaded: Option<LoadedSlot> = None;

    while let Ok((req, pcm)) = rx.recv() {
        let resp = match req {
            WorkerRequest::Hello { list_devices } => {
                if let Some(ref err) = backend_init_err {
                    WorkerResponse::BackendError(err.clone())
                } else {
                    let list = if list_devices {
                        devices()
                            .into_iter()
                            .map(|d| DeviceInfo {
                                name: d.name,
                                description: d.description,
                                kind: d.kind,
                                memory_total: d.memory_total,
                                memory_free: d.memory_free,
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    WorkerResponse::Hello { devices: list }
                }
            }
            WorkerRequest::Load {
                path,
                backend,
                device,
                n_threads,
            } => {
                if let Some(ref err) = backend_init_err {
                    WorkerResponse::BackendError(err.clone())
                } else {
                    // Drop any active model/session first so two models never sit in VRAM together.
                    loaded = None;

                    let req_backend = parse_backend(&backend, cpu_only);
                    let chosen_device = device.and_then(|wanted| {
                        devices()
                            .into_iter()
                            .find(|d| d.name == wanted || d.description == wanted)
                    });
                    let load_opts = ModelOptions {
                        backend: req_backend,
                        device: chosen_device,
                        no_mmap: false,
                        metadata_only: false,
                    };

                    match Model::load_with(&path, &load_opts) {
                        Err(e) => map_error(e),
                        Ok(model) => {
                            if !model.roles().contains(Role::Asr) {
                                WorkerResponse::Error(format!(
                                    "Model at '{path}' does not provide an ASR role"
                                ))
                            } else {
                                let sess_opts = SessionOptions {
                                    n_threads: n_threads.max(0),
                                    ..Default::default()
                                };
                                match model.session_with(&sess_opts) {
                                    Err(e) => map_error(e),
                                    Ok(session) => {
                                        let caps = model.capabilities().ok();
                                        let device_name = model
                                            .device()
                                            .map(|d| d.description)
                                            .unwrap_or_else(|_| model.backend());
                                        let info = LoadedModelInfo {
                                            arch: model.arch(),
                                            variant: model.variant(),
                                            backend: model.backend(),
                                            device_name,
                                            supports_streaming: caps
                                                .as_ref()
                                                .map(|c| c.supports_streaming)
                                                .unwrap_or(false),
                                            supports_translate: caps
                                                .as_ref()
                                                .map(|c| c.supports_translate)
                                                .unwrap_or(false),
                                            supports_language_detect: caps
                                                .as_ref()
                                                .map(|c| c.supports_language_detect)
                                                .unwrap_or(false),
                                        };
                                        loaded = Some(LoadedSlot {
                                            path,
                                            model,
                                            session,
                                            info: info.clone(),
                                        });
                                        WorkerResponse::Loaded { info }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            WorkerRequest::Run { options } => {
                let Some(slot) = loaded.as_mut() else {
                    if write_frame(
                        &mut ipc_out,
                        &WorkerResponse::Error("No model loaded in worker".to_string()),
                        &[],
                    )
                    .is_err()
                    {
                        break;
                    }
                    continue;
                };
                let run_opts = build_run_options(&slot.model, &options);
                match slot.session.run(&pcm, &run_opts) {
                    Ok(transcript) => WorkerResponse::Transcript {
                        text: transcript.text,
                        language: transcript.language,
                    },
                    Err(Error::Aborted { partial, .. })
                    | Err(Error::OutputTruncated { partial, .. })
                    | Err(Error::OutputRepetition { partial, .. }) => {
                        if let Some(p) = partial {
                            WorkerResponse::Transcript {
                                text: p.text,
                                language: p.language,
                            }
                        } else {
                            WorkerResponse::Transcript {
                                text: String::new(),
                                language: None,
                            }
                        }
                    }
                    Err(e) => map_error(e),
                }
            }
            WorkerRequest::StreamBegin {
                run,
                chunk_latency_ms: _,
            } => {
                let Some(slot) = loaded.as_mut() else {
                    let _ = write_frame(
                        &mut ipc_out,
                        &WorkerResponse::Error("No model loaded in worker".to_string()),
                        &[],
                    );
                    continue;
                };

                if !slot.info.supports_streaming {
                    let _ = write_frame(
                        &mut ipc_out,
                        &WorkerResponse::Error(format!(
                            "Model '{}' ({}) does not support streaming",
                            slot.path, slot.info.arch
                        )),
                        &[],
                    );
                    continue;
                }

                let run_opts = build_run_options(&slot.model, &run);
                let stream_opts = StreamOptions {
                    commit_policy: CommitPolicy::Auto,
                    stable_prefix_agreement_n: 0,
                    family: None,
                };

                match slot.session.stream(&run_opts, &stream_opts) {
                    Err(e) => map_error(e),
                    Ok(mut stream) => {
                        if write_frame(&mut ipc_out, &WorkerResponse::Ok, &[]).is_err() {
                            break;
                        }

                        while let Ok((sreq, spcm)) = rx.recv() {
                            let sresp = match sreq {
                                WorkerRequest::Feed => match stream.feed(&spcm) {
                                    Ok(_) => {
                                        let txt = stream.text();
                                        WorkerResponse::Fed {
                                            committed: txt.committed,
                                            tentative: txt.tentative,
                                        }
                                    }
                                    Err(e) => {
                                        let mapped = map_error(e);
                                        let _ = write_frame(&mut ipc_out, &mapped, &[]);
                                        break;
                                    }
                                },
                                WorkerRequest::Finalize => {
                                    let out = match stream.finalize() {
                                        Ok(_) => {
                                            let txt = stream.text();
                                            let snap = stream.snapshot();
                                            let text = if !snap.text.trim().is_empty() {
                                                snap.text
                                            } else {
                                                txt.display()
                                            };
                                            WorkerResponse::Finalized {
                                                text,
                                                language: snap.language,
                                            }
                                        }
                                        Err(e) => map_error(e),
                                    };
                                    let _ = write_frame(&mut ipc_out, &out, &[]);
                                    break;
                                }
                                WorkerRequest::StreamReset => {
                                    stream.reset();
                                    let _ = write_frame(&mut ipc_out, &WorkerResponse::Ok, &[]);
                                    break;
                                }
                                _ => {
                                    stream.reset();
                                    let _ = write_frame(
                                        &mut ipc_out,
                                        &WorkerResponse::Error(
                                            "Unexpected request during active stream".to_string(),
                                        ),
                                        &[],
                                    );
                                    break;
                                }
                            };

                            if write_frame(&mut ipc_out, &sresp, &[]).is_err() {
                                return 0;
                            }
                        }
                        continue;
                    }
                }
            }
            WorkerRequest::Feed | WorkerRequest::Finalize => {
                WorkerResponse::Error("No active stream in worker".to_string())
            }
            WorkerRequest::StreamReset => WorkerResponse::Ok,
        };

        if write_frame(&mut ipc_out, &resp, &[]).is_err() {
            break;
        }
    }

    0
}

#[cfg(test)]
mod tests {
    use super::{
        build_whisper_initial_prompt, resolve_language_for_model, to_engine_language_code,
    };

    #[test]
    fn maps_canonical_codes_to_transcribe_cpp_codes() {
        assert_eq!(to_engine_language_code("zh-TW", &[]), "zh");
        assert_eq!(to_engine_language_code("nb", &[]), "no");
        assert_eq!(to_engine_language_code("fil", &[]), "tl");
        assert_eq!(to_engine_language_code("jv", &[]), "jw");
        assert_eq!(to_engine_language_code("en-US", &[]), "en");

        let qwen_langs = vec!["en".to_string(), "nb".to_string(), "fil".to_string()];
        assert_eq!(to_engine_language_code("nb", &qwen_langs), "nb");
        assert_eq!(to_engine_language_code("fil", &qwen_langs), "fil");

        let whisper_langs = vec![
            "en".to_string(),
            "no".to_string(),
            "tl".to_string(),
            "jw".to_string(),
        ];
        assert_eq!(to_engine_language_code("nb", &whisper_langs), "no");
        assert_eq!(to_engine_language_code("fil", &whisper_langs), "tl");
        assert_eq!(to_engine_language_code("jv", &whisper_langs), "jw");
    }

    #[test]
    fn resolves_language_fallback_for_models_without_auto_detect() {
        let ar_en = vec!["ar".to_string(), "en".to_string()];

        // Models with auto-detection leave language unset when requested is auto/None
        assert_eq!(
            resolve_language_for_model(None, &["ar".to_string()], true, &ar_en),
            None
        );

        // Explicit language overrides auto or fallback behavior
        assert_eq!(
            resolve_language_for_model(Some("de-DE"), &["ar".to_string()], false, &ar_en),
            Some("de".to_string())
        );

        // Models without auto-detection pick first matching preferred language
        assert_eq!(
            resolve_language_for_model(None, &["ar".to_string()], false, &ar_en),
            Some("ar".to_string())
        );
        assert_eq!(
            resolve_language_for_model(
                Some("auto"),
                &["fr".to_string(), "ar".to_string()],
                false,
                &ar_en
            ),
            Some("ar".to_string())
        );

        // Falls back to "en" when none of preferred_languages are supported
        assert_eq!(
            resolve_language_for_model(None, &["fr".to_string(), "de".to_string()], false, &ar_en),
            Some("en".to_string())
        );
    }

    #[test]
    fn builds_whisper_initial_prompt_capped_at_40_terms() {
        let words: Vec<String> = (1..=50).map(|i| format!("Term{i}")).collect();
        let prompt = build_whisper_initial_prompt("Tech meeting notes", &words).unwrap();
        assert!(prompt.starts_with("Tech meeting notes. Term1, Term2"));
        assert!(prompt.contains("Term40"));
        assert!(!prompt.contains("Term41"));

        assert_eq!(build_whisper_initial_prompt("   ", &[]), None);
        assert_eq!(
            build_whisper_initial_prompt("", &["Voca".to_string(), "voca".to_string()]),
            Some("Voca".to_string())
        );
    }
}
