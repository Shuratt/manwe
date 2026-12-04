use super::{chunk_text, LlmEngine};
use crate::{Language, ManweError, Result};
use std::sync::atomic::{AtomicBool, Ordering};

/// Deterministic pre-cleaning for natural TTS reading:
/// - rejoins PDF hyphenated line breaks (`parola-\nseguente` -> `parolaseguente`)
/// - removes raw URLs (`http://...`, `https://...`)
/// - removes standalone page-number lines
/// - removes bracketed footnote references (`[1]`, `[12]`)
pub fn pre_clean_for_speech(input: &str) -> String {
    // 1. Rejoin hyphenated line breaks
    let rejoined = rejoin_hyphenated_breaks(input);

    // 2. Filter page-number-only lines and clean tokens per line
    let mut cleaned_lines = Vec::new();
    for line in rejoined.lines() {
        let trimmed = line.trim();
        if is_page_number_line(trimmed) {
            continue;
        }
        let no_urls = strip_urls_and_footnotes(trimmed);
        let collapsed = no_urls.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() {
            if !cleaned_lines.last().map(|s: &String| s.is_empty()).unwrap_or(true) {
                cleaned_lines.push(String::new());
            }
        } else {
            cleaned_lines.push(collapsed);
        }
    }

    cleaned_lines.join("\n").trim().to_string()
}

fn rejoin_hyphenated_breaks(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '-'
            && i > 0
            && chars[i - 1].is_alphabetic()
            && i + 1 < chars.len()
            && chars[i + 1] == '\n'
        {
            // Skip '-' and '\n' (plus any leading spaces on next line)
            i += 2;
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn is_page_number_line(line: &str) -> bool {
    if line.is_empty() {
        return false;
    }
    let stripped = line.trim_matches(|c: char| c == '-' || c == '—' || c == '|' || c.is_whitespace());
    if stripped.is_empty() {
        return false;
    }
    if stripped.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lower = stripped.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("pagina ")
        .or_else(|| lower.strip_prefix("page "))
        .or_else(|| lower.strip_prefix("pag. "))
        .or_else(|| lower.strip_prefix("p. "))
    {
        return rest.trim().chars().all(|c| c.is_ascii_digit());
    }
    false
}

fn strip_urls_and_footnotes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for word in line.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
        {
            continue;
        }
        let cleaned = strip_inline_footnotes(word);
        if !cleaned.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&cleaned);
        }
    }
    out
}

fn strip_inline_footnotes(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' {
            let mut inner = String::new();
            let mut closed = false;
            for nc in chars.by_ref() {
                if nc == ']' {
                    closed = true;
                    break;
                }
                inner.push(nc);
            }
            if closed && !inner.is_empty() && inner.chars().all(|d| d.is_ascii_digit()) {
                continue;
            }
            out.push('[');
            out.push_str(&inner);
            if closed {
                out.push(']');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Normalizes a section's text in sliding windows using the provided local LLM engine.
pub fn normalize_with_llm(
    text: &str,
    lang: Language,
    engine: &dyn LlmEngine,
    cancel: &AtomicBool,
) -> Result<String> {
    let pre = pre_clean_for_speech(text);
    if pre.is_empty() {
        return Ok(String::new());
    }

    let chunks = chunk_text(&pre, 2800, 0);
    let system_prompt = match lang {
        Language::Italian => {
            "Sei un editor di audiolibri in italiano. Riscrivi il testo per una lettura vocale naturale: \
             espandi numeri, date, valute, sigle e abbreviazioni in parole italiane, rimuovi eventuali residui \
             di intestazioni o numeri di pagina e migliora la punteggiatura per pause naturali. \
             Restituisci SOLO il testo normalizzato senza commenti."
        }
        Language::English => {
            "You are an audiobook editor. Rewrite the text for natural spoken narration: \
             spell out numbers, dates, currencies, and abbreviations, remove any leftover headers \
             or page numbers, and refine punctuation for natural pauses. \
             Return ONLY the normalized text without commentary."
        }
        Language::Auto => {
            "You are a multilingual audiobook editor (Italian/English). Rewrite the text in its original \
             language for natural spoken narration: spell out numbers, dates, currencies, and abbreviations, \
             remove leftover headers or page numbers, and refine punctuation. Return ONLY the normalized text."
        }
    };

    let mut normalized_parts = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        if cancel.load(Ordering::Relaxed) {
            return Err(ManweError::Cancelled);
        }
        let out = engine.generate(system_prompt, &chunk, 1200, cancel)?;
        let cleaned = out.trim();
        if !cleaned.is_empty() {
            normalized_parts.push(cleaned.to_string());
        }
    }

    Ok(normalized_parts.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::PassthroughLlm;

    #[test]
    fn pre_clean_removes_urls_footnotes_page_numbers_and_hyphen_breaks() {
        let raw = "Questo e un esem-\npio con nota[1] e link https://example.com/test.\n\n- 42 -\n\nPagina 43\n\nFine.";
        let cleaned = pre_clean_for_speech(raw);
        assert!(cleaned.contains("esempio"));
        assert!(!cleaned.contains("[1]"));
        assert!(!cleaned.contains("https://"));
        assert!(!cleaned.contains("42"));
        assert!(!cleaned.contains("Pagina 43"));
        assert!(cleaned.contains("Fine."));
    }

    #[test]
    fn normalize_with_llm_respects_cancellation() {
        let cancel = AtomicBool::new(true);
        let engine = PassthroughLlm;
        let err = normalize_with_llm("Testo di prova.", Language::Italian, &engine, &cancel)
            .unwrap_err();
        assert!(matches!(err, ManweError::Cancelled));
    }
}
