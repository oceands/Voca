use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::catalog::resolve_model_entry_path;
use crate::engine::{
    backend_for_compute_device, DeviceInfo, EngineSupervisor, LoadedModelInfo, WorkerRunConfig,
};

pub struct TranscriptionManager {
    supervisor: EngineSupervisor,
    active_model_id: Mutex<Option<String>>,
}

impl Default for TranscriptionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TranscriptionManager {
    pub fn new() -> Self {
        Self {
            supervisor: EngineSupervisor::new(),
            active_model_id: Mutex::new(None),
        }
    }

    pub fn is_any_loaded(&self) -> bool {
        self.supervisor.is_loaded()
    }

    #[allow(dead_code)]
    pub fn loaded_model_id(&self) -> Option<String> {
        if !self.is_any_loaded() {
            return None;
        }
        self.active_model_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn unload_all(&self) -> Option<String> {
        let prev = self
            .active_model_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.supervisor.unload();
        prev
    }

    pub fn unload_if_loaded(&self, model_id: &str) -> bool {
        let is_target = self
            .active_model_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref()
            == Some(model_id);
        if is_target {
            self.unload_all();
            return true;
        }
        false
    }

    pub fn cancel_active(&self) {
        self.supervisor.cancel_active();
    }

    pub fn probe_devices(&self) -> Result<Vec<DeviceInfo>, String> {
        self.supervisor.probe_devices()
    }

    #[allow(dead_code)]
    pub fn ensure_loaded(
        &self,
        model_id: &str,
        models_dir: &Path,
        compute_device: &str,
        n_threads: i32,
    ) -> Result<LoadedModelInfo, String> {
        let model_path = resolve_model_entry_path(models_dir, model_id).ok_or_else(|| {
            format!(
                "Model weights missing in {}. Please re-download '{model_id}' in Models.",
                models_dir.display()
            )
        })?;
        let backend = backend_for_compute_device(compute_device);
        let info = self
            .supervisor
            .ensure_loaded(&model_path, backend, n_threads)?;
        let mut guard = self
            .active_model_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(model_id.to_string());
        Ok(info)
    }

    pub fn transcribe_batch(
        &self,
        model_id: &str,
        models_dir: &Path,
        compute_device: &str,
        n_threads: i32,
        samples_16k: &[f32],
        run_cfg: WorkerRunConfig,
    ) -> Result<(String, Option<String>), String> {
        let model_path = resolve_model_entry_path(models_dir, model_id).ok_or_else(|| {
            format!(
                "Model weights missing in {}. Please re-download '{model_id}' in Models.",
                models_dir.display()
            )
        })?;
        let backend = backend_for_compute_device(compute_device);
        let res = self.supervisor.run_transcribe(
            &model_path,
            backend,
            n_threads,
            samples_16k,
            run_cfg,
        )?;
        let mut guard = self
            .active_model_id
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(model_id.to_string());
        Ok(res)
    }

    pub fn begin_stream(
        &self,
        model_id: &str,
        models_dir: &Path,
        compute_device: &str,
        n_threads: i32,
        run_cfg: WorkerRunConfig,
        chunk_latency_ms: i32,
    ) -> Result<bool, String> {
        let model_path = resolve_model_entry_path(models_dir, model_id).ok_or_else(|| {
            format!(
                "Model weights missing in {}. Please re-download '{model_id}' in Models.",
                models_dir.display()
            )
        })?;
        let backend = backend_for_compute_device(compute_device);
        let started = self.supervisor.stream_begin(
            &model_path,
            backend,
            n_threads,
            run_cfg,
            chunk_latency_ms,
        )?;
        if started {
            let mut guard = self
                .active_model_id
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = Some(model_id.to_string());
        }
        Ok(started)
    }

    pub fn feed_stream(&self, pcm_16k: &[f32]) -> Result<(String, String), String> {
        self.supervisor.stream_feed(pcm_16k)
    }

    pub fn finalize_stream(&self) -> Result<(String, Option<String>), String> {
        self.supervisor.stream_finalize()
    }

    pub fn reset_stream(&self) {
        self.supervisor.stream_reset();
    }
}
