/// Splits `text` into sliding-window chunks of at most `max_chars` characters,
/// preferring paragraph/sentence boundaries and keeping `overlap_chars` of trailing context.
pub fn chunk_text(text: &str, max_chars: usize, overlap_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.chars().count() <= max_chars || max_chars == 0 {
        return vec![trimmed.to_string()];
    }

    let paragraphs: Vec<&str> = trimmed.split("\n\n").collect();
    let mut chunks = Vec::new();
    let mut current = String::new();

    for para in paragraphs {
        let para = para.trim();
        if para.is_empty() {
            continue;
        }

        if current.len() + para.len() + 2 <= max_chars {
            if !current.is_empty() {
                current.push_str("\n\n");
            }
            current.push_str(para);
            continue;
        }

        if !current.is_empty() {
            chunks.push(current.clone());
            current = tail_overlap(&current, overlap_chars);
        }

        if para.len() <= max_chars {
            if !current.is_empty() && current.len() + para.len() + 2 <= max_chars {
                current.push_str("\n\n");
                current.push_str(para);
            } else {
                current = para.to_string();
            }
        } else {
            // Split oversized paragraph on sentence or word boundaries
            let sub = split_large_block(para, max_chars);
            let last_idx = sub.len().saturating_sub(1);
            for (i, part) in sub.into_iter().enumerate() {
                if i < last_idx {
                    chunks.push(part);
                } else {
                    current = part;
                }
            }
        }
    }

    if !current.trim().is_empty() {
        chunks.push(current.trim().to_string());
    }

    chunks
}

fn tail_overlap(text: &str, overlap_chars: usize) -> String {
    if overlap_chars == 0 {
        return String::new();
    }
    let char_count = text.chars().count();
    if char_count <= overlap_chars {
        return text.to_string();
    }
    let start_byte = text
        .char_indices()
        .nth(char_count - overlap_chars)
        .map(|(idx, _)| idx)
        .unwrap_or(0);
    let slice = &text[start_byte..];
    // Align to next whitespace so we don't start mid-word
    match slice.find(char::is_whitespace) {
        Some(ws) => slice[ws..].trim_start().to_string(),
        None => slice.to_string(),
    }
}

fn split_large_block(block: &str, max_chars: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();

    for word in block.split_whitespace() {
        if current.len() + word.len() + 1 > max_chars && !current.is_empty() {
            parts.push(current);
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_text_splits_large_text_with_overlap() {
        let p1 = "Prima frase del primo paragrafo. Seconda frase importante.";
        let p2 = "Terza frase nel secondo paragrafo. Quarta frase conclusiva.";
        let full = format!("{p1}\n\n{p2}");
        let chunks = chunk_text(&full, 70, 15);
        assert!(chunks.len() >= 2);
        assert!(chunks.iter().all(|c| c.len() <= 70));
    }
}
