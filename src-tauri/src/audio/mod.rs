pub mod capture;
pub mod chunking;
pub mod feedback;
pub mod vad;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::fs;
use std::path::Path;

pub use capture::{list_audio_devices, AudioCapture, CaptureMode, CaptureResult};
pub use chunking::{join_transcripts, split_long_audio};
pub use feedback::{play_chime, play_chime_blocking, play_wav_file, OutputMuteGuard};
pub use vad::{VadEngine, VadOutput};

pub fn save_wav_16k(path: &Path, samples: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        writer.write_sample(clamped).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())
}

pub fn load_wav_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let raw: Vec<f32> = match spec.sample_format {
        SampleFormat::Int => reader
            .samples::<i16>()
            .filter_map(Result::ok)
            .map(|s| s as f32 / i16::MAX as f32)
            .collect(),
        SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
    };
    let mono = if spec.channels > 1 {
        let ch = spec.channels as usize;
        raw.chunks(ch)
            .map(|f| f.iter().sum::<f32>() / ch as f32)
            .collect()
    } else {
        raw
    };
    Ok(capture::resample_to_16k(&mono, spec.sample_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_preserves_samples_and_length() {
        let dir = std::env::temp_dir().join(format!("voca-wav-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip.wav");
        let input: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();

        save_wav_16k(&path, &input).unwrap();
        let decoded = load_wav_16k(&path).unwrap();
        assert_eq!(decoded.len(), input.len());
        let max_err = input
            .iter()
            .zip(decoded.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_err < 0.001);

        let _ = fs::remove_dir_all(&dir);
    }
}
