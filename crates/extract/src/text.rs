use std::path::Path;

use docintel_core::{DocMeta, ExtractedDoc, PageText, TextSource};

use crate::ExtractError;

/// Read a plain-text or markdown file as a single page (lossy UTF-8).
pub(crate) fn extract_text(path: &Path, markdown: bool) -> Result<ExtractedDoc, ExtractError> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let stem = || path.file_stem().map(|s| s.to_string_lossy().into_owned());
    let title = markdown.then(|| md_heading(&text)).flatten().or_else(stem);
    let n = text.chars().count();
    Ok(ExtractedDoc {
        meta: DocMeta {
            title,
            ..Default::default()
        },
        pages: vec![PageText {
            page_no: 1,
            width_pt: 0.0,
            height_pt: 0.0,
            text,
            boxes: vec![None; n],
            source: TextSource::PlainText,
            ocr_confidence: None,
        }],
    })
}

fn md_heading(text: &str) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.lines().find(|l| !l.trim().is_empty())?;
    first
        .strip_prefix("# ")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use docintel_core::TextSource;

    use crate::ExtractError;

    #[test]
    fn reads_txt_as_single_page() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.txt");
        std::fs::write(&p, "Hallo Welt\nzweite Zeile").unwrap();
        let doc = crate::extract(&p).unwrap();
        assert_eq!(doc.pages.len(), 1);
        let pg = &doc.pages[0];
        assert_eq!(pg.text, "Hallo Welt\nzweite Zeile");
        assert_eq!(pg.boxes.len(), pg.text.chars().count());
        assert_eq!(pg.source, TextSource::PlainText);
        assert_eq!(doc.meta.title.as_deref(), Some("a"));
    }

    #[test]
    fn md_title_from_heading() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("notes.MD");
        std::fs::write(&p, "\n# Titel\ntext").unwrap();
        let doc = crate::extract(&p).unwrap();
        assert_eq!(doc.meta.title.as_deref(), Some("Titel"));
    }

    #[test]
    fn md_title_from_heading_after_bom() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("bom.md");
        std::fs::write(&p, "\u{feff}# Titel\ntext").unwrap();
        let doc = crate::extract(&p).unwrap();
        assert_eq!(doc.meta.title.as_deref(), Some("Titel"));
        assert_eq!(doc.pages[0].text, "\u{feff}# Titel\ntext");
    }

    #[test]
    fn md_without_heading_uses_stem() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("notes.md");
        std::fs::write(&p, "plain\n# later").unwrap();
        let doc = crate::extract(&p).unwrap();
        assert_eq!(doc.meta.title.as_deref(), Some("notes"));
    }

    #[test]
    fn invalid_utf8_is_lossy() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.txt");
        std::fs::write(&p, b"a\xffb").unwrap();
        let doc = crate::extract(&p).unwrap();
        assert_eq!(doc.pages[0].text, "a\u{FFFD}b");
        assert_eq!(doc.pages[0].boxes.len(), 3);
    }

    #[test]
    fn line_col_is_one_based() {
        assert_eq!(crate::line_col("ab\ncd", 3), (2, 1));
        assert_eq!(crate::line_col("ab\ncd", 1), (1, 2));
    }

    #[test]
    fn unsupported_extension() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.docx");
        std::fs::write(&p, "x").unwrap();
        assert!(matches!(crate::extract(&p), Err(ExtractError::Unsupported)));
    }
}
