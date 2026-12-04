//! Pure-Rust MIT/Apache-2.0 Grapheme-to-Phoneme (G2P) converter for Italian and English,
//! targeting Kokoro-82M IPA token IDs (zero `espeak-ng` GPL).

use crate::Language;

/// Converts input text into Kokoro-82M token IDs wrapped with start/end `0` pad tokens.
pub fn text_to_kokoro_tokens(text: &str, lang: Language) -> Vec<i64> {
    let ipa = text_to_ipa(text, lang);
    let mut tokens = Vec::with_capacity(ipa.chars().count() + 2);
    tokens.push(0);
    for ch in ipa.chars() {
        if let Some(id) = kokoro_vocab_id(ch) {
            tokens.push(id);
        }
    }
    tokens.push(0);
    tokens
}

/// Converts Italian or English text to an IPA string using deterministic pure-Rust rules.
pub fn text_to_ipa(text: &str, lang: Language) -> String {
    match lang {
        Language::Italian | Language::Auto => italian_to_ipa(text),
        Language::English => english_to_ipa(text),
    }
}

fn italian_to_ipa(text: &str) -> String {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let next2 = chars.get(i + 2).copied();

        match c {
            'c' => match next {
                Some('h') => {
                    out.push('k');
                    i += 2;
                    continue;
                }
                Some('i') | Some('e') | Some('é') | Some('è') => {
                    out.push_str("tʃ");
                    i += 1;
                    continue;
                }
                _ => out.push('k'),
            },
            'g' => match next {
                Some('h') => {
                    out.push('ɡ');
                    i += 2;
                    continue;
                }
                Some('l') if next2 == Some('i') => {
                    out.push('ʎ');
                    i += 3;
                    continue;
                }
                Some('n') => {
                    out.push('ɲ');
                    i += 2;
                    continue;
                }
                Some('i') | Some('e') | Some('é') | Some('è') => {
                    out.push_str("dʒ");
                    i += 1;
                    continue;
                }
                _ => out.push('ɡ'),
            },
            's' if next == Some('c') && matches!(next2, Some('i') | Some('e')) => {
                out.push('ʃ');
                i += 2;
                continue;
            }
            'q' if next == Some('u') => {
                out.push_str("kw");
                i += 2;
                continue;
            }
            'h' => {} // silent in Italian
            'à' | 'a' => out.push('a'),
            'è' | 'é' | 'e' => out.push('e'),
            'ì' | 'í' | 'i' => out.push('i'),
            'ò' | 'ó' | 'o' => out.push('o'),
            'ù' | 'ú' | 'u' => out.push('u'),
            'b' => out.push('b'),
            'd' => out.push('d'),
            'f' => out.push('f'),
            'l' => out.push('l'),
            'm' => out.push('m'),
            'n' => out.push('n'),
            'p' => out.push('p'),
            'r' => out.push('r'),
            's' => out.push('s'),
            't' => out.push('t'),
            'v' => out.push('v'),
            'z' => out.push_str("ts"),
            ' ' | '\n' | '\t' => out.push(' '),
            '.' | ',' | '!' | '?' | ';' | ':' => out.push(c),
            _ => {}
        }
        i += 1;
    }

    out
}

fn english_to_ipa(text: &str) -> String {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(chars.len() * 2);
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('t', Some('h')) => {
                out.push('θ');
                i += 2;
                continue;
            }
            ('s', Some('h')) => {
                out.push('ʃ');
                i += 2;
                continue;
            }
            ('c', Some('h')) => {
                out.push_str("tʃ");
                i += 2;
                continue;
            }
            ('p', Some('h')) => {
                out.push('f');
                i += 2;
                continue;
            }
            ('n', Some('g')) => {
                out.push('ŋ');
                i += 2;
                continue;
            }
            ('e', Some('e')) => {
                out.push('i');
                i += 2;
                continue;
            }
            ('o', Some('o')) => {
                out.push('u');
                i += 2;
                continue;
            }
            _ => match c {
                'a' => out.push('æ'),
                'e' => out.push('ɛ'),
                'i' => out.push('ɪ'),
                'o' => out.push('ɒ'),
                'u' => out.push('ʌ'),
                'c' => out.push('k'),
                'g' => out.push('ɡ'),
                'j' => out.push_str("dʒ"),
                'q' => out.push('k'),
                'r' => out.push('ɹ'),
                'x' => out.push_str("ks"),
                'y' => out.push('j'),
                'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 'm' | 'n' | 'p' | 's' | 't' | 'v' | 'w'
                | 'z' => out.push(c),
                ' ' | '\n' | '\t' => out.push(' '),
                '.' | ',' | '!' | '?' | ';' | ':' => out.push(c),
                _ => {}
            },
        }
        i += 1;
    }

    out
}

/// Maps Kokoro-82M IPA characters to their vocabulary token IDs.
fn kokoro_vocab_id(ch: char) -> Option<i64> {
    let id = match ch {
        ';' => 1,
        ':' => 2,
        ',' => 3,
        '.' => 4,
        '!' => 5,
        '?' => 6,
        ' ' => 16,
        'a' => 43,
        'b' => 44,
        'd' => 46,
        'e' => 47,
        'f' => 48,
        'h' => 50,
        'i' => 51,
        'j' => 52,
        'k' => 53,
        'l' => 54,
        'm' => 55,
        'n' => 56,
        'o' => 57,
        'p' => 58,
        'r' => 60,
        's' => 61,
        't' => 62,
        'u' => 63,
        'v' => 64,
        'w' => 65,
        'z' => 68,
        'æ' => 72,
        'ð' => 81,
        'ŋ' => 112,
        'ɛ' => 86,
        'ɡ' => 92,
        'ɪ' => 102,
        'ɲ' => 113,
        'ɒ' => 115,
        'ɹ' => 123,
        'ʃ' => 131,
        'ʌ' => 138,
        'ʎ' => 142,
        'ʒ' => 147,
        'θ' => 119,
        _ => return None,
    };
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italian_g2p_handles_digraphs() {
        let ipa = text_to_ipa("Ciao figlio mio!", Language::Italian);
        assert!(ipa.contains("tʃ"));
        assert!(ipa.contains('ʎ'));
        let tokens = text_to_kokoro_tokens("Ciao figlio mio!", Language::Italian);
        assert_eq!(tokens.first(), Some(&0));
        assert_eq!(tokens.last(), Some(&0));
        assert!(tokens.len() > 4);
    }

    #[test]
    fn english_g2p_produces_valid_tokens() {
        let tokens = text_to_kokoro_tokens("Hello world, this is Manwe.", Language::English);
        assert!(tokens.len() > 8);
    }
}
