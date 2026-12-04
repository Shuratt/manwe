use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Supported languages for text normalization and TTS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Italian,
    English,
    Auto,
}

/// Permitted open-source licenses for integrated runtimes and model weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LicenseKind {
    Apache2,
    Mit,
}

/// Cross-platform directory paths injected by the host shell (e.g. Tauri `app.path()`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPaths {
    pub models_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub exports_dir: PathBuf,
}

impl AppPaths {
    pub fn new(models_dir: PathBuf, cache_dir: PathBuf, exports_dir: PathBuf) -> Self {
        Self {
            models_dir,
            cache_dir,
            exports_dir,
        }
    }

    pub fn model_file(&self, filename: &str) -> PathBuf {
        self.models_dir.join(filename)
    }

    pub fn chapter_audio_path(&self, book_id: &str, chapter_index: usize) -> PathBuf {
        self.cache_dir
            .join(book_id)
            .join(format!("chapter_{chapter_index:04}.wav"))
    }
}

/// Synthesis status for an individual chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChapterStatus {
    Pending,
    Normalizing,
    Synthesizing,
    Ready,
    Skipped,
    Failed,
}

/// A single navigable chapter in a processed document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub index: usize,
    pub title: String,
    pub raw_text: String,
    pub normalized_text: Option<String>,
    pub skip: bool,
    pub status: ChapterStatus,
    pub duration_ms: Option<u64>,
    pub audio_path: Option<PathBuf>,
}

/// Extracted and chaptered book representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookDocument {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub language: Language,
    pub chapters: Vec<Chapter>,
}

/// Metadata describing an Apache 2.0 / MIT model artifact.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub license: LicenseKind,
    pub size_bytes: u64,
    pub sha256: String,
    pub download_url: String,
}

/// High-level pipeline stages reported to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineStage {
    Ingesting,
    Normalizing,
    Chaptering,
    Synthesizing,
    Muxing,
    Completed,
    Cancelled,
}

/// Progress event emitted by background workers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineEvent {
    pub stage: PipelineStage,
    pub progress: f32,
    pub message: String,
    pub chapter_index: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_paths_builds_cross_platform_paths() {
        let paths = AppPaths::new(
            PathBuf::from("data/models"),
            PathBuf::from("data/cache"),
            PathBuf::from("data/exports"),
        );
        assert_eq!(
            paths.model_file("kokoro-v1.0.onnx"),
            PathBuf::from("data/models/kokoro-v1.0.onnx")
        );
        assert_eq!(
            paths.chapter_audio_path("book-1", 3),
            PathBuf::from("data/cache/book-1/chapter_0003.wav")
        );
    }

    #[test]
    fn chapter_roundtrip_json() {
        let ch = Chapter {
            index: 0,
            title: "Capitolo 1".to_string(),
            raw_text: "Testo originale.".to_string(),
            normalized_text: Some("Testo normalizzato.".to_string()),
            skip: false,
            status: ChapterStatus::Ready,
            duration_ms: Some(4200),
            audio_path: None,
        };
        let json = serde_json::to_string(&ch).expect("serialize chapter");
        let decoded: Chapter = serde_json::from_str(&json).expect("deserialize chapter");
        assert_eq!(decoded.index, 0);
        assert_eq!(decoded.status, ChapterStatus::Ready);
        assert_eq!(decoded.duration_ms, Some(4200));
    }
}
