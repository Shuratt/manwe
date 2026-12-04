use super::LlmEngine;
use crate::{ManweError, Result};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Local `llama.cpp` (MIT) inference engine using Qwen2.5 or any local `.gguf` model.
pub struct LlamaCppEngine {
    backend: LlamaBackend,
    model: LlamaModel,
    n_ctx: u32,
}

impl LlamaCppEngine {
    /// Loads a `.gguf` model from disk with Metal (macOS) or Vulkan/CPU (Android) acceleration.
    pub fn load(model_path: &Path, n_ctx: u32) -> Result<Self> {
        if !model_path.exists() {
            return Err(ManweError::ModelError(format!(
                "GGUF model not found: {}",
                model_path.display()
            )));
        }

        let backend = LlamaBackend::init()
            .map_err(|e| ManweError::LlmError(format!("Failed to init llama.cpp backend: {e}")))?;

        let mut model_params = LlamaModelParams::default();
        #[cfg(any(target_os = "macos", target_os = "android"))]
        {
            model_params = model_params.with_n_gpu_layers(99);
        }

        let model = LlamaModel::load_from_file(&backend, model_path, &model_params)
            .map_err(|e| ManweError::LlmError(format!("Failed to load GGUF model: {e}")))?;

        Ok(Self {
            backend,
            model,
            n_ctx: n_ctx.max(1024),
        })
    }
}

impl LlmEngine for LlamaCppEngine {
    fn generate(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        max_tokens: u32,
        cancel: &AtomicBool,
    ) -> Result<String> {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }

        let ctx_params =
            LlamaContextParams::default().with_n_ctx(NonZeroU32::new(self.n_ctx));
        let mut ctx = self
            .model
            .new_context(&self.backend, ctx_params)
            .map_err(|e| ManweError::LlmError(format!("Failed to create context: {e}")))?;

        // ChatML prompt format (standard for Qwen2.5-Instruct)
        let prompt = format!(
            "<|im_start|>system\n{system_prompt}<|im_end|>\n<|im_start|>user\n{user_prompt}<|im_end|>\n<|im_start|>assistant\n"
        );

        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), true, true);

        let mut batch = LlamaBatch::new(self.n_ctx as usize, 1);
        let last_idx = (tokens.len() as i32) - 1;
        for (i, token) in tokens.iter().enumerate() {
            batch
                .add(*token, i as i32, &[0], i as i32 == last_idx)
                .map_err(|e| ManweError::LlmError(format!("Batch add failed: {e}")))?;
        }

        ctx.decode(&mut batch)
            .map_err(|e| ManweError::LlmError(format!("Prompt decode failed: {e}")))?;

        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::temp(0.2),
            LlamaSampler::dist(42),
        ]);

        let mut out_bytes: Vec<u8> = Vec::new();
        let mut n_cur = tokens.len() as i32;
        let max_cur = n_cur + max_tokens as i32;

        while n_cur < max_cur {
            if cancel.load(Ordering::Relaxed) {
                return Err(ManweError::Cancelled);
            }

            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            sampler.accept(token);

            if vocab.is_eog(token) {
                break;
            }

            let piece = vocab.token_to_piece(token, false, None);
            out_bytes.extend_from_slice(&piece);

            batch.clear();
            batch
                .add(token, n_cur, &[0], true)
                .map_err(|e| ManweError::LlmError(format!("Batch step failed: {e}")))?;
            ctx.decode(&mut batch)
                .map_err(|e| ManweError::LlmError(format!("Step decode failed: {e}")))?;
            n_cur += 1;
        }

        Ok(String::from_utf8_lossy(&out_bytes).trim().to_string())
    }
}
