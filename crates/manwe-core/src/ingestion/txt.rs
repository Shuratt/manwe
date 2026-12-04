use super::{clean_text, RawDocument, RawSection};
use crate::Result;
use encoding_rs::UTF_8;
use std::path::Path;

pub fn parse_txt(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let bytes = std::fs::read(path)?;
    let text = decode_text_bytes(&bytes);
    let cleaned = clean_text(&text);

    Ok(RawDocument {
        title: fallback_title.to_string(),
        author: None,
        sections: vec![RawSection {
            title: None,
            text: cleaned,
            level: 1,
        }],
    })
}

pub(crate) fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, _) = encoding_rs::UTF_16LE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, _) = encoding_rs::UTF_16BE.decode(&bytes[2..]);
        return cow.into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let (cow, _, had_errors) = encoding_rs::WINDOWS_1252.decode(bytes);
            if had_errors {
                UTF_8.decode(bytes).0.into_owned()
            } else {
                cow.into_owned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf8_txt() {
        let path = std::env::temp_dir().join("manwe_test_sample.txt");
        std::fs::write(&path, "Ciao mondo.\n\nSecondo paragrafo.").unwrap();
        let doc = parse_txt(&path, "Sample").unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(doc.title, "Sample");
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].text, "Ciao mondo.\n\nSecondo paragrafo.");
        assert!(!doc.has_structure());
    }
}
