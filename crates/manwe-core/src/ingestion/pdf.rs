use super::{clean_text, RawDocument, RawSection};
use crate::{ManweError, Result};
use lopdf::Document;
use std::path::Path;

/// Pure-Rust PDF text extraction via `lopdf` (MIT, zero `poppler` GPL).
pub fn parse_pdf(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let doc = Document::load(path)
        .map_err(|e| ManweError::ParseError(format!("Failed to load PDF: {e}")))?;

    let mut pages_text = Vec::new();
    let pages = doc.get_pages();
    for page_num in pages.keys() {
        if let Ok(text) = doc.extract_text(&[*page_num]) {
            let cleaned = clean_text(&text);
            if !cleaned.is_empty() {
                pages_text.push(cleaned);
            }
        }
    }

    let full = pages_text.join("\n\n");
    if full.trim().is_empty() {
        return Err(ManweError::ParseError(
            "PDF contains no extractable text (possibly scanned/image-only)".to_string(),
        ));
    }

    Ok(RawDocument {
        title: fallback_title.to_string(),
        author: None,
        sections: vec![RawSection {
            title: None,
            text: full,
            level: 1,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, content::Content, content::Operation, Object, Stream};

    #[test]
    fn parses_generated_pdf_text() {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![50.into(), 700.into()]),
                Operation::new("Tj", vec![Object::string_literal("Ciao dal PDF di Manwe!")]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let path = std::env::temp_dir().join("manwe_test_sample.pdf");
        doc.save(&path).unwrap();

        let parsed = parse_pdf(&path, "PdfTest").unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(parsed.sections[0].text.contains("Ciao dal PDF di Manwe!"));
    }
}
