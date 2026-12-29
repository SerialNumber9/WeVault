use base64::Engine;
use encoding_rs::{GB18030, UTF_16BE, UTF_16LE};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const MAX_INDEX_FILE_BYTES: u64 = 20 * 1024 * 1024; // 20 MB cap for content indexing
const MAX_PLAIN_READ_BYTES: usize = 256 * 1024; // 256 KB read cap for plain text
const MAX_IMAGE_PREVIEW_BYTES: u64 = 8 * 1024 * 1024; // 8 MB cap for inline image preview

/// Extracts searchable plain text from TXT/MD/CSV/JSON/XML/DOCX/XLSX/PPTX/PDF files.
/// Never panics on malformed documents.
pub fn extract_text_for_index(path: &Path, ext: &str, max_chars: usize) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_INDEX_FILE_BYTES {
        return None;
    }

    let ext_lower = ext.to_ascii_lowercase();
    let raw = match ext_lower.as_str() {
        "txt" | "md" | "csv" | "tsv" | "json" | "xml" | "html" | "htm" | "log" | "yaml" | "yml"
        | "toml" | "ini" => extract_plain_text(path),
        "docx" => extract_ooxml_text(path, &["word/document.xml"], b"w:t"),
        "xlsx" => extract_xlsx_text(path),
        "pptx" => extract_pptx_text(path),
        "pdf" => extract_pdf_text(path),
        _ => None,
    }?;

    let cleaned = normalize_extracted_text(&raw, max_chars);
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

fn extract_plain_text(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(MAX_PLAIN_READ_BYTES as u64)
        .read_to_end(&mut buf)
        .ok()?;

    if buf.is_empty() {
        return None;
    }

    // Handle UTF-8 BOM
    if buf.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Some(String::from_utf8_lossy(&buf[3..]).into_owned());
    }
    // Handle UTF-16 BOM
    if buf.starts_with(&[0xFF, 0xFE]) {
        let (cow, _, _) = UTF_16LE.decode(&buf[2..]);
        return Some(cow.into_owned());
    }
    if buf.starts_with(&[0xFE, 0xFF]) {
        let (cow, _, _) = UTF_16BE.decode(&buf[2..]);
        return Some(cow.into_owned());
    }

    // Try strict UTF-8 first; fall back to GB18030 for legacy Chinese Windows files
    match std::str::from_utf8(&buf) {
        Ok(s) => Some(s.to_string()),
        Err(_) => {
            let (cow, _, _) = GB18030.decode(&buf);
            Some(cow.into_owned())
        }
    }
}

fn extract_ooxml_text(path: &Path, entry_names: &[&str], tag_name: &[u8]) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut out = String::new();

    for name in entry_names {
        if let Ok(mut entry) = archive.by_name(name) {
            let mut xml = String::new();
            if entry.read_to_string(&mut xml).is_ok() {
                collect_xml_tag_text(&xml, tag_name, &mut out);
                out.push('\n');
            }
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn extract_xlsx_text(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut out = String::new();

    // Shared strings table holds almost all Excel text cells
    if let Ok(mut entry) = archive.by_name("xl/sharedStrings.xml") {
        let mut xml = String::new();
        if entry.read_to_string(&mut xml).is_ok() {
            collect_xml_tag_text(&xml, b"t", &mut out);
        }
    }

    // Also inspect up to first 6 worksheets for inline strings / numeric values
    let sheet_names: Vec<String> = (0..archive.len())
        .filter_map(|i| {
            let name = archive.by_index(i).ok()?.name().to_string();
            if name.starts_with("xl/worksheets/sheet") && name.ends_with(".xml") {
                Some(name)
            } else {
                None
            }
        })
        .take(6)
        .collect();

    for name in sheet_names {
        if let Ok(mut entry) = archive.by_name(&name) {
            let mut xml = String::new();
            if entry.read_to_string(&mut xml).is_ok() {
                collect_xml_tag_text(&xml, b"t", &mut out);
            }
        }
    }

    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn extract_pptx_text(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut slide_names: Vec<String> = (0..archive.len())
        .filter_map(|i| {
            let name = archive.by_index(i).ok()?.name().to_string();
            if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    slide_names.sort();

    let mut out = String::new();
    for name in slide_names.into_iter().take(60) {
        if let Ok(mut entry) = archive.by_name(&name) {
            let mut xml = String::new();
            if entry.read_to_string(&mut xml).is_ok() {
                collect_xml_tag_text(&xml, b"a:t", &mut out);
                out.push('\n');
            }
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn collect_xml_tag_text(xml: &str, target_tag: &[u8], out: &mut String) {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut inside = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                if e.name().as_ref() == target_tag {
                    inside = true;
                }
            }
            Ok(Event::End(ref e)) => {
                if e.name().as_ref() == target_tag {
                    inside = false;
                    out.push(' ');
                }
            }
            Ok(Event::Text(e)) if inside => {
                if let Ok(decoded) = e.unescape() {
                    out.push_str(&decoded);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
        if out.len() > 120_000 {
            break;
        }
    }
}

fn extract_pdf_text(path: &Path) -> Option<String> {
    let path_owned = path.to_path_buf();
    std::panic::catch_unwind(move || {
        let doc = lopdf::Document::load(&path_owned).ok()?;
        let pages: Vec<u32> = doc.get_pages().keys().copied().take(25).collect();
        if pages.is_empty() {
            return None;
        }
        let text = doc.extract_text(&pages).ok()?;
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    })
    .ok()
    .flatten()
}

fn normalize_extracted_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars * 2));
    let mut last_was_space = true;
    let mut count = 0usize;

    for ch in raw.chars() {
        if count >= max_chars {
            break;
        }
        if ch == '\0' || (ch.is_control() && ch != '\n' && ch != '\t') {
            continue;
        }
        if ch.is_whitespace() {
            if !last_was_space {
                out.push(if ch == '\n' { '\n' } else { ' ' });
                last_was_space = true;
                count += 1;
            }
        } else {
            out.push(ch);
            last_was_space = false;
            count += 1;
        }
    }
    out.trim().to_string()
}

/// Generates an inline preview payload for the Inspector Drawer.
/// Returns `(kind, content, truncated)`.
pub fn build_file_preview(
    path: &Path,
    ext: &str,
    cached_text: Option<&str>,
) -> (String, Option<String>, bool) {
    let ext_lower = ext.to_ascii_lowercase();
    let image_mime = match ext_lower.as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    };

    if let Some(mime) = image_mime {
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.len() > 0 && meta.len() <= MAX_IMAGE_PREVIEW_BYTES {
                if let Ok(bytes) = std::fs::read(path) {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                    return (
                        "image".to_string(),
                        Some(format!("data:{};base64,{}", mime, b64)),
                        false,
                    );
                }
            }
        }
        return ("none".to_string(), None, false);
    }

    const PREVIEW_LIMIT: usize = 6000;
    if let Some(cached) = cached_text.filter(|s| !s.trim().is_empty()) {
        let total_chars = cached.chars().count();
        let text: String = cached.chars().take(PREVIEW_LIMIT).collect();
        return ("text".to_string(), Some(text), total_chars > PREVIEW_LIMIT);
    }

    if let Some(fresh) = extract_text_for_index(path, &ext_lower, PREVIEW_LIMIT + 1) {
        let total_chars = fresh.chars().count();
        let text: String = fresh.chars().take(PREVIEW_LIMIT).collect();
        return ("text".to_string(), Some(text), total_chars > PREVIEW_LIMIT);
    }

    ("none".to_string(), None, false)
}
