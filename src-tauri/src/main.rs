#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        if std::env::var_os("VK_LOADER_LAYERS_DISABLE").is_none()
            && std::env::var_os("VOCA_KEEP_VULKAN_LAYERS").is_none()
        {
            std::env::set_var("VK_LOADER_LAYERS_DISABLE", "~implicit~");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if std::env::var_os("GGML_METAL_NO_RESIDENCY").is_none() {
            std::env::set_var("GGML_METAL_NO_RESIDENCY", "1");
        }
    }

    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--voca-worker")) {
        let cpu_only = std::env::args_os()
            .skip(2)
            .any(|arg| arg == std::ffi::OsStr::new("--cpu-only"));
        let code = voca_lib::engine::run_worker(cpu_only);
        std::process::exit(code);
    }

    voca_lib::run()
}
