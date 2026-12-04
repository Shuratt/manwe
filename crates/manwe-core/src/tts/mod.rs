//! Local neural TTS (`ONNX Runtime`, MIT) with `Kokoro-82M` (Apache 2.0) and pure-Rust G2P.

pub mod g2p;
#[cfg(feature = "onnx")]
pub mod kokoro_onnx;
pub mod splitter;

use crate::{Language, ManweError, Result};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

/// Raw mono PCM audio buffer produced by a local TTS engine.
#[derive(Debug, Clone)]
pub struct PcmAudio {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

impl PcmAudio {
    pub fn silence(sample_rate: u32, duration_ms: u32) -> Self {
        let count = ((sample_rate as u64 * duration_ms as u64) / 1000) as usize;
        Self {
            sample_rate,
            samples: vec![0.0; count],
        }
    }

    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        (self.samples.len() as u64 * 1000) / self.sample_rate as u64
    }

    pub fn append(&mut self, other: &PcmAudio) {
        self.samples.extend_from_slice(&other.samples);
    }
}

/// Metadata for a built-in Kokoro-82M voice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub language: Language,
}

/// Curated Apache 2.0 voices included with Kokoro-82M.
pub const AVAILABLE_VOICES: &[VoiceInfo] = &[
    VoiceInfo {
        id: "if_sara",
        label: "Sara (Italiano - Femminile)",
        language: Language::Italian,
    },
    VoiceInfo {
        id: "im_nicola",
        label: "Nicola (Italiano - Maschile)",
        language: Language::Italian,
    },
    VoiceInfo {
        id: "af_heart",
        label: "Heart (English US - Female)",
        language: Language::English,
    },
    VoiceInfo {
        id: "am_adam",
        label: "Adam (English US - Male)",
        language: Language::English,
    },
    VoiceInfo {
        id: "bf_emma",
        label: "Emma (English UK - Female)",
        language: Language::English,
    },
];

/// Platform-agnostic trait for local TTS engines (Kokoro-82M today, Qwen3-TTS 0.6B tomorrow).
pub trait LocalTtsEngine: Send + Sync {
    fn sample_rate(&self) -> u32;

    fn synthesize_sentence(
        &self,
        text: &str,
        voice_id: &str,
        lang: Language,
        speed: f32,
        cancel: &AtomicBool,
    ) -> Result<PcmAudio>;
}

/// Synthesizes a full chapter sentence-by-sentence with natural prosodic pauses.
pub fn synthesize_chapter_text(
    engine: &dyn LocalTtsEngine,
    text: &str,
    voice_id: &str,
    lang: Language,
    speed: f32,
    cancel: &AtomicBool,
) -> Result<PcmAudio> {
    let sr = engine.sample_rate();
    let mut out = PcmAudio {
        sample_rate: sr,
        samples: Vec::new(),
    };

    let segments = splitter::split_sentences_with_pauses(text);
    for (sentence, pause_ms) in segments {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        let seg_audio = engine.synthesize_sentence(&sentence, voice_id, lang, speed, cancel)?;
        out.append(&seg_audio);
        if pause_ms > 0 {
            out.append(&PcmAudio::silence(sr, pause_ms));
        }
    }

    Ok(out)
}

/// Deterministic sine-wave mock TTS engine for unit & pipeline tests without ONNX weights.
pub struct MockTtsEngine {
    pub sample_rate: u32,
}

impl Default for MockTtsEngine {
    fn default() -> Self {
        Self {
            sample_rate: 24_000,
        }
    }
}

impl LocalTtsEngine for MockTtsEngine {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn synthesize_sentence(
        &self,
        text: &str,
        _voice_id: &str,
        _lang: Language,
        speed: f32,
        cancel: &AtomicBool,
    ) -> Result<PcmAudio> {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        let words = text.split_whitespace().count().max(1);
        let base_ms = (words as f32 * 220.0) / speed.clamp(0.5, 2.5);
        let n_samples = ((self.sample_rate as f32 * base_ms) / 1000.0) as usize;
        let samples = (0..n_samples)
            .map(|i| {
                let t = i as f32 / self.sample_rate as f32;
                0.15 * (2.0 * std::f32::consts::PI * 220.0 * t).sin()
            })
            .collect();
        Ok(PcmAudio {
            sample_rate: self.sample_rate,
            samples,
        })
    }
}
