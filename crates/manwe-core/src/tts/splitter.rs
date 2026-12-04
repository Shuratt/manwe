/// Splits normalized chapter text into `(sentence, trailing_pause_ms)` pairs.
/// Paragraph breaks receive a longer pause (550 ms) than regular sentence endings (240 ms).
pub fn split_sentences_with_pauses(text: &str) -> Vec<(String, u32)> {
    let mut result = Vec::new();
    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();

    for (p_idx, para) in paragraphs.iter().enumerate() {
        let sentences = split_paragraph_sentences(para);
        let last_s = sentences.len().saturating_sub(1);
        for (s_idx, sentence) in sentences.into_iter().enumerate() {
            let pause = if s_idx == last_s && p_idx + 1 < paragraphs.len() {
                550
            } else if s_idx == last_s {
                350
            } else {
                240
            };
            result.push((sentence, pause));
        }
    }

    result
}

fn split_paragraph_sentences(para: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = para.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        current.push(ch);

        let is_terminal = matches!(ch, '.' | '!' | '?' | '…');
        let next_is_boundary = i + 1 >= chars.len()
            || chars[i + 1].is_whitespace()
            || matches!(chars[i + 1], '"' | '»' | ')' | '”');

        if is_terminal && next_is_boundary && current.trim().len() >= 2 {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                sentences.push(trimmed);
            }
            current.clear();
        } else if current.len() > 280 && matches!(ch, ',' | ';' | ':') && next_is_boundary {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                sentences.push(trimmed);
            }
            current.clear();
        }

        i += 1;
    }

    let rem = current.trim().to_string();
    if !rem.is_empty() {
        sentences.push(rem);
    }

    sentences
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sentences_and_assigns_paragraph_pauses() {
        let text = "Prima frase. Seconda frase!\n\nNuovo paragrafo?";
        let parts = split_sentences_with_pauses(text);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], ("Prima frase.".to_string(), 240));
        assert_eq!(parts[1], ("Seconda frase!".to_string(), 550));
        assert_eq!(parts[2], ("Nuovo paragrafo?".to_string(), 350));
    }
}
