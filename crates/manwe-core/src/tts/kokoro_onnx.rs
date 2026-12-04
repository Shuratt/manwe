use super::{g2p, LocalTtsEngine, PcmAudio};
use crate::{Language, ManweError, Result};
use ort::session::Session;
use ort::value::Tensor;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Kokoro-82M (Apache 2.0) local TTS engine running on ONNX Runtime (MIT).
pub struct KokoroOnnxEngine {
    session: Mutex<Session>,
    voices: HashMap<String, Vec<f32>>,
}

impl KokoroOnnxEngine {
    /// Loads `kokoro-v1.0.onnx` and optional `voices.json` / `voices.bin` style vectors.
    pub fn load(model_path: &Path, voices_json_path: Option<&Path>) -> Result<Self> {
        if !model_path.exists() {
            return Err(ManweError::ModelError(format!(
                "Kokoro ONNX model not found: {}",
                model_path.display()
            )));
        }

        let session = Session::builder()
            .map_err(|e| ManweError::TtsError(format!("ORT session builder error: {e}")))?
            .with_intra_threads(4)
            .map_err(|e| ManweError::TtsError(format!("ORT threads error: {e}")))?
            .commit_from_file(model_path)
            .map_err(|e| ManweError::TtsError(format!("Failed to load Kokoro ONNX: {e}")))?;

        let voices = match voices_json_path {
            Some(p) if p.exists() => {
                let raw = std::fs::read_to_string(p)?;
                serde_json::from_str(&raw).unwrap_or_default()
            }
            _ => HashMap::new(),
        };

        Ok(Self {
            session: Mutex::new(session),
            voices,
        })
    }

    fn style_vector(&self, voice_id: &str) -> Vec<f32> {
        if let Some(v) = self.voices.get(voice_id) {
            if v.len() >= 256 {
                return v[..256].to_vec();
            }
        }
        // Fallback neutral 256-dim style embedding if voices JSON is not provided
        vec![0.0; 256]
    }
}

impl LocalTtsEngine for KokoroOnnxEngine {
    fn sample_rate(&self) -> u32 {
        24_000
    }

    fn synthesize_sentence(
        &self,
        text: &str,
        voice_id: &str,
        lang: Language,
        speed: f32,
        cancel: &AtomicBool,
    ) -> Result<PcmAudio> {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }

        let tokens = g2p::text_to_kokoro_tokens(text, lang);
        if tokens.len() <= 2 {
            return Ok(PcmAudio::silence(self.sample_rate(), 100));
        }

        let seq_len = tokens.len();
        let style = self.style_vector(voice_id);
        let speed_clamped = speed.clamp(0.5, 2.0);

        let tokens_tensor = Tensor::from_array(([1usize, seq_len], tokens))
            .map_err(|e| ManweError::TtsError(format!("Token tensor error: {e}")))?;
        let style_tensor = Tensor::from_array(([1usize, 256], style))
            .map_err(|e| ManweError::TtsError(format!("Style tensor error: {e}")))?;
        let speed_tensor = Tensor::from_array(([1usize], vec![speed_clamped]))
            .map_err(|e| ManweError::TtsError(format!("Speed tensor error: {e}")))?;

        let mut session = self
            .session
            .lock()
            .map_err(|_| ManweError::TtsError("ORT session lock poisoned".to_string()))?;

        let outputs = session
            .run(ort::inputs![
                "tokens" => tokens_tensor,
                "style" => style_tensor,
                "speed" => speed_tensor,
            ])
            .map_err(|e| ManweError::TtsError(format!("Kokoro ONNX inference failed: {e}")))?;

        let (_shape, audio_slice) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| ManweError::TtsError(format!("Output tensor extract failed: {e}")))?;

        Ok(PcmAudio {
            sample_rate: self.sample_rate(),
            samples: audio_slice.to_vec(),
        })
    }
}
