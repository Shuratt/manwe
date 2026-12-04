use super::{chunk_text, normalize_with_llm, pre_clean_for_speech, LlmEngine};
use crate::ingestion::RawDocument;
use crate::{Chapter, ChapterStatus, Language, ManweError, Result};
use std::sync::atomic::{AtomicBool, Ordering};

/// Heuristic check for front/back-matter sections that users often want to skip.
pub fn is_likely_skippable(title: &str) -> bool {
    let lower = title.to_ascii_lowercase();
    const KEYWORDS: &[&str] = &[
        "copyright",
        "colophon",
        "indice",
        "sommario",
        "table of contents",
        "contents",
        "bibliografia",
        "bibliography",
        "ringraziamenti",
        "acknowledgments",
        "acknowledgements",
        "dedica",
        "note legali",
    ];
    KEYWORDS.iter().any(|kw| lower.contains(kw))
}

/// Builds navigable chapters from a `RawDocument`, using structural TOC/headings when present
/// or semantic LLM chaptering when absent (`.txt`, unstructured `.pdf`).
pub fn build_chapters(
    doc: &RawDocument,
    lang: Language,
    llm: Option<&dyn LlmEngine>,
    cancel: &AtomicBool,
) -> Result<Vec<Chapter>> {
    if cancel.load(Ordering::Relaxed) {
        return Err(ManweError::Cancelled);
    }

    let raw_sections: Vec<(String, String)> = if doc.has_structure() {
        doc.sections
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.text.trim().is_empty())
            .map(|(i, s)| {
                let title = s
                    .title
                    .clone()
                    .unwrap_or_else(|| default_chapter_title(lang, i + 1));
                (title, s.text.clone())
            })
            .collect()
    } else {
        let full = doc.full_text();
        match llm {
            Some(engine) => detect_chapters_with_llm(&full, lang, engine, cancel)?,
            None => fallback_paragraph_chapters(&full, lang),
        }
    };

    let mut chapters = Vec::with_capacity(raw_sections.len());
    for (idx, (title, raw_text)) in raw_sections.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        let skip = is_likely_skippable(&title);
        let normalized = match llm {
            Some(engine) if !skip => Some(normalize_with_llm(&raw_text, lang, engine, cancel)?),
            _ => Some(pre_clean_for_speech(&raw_text)),
        };

        chapters.push(Chapter {
            index: idx,
            title,
            raw_text,
            normalized_text: normalized,
            skip,
            status: if skip {
                ChapterStatus::Skipped
            } else {
                ChapterStatus::Pending
            },
            duration_ms: None,
            audio_path: None,
        });
    }

    Ok(chapters)
}

fn detect_chapters_with_llm(
    full_text: &str,
    lang: Language,
    engine: &dyn LlmEngine,
    cancel: &AtomicBool,
) -> Result<Vec<(String, String)>> {
    let chunks = chunk_text(full_text, 3500, 200);
    if chunks.is_empty() {
        return Ok(Vec::new());
    }

    let system_prompt = "Analyze the text and insert a marker line `===CHAPTER: <Short Descriptive Title>===` \
         wherever a new chapter or major section starts. Keep the original text intact.";

    let mut combined = String::new();
    for chunk in chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        let marked = engine.generate(system_prompt, &chunk, 1400, cancel)?;
        if !combined.is_empty() {
            combined.push_str("\n\n");
        }
        combined.push_str(marked.trim());
    }

    let parsed = parse_chapter_markers(&combined, lang);
    if parsed.len() <= 1 && full_text.len() > 8000 {
        Ok(fallback_paragraph_chapters(full_text, lang))
    } else {
        Ok(parsed)
    }
}

fn parse_chapter_markers(marked_text: &str, lang: Language) -> Vec<(String, String)> {
    let mut chapters = Vec::new();
    let mut current_title: Option<String> = None;
    let mut buf = String::new();

    for line in marked_text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("===CHAPTER:") {
            if let Some(title) = rest.strip_suffix("===") {
                if !buf.trim().is_empty() {
                    let t = current_title
                        .take()
                        .unwrap_or_else(|| default_chapter_title(lang, chapters.len() + 1));
                    chapters.push((t, buf.trim().to_string()));
                    buf.clear();
                }
                current_title = Some(title.trim().to_string());
                continue;
            }
        }
        if !buf.is_empty() {
            buf.push('\n');
        }
        buf.push_str(line);
    }

    if !buf.trim().is_empty() {
        let t = current_title.unwrap_or_else(|| default_chapter_title(lang, chapters.len() + 1));
        chapters.push((t, buf.trim().to_string()));
    }

    chapters
}

fn fallback_paragraph_chapters(full_text: &str, lang: Language) -> Vec<(String, String)> {
    let chunks = chunk_text(full_text, 6000, 0);
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, text)| (default_chapter_title(lang, i + 1), text))
        .collect()
}

fn default_chapter_title(lang: Language, num: usize) -> String {
    match lang {
        Language::English => format!("Chapter {num}"),
        Language::Italian | Language::Auto => format!("Capitolo {num}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingestion::RawSection;

    struct MockChapteringLlm;

    impl LlmEngine for MockChapteringLlm {
        fn generate(
            &self,
            system_prompt: &str,
            user_prompt: &str,
            _max_tokens: u32,
            _cancel: &AtomicBool,
        ) -> Result<String> {
            if system_prompt.contains("===CHAPTER:") {
                Ok("===CHAPTER: L'Inizio===\nTesto primo.\n\n===CHAPTER: La Svolta===\nTesto secondo.".to_string())
            } else {
                Ok(user_prompt.to_string())
            }
        }
    }

    #[test]
    fn content_aware_chaptering_splits_unstructured_text() {
        let doc = RawDocument {
            title: "Unstructured".to_string(),
            author: None,
            sections: vec![RawSection {
                title: None,
                text: "Testo primo.\n\nTesto secondo.".to_string(),
                level: 1,
            }],
        };
        let cancel = AtomicBool::new(false);
        let chapters = build_chapters(&doc, Language::Italian, Some(&MockChapteringLlm), &cancel)
            .unwrap();
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].title, "L'Inizio");
        assert_eq!(chapters[1].title, "La Svolta");
    }

    #[test]
    fn flags_copyright_and_bibliography_as_skippable() {
        assert!(is_likely_skippable("Copyright & Note Legali"));
        assert!(is_likely_skippable("Bibliography"));
        assert!(!is_likely_skippable("Capitolo 3: Il Viaggio"));
    }
}
