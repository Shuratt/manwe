//! Local Small LLM inference (`llama.cpp`, MIT) for prosodic normalization & content-aware chaptering.

pub mod chaptering;
pub mod chunker;
#[cfg(feature = "llama")]
pub mod llama_engine;
pub mod normalizer;

use crate::{ManweError, Result};
use std::sync::atomic::{AtomicBool, Ordering};

pub use chaptering::{build_chapters, is_likely_skippable};
pub use chunker::chunk_text;
#[cfg(feature = "llama")]
pub use llama_engine::LlamaCppEngine;
pub use normalizer::{normalize_with_llm, pre_clean_for_speech};

/// Trait abstracting local LLM text generation (MIT `llama.cpp` or test mocks).
pub trait LlmEngine: Send + Sync {
    fn generate(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        max_tokens: u32,
        cancel: &AtomicBool,
    ) -> Result<String>;
}

/// Deterministic pass-through engine used when no `.gguf` model is loaded.
pub struct PassthroughLlm;

impl LlmEngine for PassthroughLlm {
    fn generate(
        &self,
        _system_prompt: &str,
        user_prompt: &str,
        _max_tokens: u32,
        cancel: &AtomicBool,
    ) -> Result<String> {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        Ok(user_prompt.to_string())
    }
}
