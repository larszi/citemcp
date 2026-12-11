mod common;

use docintel_extract::{extract, extract_pdf, ExtractError};

#[test]
fn extracts_text_and_aligned_boxes() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.pdf");
    common::make_pdf(&p, &["Liability for damages applies."]);
    let doc = extract(&p).unwrap();
    assert_eq!(doc.pages.len(), 1);
    let page = &doc.pages[0];
    assert!(page.text.contains("Liability"), "text: {:?}", page.text);
    assert_eq!(page.boxes.len(), page.text.chars().count());
    let i = page.text.chars().position(|c| c == 'L').unwrap();
    let b = page.boxes[i].expect("box for 'L'");
    assert!(0. < b.x0 && b.x0 < b.x1, "{b:?}");
    assert!(b.y0 < b.y1, "{b:?}");
    assert!(
        b.y0 < page.height_pt / 2.,
        "{b:?} height {}",
        page.height_pt
    );
}

#[test]
fn two_pages_numbered_from_one() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("b.pdf");
    common::make_pdf(&p, &["First page text here.", "Second page text here."]);
    let (doc, reports) = extract_pdf(&p).unwrap();
    let nos: Vec<u32> = doc.pages.iter().map(|p| p.page_no).collect();
    assert_eq!(nos, vec![1, 2]);
    let rnos: Vec<u32> = reports.iter().map(|r| r.page_no).collect();
    assert_eq!(rnos, vec![1, 2]);
}

#[test]
fn empty_page_needs_ocr() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("c.pdf");
    common::make_pdf(&p, &[""]);
    let (_, reports) = extract_pdf(&p).unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].needs_ocr);
}

#[test]
fn corrupt_pdf_is_error() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("d.pdf");
    std::fs::write(&p, b"%PDF-garbage").unwrap();
    assert!(matches!(extract_pdf(&p), Err(ExtractError::Pdf(_))));
}
