use thiserror::Error;

/// Unified error type for `manwe-core`.
#[derive(Debug, Error)]
pub enum ManweError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported document format: {0}")]
    UnsupportedFormat(String),

    #[error("Document parsing failed: {0}")]
    ParseError(String),

    #[error("Model error: {0}")]
    ModelError(String),

    #[error("LLM inference error: {0}")]
    LlmError(String),

    #[error("TTS synthesis error: {0}")]
    TtsError(String),

    #[error("Audio muxing error: {0}")]
    AudioError(String),

    #[error("Operation cancelled by user")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, ManweError>;
