//! Self-contained test helper: builds small text PDFs with pdfium-render.

use std::path::Path;

use pdfium_render::prelude::*;

fn bind() -> Pdfium {
    let dir = std::env::var("PDFIUM_DYNAMIC_LIB_PATH").unwrap_or_else(|_| "./".into());
    match Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir))
        .or_else(|_| Pdfium::bind_to_system_library())
    {
        Ok(b) => Pdfium::new(b),
        // Bindings are a process-wide singleton; reuse them when already initialised.
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Pdfium::default(),
        Err(e) => panic!("cannot load pdfium: {e}"),
    }
}

/// Write a PDF to `path` with one A4 page per entry in `pages`, each text at (72, 700) pt.
pub fn make_pdf(path: &Path, pages: &[&str]) {
    let pdfium = bind();
    let mut doc = pdfium.create_new_pdf().expect("create pdf");
    let font = doc.fonts_mut().helvetica();
    for text in pages {
        let mut page = doc
            .pages_mut()
            .create_page_at_end(PdfPagePaperSize::a4())
            .expect("create page");
        if !text.is_empty() {
            page.objects_mut()
                .create_text_object(
                    PdfPoints::new(72.),
                    PdfPoints::new(700.),
                    *text,
                    font,
                    PdfPoints::new(12.),
                )
                .expect("create text");
        }
    }
    doc.save_to_file(path).expect("save pdf");
}
