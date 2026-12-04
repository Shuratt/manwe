//! `manwe-core`: cross-platform offline audiobook engine for Manwe.
//!
//! Strictly 100% local & offline, Apache-2.0 / MIT only, zero Apple-only or Python deps.

pub mod audio;
pub mod error;
pub mod ingestion;
pub mod llm;
pub mod tts;
pub mod types;

pub use error::{ManweError, Result};
pub use types::{
    AppPaths, BookDocument, Chapter, ChapterStatus, Language, LicenseKind, ModelSpec,
    PipelineEvent, PipelineStage,
};
