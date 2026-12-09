pub mod protocol;
pub mod supervisor;
pub mod worker;

pub use protocol::{DeviceInfo, LoadedModelInfo, WorkerRunConfig};
pub use supervisor::EngineSupervisor;
pub use worker::run_worker;

pub fn backend_for_compute_device(compute_device: &str) -> &'static str {
    match compute_device.trim().to_ascii_lowercase().as_str() {
        "cpu" => "cpu",
        "gpu" => "gpu",
        _ => "auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_compute_device_to_worker_backend() {
        assert_eq!(backend_for_compute_device("cpu"), "cpu");
        assert_eq!(backend_for_compute_device("CPU"), "cpu");
        assert_eq!(backend_for_compute_device("gpu"), "gpu");
        assert_eq!(backend_for_compute_device("auto"), "auto");
    }
}
