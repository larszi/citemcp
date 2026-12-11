//! docintel-extract: see docs/superpowers/specs/2026-12-11-docintel-design.md section 3.

use std::path::Path;

pub use docintel_core::line_col;
use docintel_core::ExtractedDoc;

mod pdf;
mod text;

pub use pdf::{extract_pdf, needs_ocr, PdfPageReport};

#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    #[error("unsupported file type")]
    Unsupported,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("pdf: {0}")]
    Pdf(String),
}

/// Extract text from `path`, dispatching by (case-insensitive) extension.
pub fn extract(path: &Path) -> Result<ExtractedDoc, ExtractError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("txt") => text::extract_text(path, false),
        Some("md") => text::extract_text(path, true),
        Some("pdf") => extract_pdf(path).map(|(doc, _)| doc),
        _ => Err(ExtractError::Unsupported),
    }
}
