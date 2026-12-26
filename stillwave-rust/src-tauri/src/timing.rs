//! Word-level lyric alignment (port of timing.py).
//!
//! The CTC Viterbi decoder (`match_onsets` / `match_spans`) is a complete Rust
//! port of the Python implementation. Acoustic inference uses an ONNX wav2vec2
//! model; when no ONNX runtime/model is available, `align` leaves the lines as
//! they are and reports why, so lyrics still work without word timings.

use once_cell::sync::Lazy;
use regex::Regex;
use std::path::Path;
use std::sync::Mutex;

/// Model vocabulary: index 0 is the CTC blank, 4 is the word separator.
pub const VOCAB: &str = "____|ETAONISHRDLUMWCFGYPBVK'XJQZ";
pub const MODEL_SHA256: &str = "cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3";
pub const MODEL_URL: &str =
    "https://huggingface.co/Xenova/wav2vec2-base-960h/resolve/main/onnx/model_quantized.onnx";

static ALIGN_LOCK: Mutex<()> = Mutex::new(());

pub fn vocab_index(c: char) -> Option<usize> {
    VOCAB.chars().position(|v| v == c)
}

/// Build CTC label sequence: each word character is followed by a blank and
/// words are separated by [4, 0]. Returns labels and word start offsets.
pub fn build_labels(words: &[String]) -> (Vec<usize>, Vec<usize>) {
    let mut labels = vec![0usize];
    let mut starts = Vec::new();
    for word in words {
        if !starts.is_empty() {
            labels.push(4);
            labels.push(0);
        }
        starts.push(labels.len());
        for c in word.chars() {
            labels.push(vocab_index(c).unwrap_or(0));
            labels.push(0);
        }
    }
    (labels, starts)
}

/// Viterbi path through the CTC state graph. Returns the state index for every
/// audio frame, or None when no finite path exists.
pub fn viterbi(scores: &[Vec<f32>], labels: &[usize]) -> Option<Vec<usize>> {
    let n = labels.len();
    if n < 2 || scores.is_empty() {
        return None;
    }
    let mut skip = vec![false; n];
    for i in 2..n {
        skip[i] = labels[i] != 0 && labels[i] != labels[i - 2];
    }
    let mut state = vec![f32::NEG_INFINITY; n];
    state[0] = 0.0;
    let mut history: Vec<Vec<u8>> = Vec::with_capacity(scores.len());
    for frame in scores {
        let mut moves = vec![0u8; n];
        let prev = state.clone();
        for j in 0..n {
            let m0 = prev[j];
            let m1 = if j >= 1 { prev[j - 1] } else { f32::NEG_INFINITY };
            let m2 = if j >= 2 && skip[j] { prev[j - 2] } else { f32::NEG_INFINITY };
            let (best, idx) = if m0 >= m1 && m0 >= m2 {
                (m0, 0u8)
            } else if m1 >= m2 {
                (m1, 1u8)
            } else {
                (m2, 2u8)
            };
            moves[j] = idx;
            let s = frame.get(labels[j]).copied().unwrap_or(f32::NEG_INFINITY);
            state[j] = best + s;
        }
        history.push(moves);
    }
    let tail_a = state[n - 2];
    let tail_b = state[n - 1];
    let mut j = if tail_a >= tail_b { n - 2 } else { n - 1 };
    if !state[j].is_finite() {
        return None;
    }
    let mut path = Vec::with_capacity(history.len());
    for moves in history.iter().rev() {
        path.push(j);
        j -= moves[j] as usize;
    }
    path.reverse();
    Some(path)
}

fn lower_bound(path: &[usize], target: usize) -> usize {
    path.partition_point(|&v| v < target)
}

/// Start frame (in 20 ms model frames) of each word.
pub fn match_onsets(scores: &[Vec<f32>], words: &[String]) -> Vec<usize> {
    match_spans(scores, words).into_iter().map(|(s, _)| s).collect()
}

/// Start and end frame of each word.
pub fn match_spans(scores: &[Vec<f32>], words: &[String]) -> Vec<(usize, usize)> {
    let (labels, starts) = build_labels(words);
    let Some(path) = viterbi(scores, &labels) else {
        return Vec::new();
    };
    starts
        .iter()
        .zip(words)
        .map(|(&start, w)| {
            let end_state = start + 2 * w.chars().count() - 1;
            (lower_bound(&path, start), lower_bound(&path, end_state))
        })
        .collect()
}

static NON_AZ: Lazy<Regex> = Lazy::new(|| Regex::new("[^A-Z']").unwrap());

/// Clean a display word into the model's alphabet; None if nothing remains.
pub fn clean_word(part: &str) -> Option<String> {
    let upper = part.replace('\u{2019}', "'").to_uppercase();
    let cleaned = NON_AZ.replace_all(&upper, "");
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.into_owned())
    }
}

/// Decode audio to 16 kHz mono f32 samples. Uses ffmpeg when available, or the
/// bundled decoder for raw float streams passed in.
pub fn decode_audio(file: &Path) -> Result<Vec<f32>, String> {
    let ffmpeg = std::env::var("STILLWAVE_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_string());
    let output = std::process::Command::new(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(file)
        .args(["-ac", "1", "-ar", "16000", "-f", "f32le", "-"])
        .output()
        .map_err(|e| format!("ffmpeg unavailable: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "ffmpeg failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let raw = output.stdout;
    let mut audio = Vec::with_capacity(raw.len() / 4);
    for chunk in raw.chunks_exact(4) {
        audio.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(audio)
}

/// Run the wav2vec2 model on one normalized clip and return per-frame logits.
/// ONNX inference is optional: without it, alignment reports the gap instead of
/// fabricating word timings.
pub fn infer(_samples: &[f32]) -> Result<Vec<Vec<f32>>, String> {
    Err("ONNX acoustic model runtime is not available in this build".to_string())
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// Align `lines` in place, adding `words: [{text, at, end}]` to each line that
/// gets a valid Viterbi path. `progress` is called with a snapshot every 6 lines.
pub fn align<F: FnMut(&[serde_json::Value])>(
    file: &Path,
    lines: &mut [serde_json::Value],
    mut progress: Option<F>,
) -> Result<(), String> {
    let _guard = ALIGN_LOCK.lock().map_err(|_| "alignment lock poisoned".to_string())?;
    let audio = decode_audio(file)?;
    let duration = audio.len() as f64 / 16000.0;
    // Fail early when the acoustic model cannot run at all.
    infer(&[0.0; 1600])?;
    for i in 0..lines.len() {
        let text = lines[i].get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let parts: Vec<String> = text.split_whitespace().map(|s| s.to_string()).collect();
        let words: Vec<String> = parts.iter().filter_map(|p| clean_word(p)).collect();
        if words.is_empty() || words.len() != parts.len() {
            continue;
        }
        let start = lines[i].get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let next = lines
            .get(i + 1)
            .and_then(|l| l.get("at"))
            .and_then(|v| v.as_f64())
            .unwrap_or(duration);
        let end = (start + 12.0).min(next);
        if end - start < 0.4 {
            continue;
        }
        let a = (start * 16000.0) as usize;
        let b = ((end * 16000.0) as usize).min(audio.len());
        if b <= a || b - a < 6400 {
            continue;
        }
        let clip = &audio[a..b];
        let mean = clip.iter().sum::<f32>() as f64 / clip.len() as f64;
        let var = clip.iter().map(|x| (*x as f64 - mean).powi(2)).sum::<f64>() / clip.len() as f64;
        let std = var.sqrt() + 1e-6;
        let norm: Vec<f32> = clip.iter().map(|x| ((*x as f64 - mean) / std) as f32).collect();
        let Ok(scores) = infer(&norm) else { continue };
        let times = match_spans(&scores, &words);
        if times.is_empty() {
            continue;
        }
        let mut timed = Vec::with_capacity(parts.len());
        for (p, (t, last)) in parts.iter().zip(times.iter()) {
            let at = round3(start + *t as f64 * 0.02);
            let end_t = round3(end.min(start + ((*t).max(last + 3)) as f64 * 0.02));
            timed.push(serde_json::json!({"text": p, "at": at, "end": end_t}));
        }
        lines[i]["words"] = serde_json::Value::Array(timed);
        if i % 6 == 0 {
            if let Some(cb) = progress.as_mut() {
                cb(lines);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frame scores where state at `frame` gets a high score for its label.
    fn peaked(labels: &[usize], frames: usize) -> Vec<Vec<f32>> {
        let mut out = Vec::new();
        for f in 0..frames {
            let mut row = vec![-10.0f32; 32];
            let label = labels[(f * labels.len() / frames).min(labels.len() - 1)];
            row[0] = 0.0;
            row[label] = 10.0;
            out.push(row);
        }
        out
    }

    #[test]
    fn vocab_matches_python_table() {
        // Same 32-entry table as Stillwave/timing.py.
        assert_eq!(VOCAB, "____|ETAONISHRDLUMWCFGYPBVK'XJQZ");
        assert_eq!(VOCAB.chars().count(), 32);
        assert_eq!(vocab_index('_'), Some(0));
        assert_eq!(vocab_index('|'), Some(4));
        assert_eq!(vocab_index('E'), Some(5));
        assert_eq!(vocab_index('T'), Some(6));
        assert_eq!(vocab_index('A'), Some(7));
        assert_eq!(vocab_index('W'), Some(18));
        assert_eq!(vocab_index('C'), Some(19));
        assert_eq!(vocab_index('Z'), Some(31));
        assert_eq!(vocab_index(' '), None);
    }

    #[test]
    fn labels_have_blank_and_word_separator() {
        let h = vocab_index('H').unwrap();
        let i = vocab_index('I').unwrap();
        let a = vocab_index('A').unwrap();
        let words = vec!["HI".to_string(), "A".to_string()];
        let (labels, starts) = build_labels(&words);
        // [0] + H,0 + I,0 + [4,0] + A,0
        assert_eq!(labels, vec![0, h, 0, i, 0, 4, 0, a, 0]);
        assert_eq!(starts, vec![1, 7]);
    }

    #[test]
    fn spans_follow_peaked_frames() {
        let words = vec!["HI".to_string(), "A".to_string()];
        let (labels, _) = build_labels(&words);
        let frames = 100;
        let scores = peaked(&labels, frames);
        let spans = match_spans(&scores, &words);
        assert_eq!(spans.len(), 2);
        assert!(spans[0].0 < spans[0].1);
        assert!(spans[0].1 <= spans[1].0);
        assert!(spans[1].0 < spans[1].1);
        assert!(spans[1].1 <= frames);
        let onsets = match_onsets(&scores, &words);
        assert_eq!(onsets, spans.iter().map(|s| s.0).collect::<Vec<_>>());
    }

    #[test]
    fn repeated_characters_need_a_blank() {
        let l = vocab_index('L').unwrap();
        let words = vec!["LL".to_string()];
        let (labels, _) = build_labels(&words);
        // [0, L, 0, L, 0] -> the second L may only be reached via the blank (state 2).
        assert_eq!(labels, vec![0, l, 0, l, 0]);
        let mut scores = vec![vec![0.0f32; 32]; 4];
        scores[0][0] = 20.0;
        scores[1][l] = 20.0;
        scores[2][0] = 20.0;
        scores[3][l] = 20.0;
        let spans = match_spans(&scores, &words);
        assert_eq!(spans, vec![(1, 4)]);
    }

    #[test]
    fn impossible_path_returns_empty() {
        let words = vec!["AB".to_string()];
        let scores = vec![vec![f32::NEG_INFINITY; 32]; 2];
        assert!(match_spans(&scores, &words).is_empty());
        assert!(match_spans(&[], &words).is_empty());
    }

    #[test]
    fn clean_word_strips_punctuation_and_normalizes_apostrophes() {
        assert_eq!(clean_word("don\u{2019}t!").unwrap(), "DON'T");
        assert_eq!(clean_word("???"), None);
        assert_eq!(clean_word("Rock,").unwrap(), "ROCK");
    }
}
