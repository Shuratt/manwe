use super::{clean_text, RawDocument, RawSection};
use crate::{ManweError, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

pub fn parse_docx(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| ManweError::ParseError(format!("Invalid DOCX archive: {e}")))?;

    let mut doc_xml = String::new();
    archive
        .by_name("word/document.xml")
        .map_err(|e| ManweError::ParseError(format!("Missing word/document.xml: {e}")))?
        .read_to_string(&mut doc_xml)?;

    let mut reader = Reader::from_str(&doc_xml);
    reader.config_mut().trim_text(false);

    let mut sections: Vec<RawSection> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_level: u8 = 1;
    let mut current_buf = String::new();

    let mut in_paragraph = false;
    let mut para_buf = String::new();
    let mut para_heading_level: Option<u8> = None;
    let mut in_text = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"p" => {
                    in_paragraph = true;
                    para_buf.clear();
                    para_heading_level = None;
                }
                b"t" if in_paragraph => {
                    in_text = true;
                }
                _ => {}
            },
            Ok(Event::Empty(ref e)) => {
                if in_paragraph && e.local_name().as_ref() == b"pStyle" {
                    for attr in e.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"val" {
                            let val = String::from_utf8_lossy(&attr.value);
                            if let Some(lvl) = parse_heading_style(&val) {
                                para_heading_level = Some(lvl);
                            }
                        }
                    }
                } else if in_paragraph && e.local_name().as_ref() == b"br" {
                    para_buf.push('\n');
                }
            }
            Ok(Event::Text(e)) if in_text => {
                let txt = e
                    .unescape()
                    .map_err(|err| ManweError::ParseError(err.to_string()))?;
                para_buf.push_str(&txt);
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"t" => in_text = false,
                b"p" => {
                    in_paragraph = false;
                    let para = clean_text(&para_buf);
                    if !para.is_empty() {
                        if let Some(lvl) = para_heading_level {
                            if !current_buf.trim().is_empty() {
                                sections.push(RawSection {
                                    title: current_title.take(),
                                    text: clean_text(&current_buf),
                                    level: current_level,
                                });
                                current_buf.clear();
                            }
                            current_title = Some(para);
                            current_level = lvl;
                        } else {
                            if !current_buf.is_empty() {
                                current_buf.push_str("\n\n");
                            }
                            current_buf.push_str(&para);
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(ManweError::ParseError(format!("DOCX XML error: {e}"))),
            _ => {}
        }
    }

    if !current_buf.trim().is_empty() || current_title.is_some() {
        sections.push(RawSection {
            title: current_title,
            text: clean_text(&current_buf),
            level: current_level,
        });
    }

    Ok(RawDocument {
        title: fallback_title.to_string(),
        author: None,
        sections,
    })
}

fn parse_heading_style(style: &str) -> Option<u8> {
    let lower = style.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("heading") {
        rest.trim().parse::<u8>().ok().filter(|&n| (1..=6).contains(&n))
    } else if lower == "title" {
        Some(1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_docx_with_headings() {
        let path = std::env::temp_dir().join("manwe_test_sample.docx");
        let file = File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
          <w:body>
            <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Capitolo Uno</w:t></w:r></w:p>
            <w:p><w:r><w:t>Primo paragrafo del documento.</w:t></w:r></w:p>
          </w:body>
        </w:document>"#;
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap();

        let doc = parse_docx(&path, "DocxTest").unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].title.as_deref(), Some("Capitolo Uno"));
        assert_eq!(doc.sections[0].text, "Primo paragrafo del documento.");
    }
}
