use super::{clean_text, txt::decode_text_bytes, RawDocument, RawSection};
use crate::Result;
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::path::Path;

pub fn parse_markdown(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let bytes = std::fs::read(path)?;
    let raw = decode_text_bytes(&bytes);

    let mut sections: Vec<RawSection> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_level: u8 = 1;
    let mut current_buf = String::new();
    let mut in_heading = false;
    let mut heading_buf = String::new();
    let mut heading_level: u8 = 1;
    let mut doc_title: Option<String> = None;

    for event in Parser::new(&raw) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = true;
                heading_buf.clear();
                heading_level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                let title = clean_text(&heading_buf);
                if doc_title.is_none() && heading_level == 1 && !title.is_empty() {
                    doc_title = Some(title.clone());
                }
                if !current_buf.trim().is_empty() {
                    sections.push(RawSection {
                        title: current_title.take(),
                        text: clean_text(&current_buf),
                        level: current_level,
                    });
                    current_buf.clear();
                }
                current_title = if title.is_empty() { None } else { Some(title) };
                current_level = heading_level;
            }
            Event::Text(t) | Event::Code(t) => {
                if in_heading {
                    heading_buf.push_str(&t);
                } else {
                    current_buf.push_str(&t);
                }
            }
            Event::SoftBreak => {
                if in_heading {
                    heading_buf.push(' ');
                } else {
                    current_buf.push(' ');
                }
            }
            Event::HardBreak | Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Item) => {
                if !in_heading {
                    current_buf.push_str("\n\n");
                }
            }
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

    if sections.is_empty() {
        sections.push(RawSection {
            title: None,
            text: clean_text(&raw),
            level: 1,
        });
    }

    Ok(RawDocument {
        title: doc_title.unwrap_or_else(|| fallback_title.to_string()),
        author: None,
        sections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_markdown_headings_into_sections() {
        let md = "# Il Mio Libro\n\nIntroduzione.\n\n## Capitolo 1\n\nTesto **in grassetto** e `codice`.\n\n## Capitolo 2\n\nFine.";
        let path = std::env::temp_dir().join("manwe_test_sample.md");
        std::fs::write(&path, md).unwrap();
        let doc = parse_markdown(&path, "Fallback").unwrap();
        let _ = std::fs::remove_file(&path);

        assert_eq!(doc.title, "Il Mio Libro");
        assert!(doc.has_structure());
        assert_eq!(doc.sections.len(), 3);
        assert_eq!(doc.sections[1].title.as_deref(), Some("Capitolo 1"));
        assert_eq!(doc.sections[1].text, "Testo in grassetto e codice.");
    }
}
