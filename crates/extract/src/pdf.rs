//! PDF text extraction with per-char boxes via pdfium-render.

use std::path::Path;

use citemcp_core::{BBox, DocMeta, ExtractedDoc, PageText, TextSource};
use pdfium_render::prelude::*;

use crate::ExtractError;

/// Per-page extraction diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfPageReport {
    pub page_no: u32,
    pub needs_ocr: bool,
}

fn pdf_err(e: impl std::fmt::Display) -> ExtractError {
    ExtractError::Pdf(e.to_string())
}

/// Directories searched for libpdfium, in order: `PDFIUM_DYNAMIC_LIB_PATH`, the
/// directory of the running executable (release archives ship the library next to
/// the binary), then the current directory. The system library path is the last resort.
fn pdfium_dirs(env: Option<String>, exe: Option<std::path::PathBuf>) -> Vec<String> {
    let mut dirs: Vec<String> = env.into_iter().collect();
    if let Some(dir) = exe.as_deref().and_then(std::path::Path::parent) {
        dirs.push(dir.to_string_lossy().into_owned());
    }
    dirs.push("./".into());
    dirs
}

fn bind() -> Result<Pdfium, ExtractError> {
    let dirs = pdfium_dirs(
        std::env::var("PDFIUM_DYNAMIC_LIB_PATH").ok(),
        std::env::current_exe().ok(),
    );
    let bound = dirs
        .iter()
        .map(|d| Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(d)))
        .find(|r| {
            matches!(
                r,
                Ok(_) | Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized)
            )
        })
        .unwrap_or_else(Pdfium::bind_to_system_library);
    match bound {
        Ok(b) => Ok(Pdfium::new(b)),
        // Bindings are a process-wide singleton; `default()` re-attaches to them.
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(e) => Err(pdf_err(e)),
    }
}

/// A page needs OCR if it has < 20 non-whitespace chars or > 30 % unmapped chars.
pub fn needs_ocr(page: &PageText, unmapped: usize) -> bool {
    let total = page.text.chars().count();
    let visible = page.text.chars().filter(|c| !c.is_whitespace()).count();
    visible < 20 || unmapped * 10 > 3 * total
}

fn year_from_pdf_date(s: &str) -> Option<i32> {
    let rest = &s[s.find("D:")? + 2..];
    let digits: String = rest.chars().take(4).collect();
    (digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

fn meta_str(doc: &PdfDocument, tag: PdfDocumentMetadataTagType) -> Option<String> {
    doc.metadata()
        .get(tag)
        .map(|t| t.value().trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Extract all pages of a PDF text layer, with one box per output char.
pub fn extract_pdf(path: &Path) -> Result<(ExtractedDoc, Vec<PdfPageReport>), ExtractError> {
    let pdfium = bind()?;
    let doc = pdfium.load_pdf_from_file(path, None).map_err(pdf_err)?;
    let meta = DocMeta {
        title: meta_str(&doc, PdfDocumentMetadataTagType::Title),
        author: meta_str(&doc, PdfDocumentMetadataTagType::Author),
        year: doc
            .metadata()
            .get(PdfDocumentMetadataTagType::CreationDate)
            .and_then(|t| year_from_pdf_date(t.value())),
    };

    let mut pages = Vec::new();
    let mut reports = Vec::new();
    for (i, page) in doc.pages().iter().enumerate() {
        let page_no = i as u32 + 1;
        let height = page.height().value;
        let ptext = page.text().map_err(pdf_err)?;
        let mut text = String::new();
        let mut boxes: Vec<Option<BBox>> = Vec::new();
        let mut unmapped = 0usize;
        let mut prev_cr = false;
        for ch in ptext.chars().iter() {
            let Some(c) = ch.unicode_char() else { continue };
            if ch.has_unicode_map_error().unwrap_or(false) {
                unmapped += 1;
            }
            let generated = ch.is_generated().unwrap_or(false);
            if c == '\r' || c == '\n' {
                // "\r\n" (or a lone \r / \n) becomes a single synthetic '\n'.
                let skip = c == '\n' && prev_cr;
                prev_cr = c == '\r';
                if !skip {
                    text.push('\n');
                    boxes.push(None);
                }
                continue;
            }
            prev_cr = false;
            let bbox = if generated {
                None
            } else {
                ch.loose_bounds().ok().map(|r| BBox {
                    x0: r.left().value,
                    y0: height - r.top().value,
                    x1: r.right().value,
                    y1: height - r.bottom().value,
                })
            };
            text.push(c);
            boxes.push(bbox);
        }
        let pt = PageText {
            page_no,
            width_pt: page.width().value,
            height_pt: height,
            text,
            boxes,
            source: TextSource::TextLayer,
            ocr_confidence: None,
        };
        reports.push(PdfPageReport {
            page_no,
            needs_ocr: needs_ocr(&pt, unmapped),
        });
        pages.push(pt);
    }
    Ok((ExtractedDoc { meta, pages }, reports))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdfium_dirs_order_env_exe_cwd() {
        let dirs = pdfium_dirs(
            Some("/opt/pdfium/lib".into()),
            Some("/usr/local/bin/citemcp".into()),
        );
        assert_eq!(dirs, vec!["/opt/pdfium/lib", "/usr/local/bin", "./"]);
    }

    #[test]
    fn pdfium_dirs_without_env() {
        let dirs = pdfium_dirs(None, Some("/srv/citemcp/citemcp".into()));
        assert_eq!(dirs, vec!["/srv/citemcp", "./"]);
    }

    fn page(text: &str) -> PageText {
        PageText {
            page_no: 1,
            width_pt: 1.,
            height_pt: 1.,
            text: text.into(),
            boxes: vec![None; text.chars().count()],
            source: TextSource::TextLayer,
            ocr_confidence: None,
        }
    }

    #[test]
    fn needs_ocr_thresholds() {
        let t = "abcdefghij klmnopqrst"; // 20 visible, 21 total
        assert!(!needs_ocr(&page(t), 0));
        assert!(needs_ocr(&page("abcdefghij klmnopqrs"), 0)); // 19 visible
        assert!(!needs_ocr(&page(t), 6)); // 60 > 63 false
        assert!(needs_ocr(&page(t), 7)); // 70 > 63
    }

    #[test]
    fn year_parsing() {
        assert_eq!(year_from_pdf_date("D:20230115120000Z"), Some(2023));
        assert_eq!(year_from_pdf_date("2023"), None);
        assert_eq!(year_from_pdf_date("D:20x3"), None);
    }
}
