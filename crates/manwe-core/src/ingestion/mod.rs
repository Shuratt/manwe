//! Multi-format document ingestion (`.epub`, `.pdf`, `.md`, `.docx`, `.doc`, `.txt`).
//! Pure-Rust, zero GPL (`poppler`-free), zero external CLI tools.

mod doc;
mod docx;
mod epub;
mod markdown;
mod pdf;
mod txt;

use crate::{ManweError, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A structural section extracted from a document (e.g. an EPUB spine item or Markdown heading).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawSection {
    pub title: Option<String>,
    pub text: String,
    pub level: u8,
}

/// Extracted document content and metadata prior to LLM normalization/chaptering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawDocument {
    pub title: String,
    pub author: Option<String>,
    pub sections: Vec<RawSection>,
}

impl RawDocument {
    /// Returns true if the document already has meaningful structural headings/sections.
    pub fn has_structure(&self) -> bool {
        self.sections.len() > 1
            || self
                .sections
                .first()
                .and_then(|s| s.title.as_ref())
                .is_some()
    }

    /// Concatenates all section texts with double newlines.
    pub fn full_text(&self) -> String {
        self.sections
            .iter()
            .map(|s| s.text.as_str())
            .filter(|t| !t.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// Extracts clean text and structural metadata from a supported document file.
pub fn ingest_file(path: &Path) -> Result<RawDocument> {
    if !path.exists() {
        return Err(ManweError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("File not found: {}", path.display()),
        )));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();

    match ext.as_str() {
        "epub" => epub::parse_epub(path, &fallback_title),
        "pdf" => pdf::parse_pdf(path, &fallback_title),
        "md" | "markdown" => markdown::parse_markdown(path, &fallback_title),
        "docx" => docx::parse_docx(path, &fallback_title),
        "doc" => doc::parse_doc(path, &fallback_title),
        "txt" | "text" => txt::parse_txt(path, &fallback_title),
        other => Err(ManweError::UnsupportedFormat(other.to_string())),
    }
}

/// Normalizes line endings and collapses excessive blank lines while keeping paragraph breaks.
pub(crate) fn clean_text(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut blank_run = 0usize;

    for line in normalized.lines() {
        let trimmed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if trimmed.is_empty() {
            blank_run += 1;
            if blank_run == 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            } else if blank_run > 0 && !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(&trimmed);
            blank_run = 0;
        }
    }

    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_text_preserves_paragraphs_and_collapses_spaces() {
        let input = "  Prima   riga \r\n\r\n\r\n  Seconda\t\triga  \n";
        assert_eq!(clean_text(input), "Prima riga\n\nSeconda riga");
    }

    #[test]
    fn unsupported_extension_returns_error() {
        let dir = std::env::temp_dir().join("manwe_test_unsupported.xyz");
        std::fs::write(&dir, "hello").unwrap();
        let err = ingest_file(&dir).unwrap_err();
        let _ = std::fs::remove_file(&dir);
        assert!(matches!(err, ManweError::UnsupportedFormat(e) if e == "xyz"));
    }
}
