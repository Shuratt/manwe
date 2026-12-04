use super::{clean_text, RawDocument, RawSection};
use crate::{ManweError, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

pub fn parse_epub(path: &Path, fallback_title: &str) -> Result<RawDocument> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| ManweError::ParseError(format!("Invalid EPUB archive: {e}")))?;

    let container_xml = read_zip_string(&mut archive, "META-INF/container.xml")?;
    let opf_path = extract_rootfile_path(&container_xml)
        .ok_or_else(|| ManweError::ParseError("Missing rootfile in container.xml".to_string()))?;

    let opf_xml = read_zip_string(&mut archive, &opf_path)?;
    let opf_dir = opf_path
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .unwrap_or_default();

    let opf = parse_opf(&opf_xml)?;
    let mut sections = Vec::new();

    for idref in &opf.spine {
        if let Some(href) = opf.manifest.get(idref) {
            let full_href = if opf_dir.is_empty() {
                href.clone()
            } else {
                format!("{opf_dir}/{href}")
            };
            if let Ok(xhtml) = read_zip_string(&mut archive, &full_href) {
                let (heading, body) = extract_xhtml_text(&xhtml);
                if !body.is_empty() {
                    sections.push(RawSection {
                        title: heading,
                        text: body,
                        level: 1,
                    });
                }
            }
        }
    }

    if sections.is_empty() {
        return Err(ManweError::ParseError(
            "EPUB spine produced no readable text".to_string(),
        ));
    }

    Ok(RawDocument {
        title: opf.title.unwrap_or_else(|| fallback_title.to_string()),
        author: opf.author,
        sections,
    })
}

fn read_zip_string(archive: &mut ZipArchive<File>, name: &str) -> Result<String> {
    let mut s = String::new();
    archive
        .by_name(name)
        .map_err(|e| ManweError::ParseError(format!("Missing EPUB entry '{name}': {e}")))?
        .read_to_string(&mut s)?;
    Ok(s)
}

fn extract_rootfile_path(container_xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(container_xml);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e))
                if e.local_name().as_ref() == b"rootfile" =>
            {
                for attr in e.attributes().flatten() {
                    if attr.key.local_name().as_ref() == b"full-path" {
                        return Some(String::from_utf8_lossy(&attr.value).into_owned());
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

struct OpfData {
    title: Option<String>,
    author: Option<String>,
    manifest: HashMap<String, String>,
    spine: Vec<String>,
}

fn parse_opf(opf_xml: &str) -> Result<OpfData> {
    let mut reader = Reader::from_str(opf_xml);
    let mut data = OpfData {
        title: None,
        author: None,
        manifest: HashMap::new(),
        spine: Vec::new(),
    };
    let mut in_title = false;
    let mut in_creator = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => match e.local_name().as_ref() {
                b"title" => in_title = true,
                b"creator" => in_creator = true,
                b"item" => insert_manifest_item(e, &mut data.manifest),
                b"itemref" => push_spine_item(e, &mut data.spine),
                _ => {}
            },
            Ok(Event::Empty(ref e)) => match e.local_name().as_ref() {
                b"item" => insert_manifest_item(e, &mut data.manifest),
                b"itemref" => push_spine_item(e, &mut data.spine),
                _ => {}
            },
            Ok(Event::Text(e)) => {
                if in_title && data.title.is_none() {
                    if let Ok(t) = e.unescape() {
                        let clean = clean_text(&t);
                        if !clean.is_empty() {
                            data.title = Some(clean);
                        }
                    }
                } else if in_creator && data.author.is_none() {
                    if let Ok(a) = e.unescape() {
                        let clean = clean_text(&a);
                        if !clean.is_empty() {
                            data.author = Some(clean);
                        }
                    }
                }
            }
            Ok(Event::End(ref e)) => match e.local_name().as_ref() {
                b"title" => in_title = false,
                b"creator" => in_creator = false,
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(e) => return Err(ManweError::ParseError(format!("OPF XML error: {e}"))),
            _ => {}
        }
    }

    Ok(data)
}

fn insert_manifest_item(
    e: &quick_xml::events::BytesStart<'_>,
    manifest: &mut HashMap<String, String>,
) {
    let mut id = None;
    let mut href = None;
    for attr in e.attributes().flatten() {
        match attr.key.local_name().as_ref() {
            b"id" => id = Some(String::from_utf8_lossy(&attr.value).into_owned()),
            b"href" => href = Some(String::from_utf8_lossy(&attr.value).into_owned()),
            _ => {}
        }
    }
    if let (Some(i), Some(h)) = (id, href) {
        manifest.insert(i, h);
    }
}

fn push_spine_item(e: &quick_xml::events::BytesStart<'_>, spine: &mut Vec<String>) {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref() == b"idref" {
            spine.push(String::from_utf8_lossy(&attr.value).into_owned());
        }
    }
}

fn extract_xhtml_text(xhtml: &str) -> (Option<String>, String) {
    let mut reader = Reader::from_str(xhtml);
    let mut in_body = false;
    let mut skip_depth = 0usize;
    let mut in_heading = false;
    let mut first_heading: Option<String> = None;
    let mut heading_buf = String::new();
    let mut body_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let tag = e.local_name();
                match tag.as_ref() {
                    b"body" => in_body = true,
                    b"script" | b"style" | b"head" => skip_depth += 1,
                    b"h1" | b"h2" | b"h3" if in_body && skip_depth == 0 && first_heading.is_none() => {
                        in_heading = true;
                        heading_buf.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_body && skip_depth == 0 => {
                if let Ok(t) = e.unescape() {
                    if in_heading {
                        heading_buf.push_str(&t);
                    }
                    body_buf.push_str(&t);
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = e.local_name();
                match tag.as_ref() {
                    b"body" => in_body = false,
                    b"script" | b"style" | b"head" => skip_depth = skip_depth.saturating_sub(1),
                    b"h1" | b"h2" | b"h3" if in_heading => {
                        in_heading = false;
                        let h = clean_text(&heading_buf);
                        if !h.is_empty() {
                            first_heading = Some(h);
                        }
                        body_buf.push_str("\n\n");
                    }
                    b"p" | b"div" | b"li" | b"br" => body_buf.push_str("\n\n"),
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    (first_heading, clean_text(&body_buf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_minimal_epub() {
        let path = std::env::temp_dir().join("manwe_test_sample.epub");
        let file = File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);

        zip.start_file("META-INF/container.xml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#).unwrap();

        zip.start_file("OEBPS/content.opf", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Cronache di Manwe</dc:title><dc:creator>Autore Test</dc:creator></metadata><manifest><item id="ch1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="ch1"/></spine></package>"#).unwrap();

        zip.start_file("OEBPS/ch1.xhtml", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"<html><body><h1>Capitolo 1</h1><p>Nel mezzo del cammin.</p></body></html>"#).unwrap();
        zip.finish().unwrap();

        let doc = parse_epub(&path, "Fallback").unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(doc.title, "Cronache di Manwe");
        assert_eq!(doc.author.as_deref(), Some("Autore Test"));
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(doc.sections[0].title.as_deref(), Some("Capitolo 1"));
        assert!(doc.sections[0].text.contains("Nel mezzo del cammin."));
    }
}
