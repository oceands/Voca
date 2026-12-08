use crate::audio::vad::FRAME_SIZE;

const SAMPLE_RATE: usize = 16_000;
const MIN_CHUNK_SAMPLES: usize = 5 * SAMPLE_RATE;
const TARGET_CHUNK_SAMPLES: usize = 30 * SAMPLE_RATE;
const MAX_CHUNK_SAMPLES: usize = 40 * SAMPLE_RATE;

/// Splits recordings longer than 40 s at the longest low-probability pause near every ~30 s mark
/// (clamped strictly to `[5 s, 40 s]`).
pub fn split_long_audio(
    samples_16k: &[f32],
    frame_probs: &[f32],
    threshold: f32,
) -> Vec<Vec<f32>> {
    if samples_16k.is_empty() {
        return Vec::new();
    }
    if samples_16k.len() <= MAX_CHUNK_SAMPLES {
        return vec![samples_16k.to_vec()];
    }

    let mut chunks = Vec::new();
    let mut start = 0usize;

    while start < samples_16k.len() {
        let remaining = samples_16k.len() - start;
        if remaining <= MAX_CHUNK_SAMPLES {
            chunks.push(samples_16k[start..].to_vec());
            break;
        }

        let min_end = (start + MIN_CHUNK_SAMPLES).min(samples_16k.len());
        let max_end = (start + MAX_CHUNK_SAMPLES).min(samples_16k.len());
        let target_end = (start + TARGET_CHUNK_SAMPLES).clamp(min_end, max_end);

        // Search around 20s..38s first, then fall back to the full 5s..40s window
        let preferred_min = (start + 20 * SAMPLE_RATE).clamp(min_end, max_end);
        let cut = find_best_pause_split(frame_probs, preferred_min, max_end, target_end, threshold)
            .or_else(|| find_best_pause_split(frame_probs, min_end, max_end, target_end, threshold))
            .unwrap_or(target_end)
            .clamp(min_end, max_end);

        chunks.push(samples_16k[start..cut].to_vec());
        start = cut;
    }

    chunks
}

fn find_best_pause_split(
    frame_probs: &[f32],
    min_sample: usize,
    max_sample: usize,
    target_sample: usize,
    threshold: f32,
) -> Option<usize> {
    if frame_probs.is_empty() {
        return None;
    }
    let min_frame = (min_sample / FRAME_SIZE).min(frame_probs.len().saturating_sub(1));
    let max_frame = (max_sample / FRAME_SIZE).min(frame_probs.len().saturating_sub(1));
    if min_frame >= max_frame {
        return None;
    }

    let target_frame = target_sample / FRAME_SIZE;
    let mut best_span: Option<(usize, usize)> = None;
    let mut best_score: i64 = i64::MIN;

    let mut idx = min_frame;
    while idx <= max_frame {
        if frame_probs[idx] < threshold {
            let run_start = idx;
            while idx <= max_frame && frame_probs[idx] < threshold {
                idx += 1;
            }
            let run_end = idx - 1;
            let run_len = (run_end - run_start + 1) as i64;
            let mid = (run_start + run_end) / 2;
            let dist_penalty = (mid as i64 - target_frame as i64).abs() / 32;
            let score = run_len * 10 - dist_penalty;
            if score > best_score {
                best_score = score;
                best_span = Some((run_start, run_end));
            }
        } else {
            idx += 1;
        }
    }

    best_span.map(|(s, e)| (((s + e) / 2) * FRAME_SIZE).clamp(min_sample, max_sample))
}

fn is_no_space_script(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3040..=0x309F // Hiragana
            | 0x30A0..=0x30FF // Katakana
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0x3400..=0x4DBF // CJK Extension A
            | 0xF900..=0xFAFF // CJK Compatibility Ideographs
            | 0x0E00..=0x0E7F // Thai
            | 0x0E80..=0x0EFF // Lao
            | 0x1780..=0x17FF // Khmer
    )
}

/// Joins chunk transcripts with script-aware spacing (omits spaces between CJK/Thai/Lao/Khmer).
pub fn join_transcripts(parts: &[String]) -> String {
    let mut out = String::new();
    for raw in parts {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        if out.is_empty() {
            out.push_str(part);
            continue;
        }

        let prev_char = out.chars().next_back();
        let next_char = part.chars().next();
        let omit_space = match (prev_char, next_char) {
            (Some(a), Some(b)) => is_no_space_script(a) && is_no_space_script(b),
            _ => false,
        };
        if !omit_space {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_short_clips_single_chunk_and_splits_long_at_pause() {
        let short = vec![0.1_f32; 25 * SAMPLE_RATE];
        assert_eq!(split_long_audio(&short, &[], 0.45).len(), 1);

        // 75 seconds audio with a clear silence pause around 32s (frame 1000..1040)
        let total_samples = 75 * SAMPLE_RATE;
        let long = vec![0.2_f32; total_samples];
        let num_frames = total_samples / FRAME_SIZE;
        let mut probs = vec![0.9_f32; num_frames];
        for f in 980..1030 {
            probs[f] = 0.05;
        }

        let chunks = split_long_audio(&long, &probs, 0.45);
        assert!(chunks.len() >= 2);
        // First chunk should land near pause midpoint ~1005 * 512 samples
        let cut0_secs = chunks[0].len() as f32 / SAMPLE_RATE as f32;
        assert!((28.0..=36.0).contains(&cut0_secs));
        assert!(chunks.iter().all(|c| c.len() <= MAX_CHUNK_SAMPLES));
    }

    #[test]
    fn joins_cjk_without_spaces_and_latin_with_spaces() {
        let cjk = vec!["今天天气很好".to_string(), "我们去散步吧".to_string()];
        assert_eq!(join_transcripts(&cjk), "今天天气很好我们去散步吧");

        let en = vec!["Hello world.".to_string(), "How are you?".to_string()];
        assert_eq!(join_transcripts(&en), "Hello world. How are you?");
    }
}
