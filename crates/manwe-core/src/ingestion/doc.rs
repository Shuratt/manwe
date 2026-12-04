use super::{clean_text, RawDocument, RawSection};
use crate::{ManweError, Result};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Best-effort text fallback for legacy `.doc` (OLE2 Compound File) without external tools.
pub fn parse_doc(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let file = File::open(path)?;
    let mut comp = cfb::CompoundFile::open(file)
        .map_err(|e| ManweError::ParseError(format!("Invalid .doc OLE2 container: {e}")))?;

    let mut raw_stream = Vec::new();
    if comp.exists("WordDocument") {
        let mut stream = comp
            .open_stream("WordDocument")
            .map_err(|e| ManweError::ParseError(format!("Failed to read WordDocument stream: {e}")))?;
        stream.read_to_end(&mut raw_stream)?;
    } else {
        return Err(ManweError::ParseError(
            "Missing WordDocument stream in .doc file".to_string(),
        ));
    }

    let extracted = extract_printable_runs(&raw_stream);
    Ok(RawDocument {
        title: fallback_title.to_string(),
        author: None,
        sections: vec![RawSection {
            title: None,
            text: clean_text(&extracted),
            level: 1,
        }],
    })
}

fn extract_printable_runs(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut run = String::new();

    for &b in bytes {
        if (0x20..=0x7E).contains(&b) || matches!(b, b'\n' | b'\r' | b'\t') {
            run.push(b as char);
        } else {
            if run.len() >= 12 {
                out.push_str(&run);
                out.push('\n');
            }
            run.clear();
        }
    }
    if run.len() >= 12 {
        out.push_str(&run);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_ole2_doc_fallback() {
        let path = std::env::temp_dir().join("manwe_test_sample.doc");
        {
            let file = File::create(&path).unwrap();
            let mut comp = cfb::CompoundFile::create(file).unwrap();
            let mut stream = comp.create_stream("WordDocument").unwrap();
            stream
                .write_all(b"\x00\x01\x02Questo e un testo di prova leggibile.\x00\x00")
                .unwrap();
        }
        let doc = parse_doc(&path, "LegacyDoc").unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(doc.title, "LegacyDoc");
        assert!(doc.sections[0]
            .text
            .contains("Questo e un testo di prova leggibile."));
    }
}
