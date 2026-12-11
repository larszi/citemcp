use super::*;
use docintel_chunker::chunk_pages;
use docintel_core::chunk_id;

fn bb(x0: f32) -> Option<BBox> {
    Some(BBox {
        x0,
        y0: 0.,
        x1: x0 + 5.,
        y1: 10.,
    })
}

fn pdf_page(text: &str) -> PageText {
    let boxes = text
        .chars()
        .enumerate()
        .map(|(i, c)| if c == ' ' { None } else { bb(i as f32 * 5.) })
        .collect();
    PageText {
        page_no: 1,
        width_pt: 600.,
        height_pt: 800.,
        text: text.into(),
        boxes,
        source: TextSource::TextLayer,
        ocr_confidence: None,
    }
}

fn doc(id: &str, path: &str) -> DocumentRow {
    DocumentRow {
        id: id.into(),
        path: path.into(),
        hash: "h".into(),
        status: DocStatus::Ready,
        error: None,
        lang: Some("en".into()),
        meta: DocMeta {
            title: Some("T".into()),
            author: None,
            year: Some(2021),
        },
        page_count: 1,
    }
}

fn setup(pages: &[PageText]) -> (tempfile::TempDir, Store, Vec<Chunk>) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(&dir.path().join("db.sqlite")).unwrap();
    s.upsert_document(&doc("d1", "papers/a.pdf")).unwrap();
    let chunks = chunk_pages("d1", pages);
    s.replace_content("d1", pages, &chunks).unwrap();
    (dir, s, chunks)
}

fn count(s: &Store, table: &str) -> i64 {
    s.conn
        .lock()
        .unwrap()
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn roundtrip_page_and_chunk() {
    let p = pdf_page("Hello world");
    let (_d, s, chunks) = setup(std::slice::from_ref(&p));
    let got = s.page("d1", 1).unwrap().unwrap();
    assert_eq!(
        (got.page_no, got.width_pt, got.height_pt, &got.text),
        (1, 600., 800., &p.text)
    );
    assert_eq!(got.boxes, p.boxes);
    assert!(got.boxes[5].is_none());
    assert_eq!(got.source, p.source);
    assert_eq!(s.chunk(&chunks[0].id).unwrap().unwrap(), chunks[0]);
    assert!(s.page("d1", 2).unwrap().is_none());
    let d = s.document("d1").unwrap().unwrap();
    assert_eq!(
        (d.path.as_str(), d.status, d.meta.year),
        ("papers/a.pdf", DocStatus::Ready, Some(2021))
    );
    s.set_status("d1", DocStatus::Failed, Some("boom")).unwrap();
    let d = s.document("d1").unwrap().unwrap();
    assert_eq!(
        (d.status, d.error.as_deref()),
        (DocStatus::Failed, Some("boom"))
    );
    assert_eq!(s.documents().unwrap().len(), 1);
}

#[test]
fn citation_has_exact_quote_and_boxes() {
    let (_d, s, _) = setup(&[pdf_page("Hello world")]);
    let c = s.citation("d1", 1, 6, 11).unwrap();
    assert_eq!(c.quote, "world");
    assert_eq!(c.boxes.len(), 1);
    assert_eq!(c.boxes[0].x0, 30.);
    assert_eq!(
        (c.line, c.column, c.path.as_str()),
        (None, None, "papers/a.pdf")
    );
}

#[test]
fn citation_out_of_range_errors() {
    let (_d, s, _) = setup(&[pdf_page("Hello world")]);
    assert!(s.citation("d1", 1, 6, 12).is_err());
    assert!(s.citation("d1", 1, 7, 6).is_err());
    assert!(s.citation("d1", 2, 0, 1).is_err());
}

#[test]
fn text_file_citation_has_line_col() {
    let p = PageText {
        page_no: 1,
        width_pt: 0.,
        height_pt: 0.,
        text: "ab\ncd".into(),
        boxes: vec![],
        source: TextSource::PlainText,
        ocr_confidence: None,
    };
    let (_d, s, _) = setup(&[p]);
    let c = s.citation("d1", 1, 3, 5).unwrap();
    assert_eq!(
        (c.quote.as_str(), c.line, c.column),
        ("cd", Some(2), Some(1))
    );
    assert!(c.boxes.is_empty());
    assert_eq!(c.source, TextSource::PlainText);
}

#[test]
fn replace_content_is_idempotent() {
    let pages = [pdf_page("Hello world")];
    let (_d, s, chunks) = setup(&pages);
    s.replace_content("d1", &pages, &chunks).unwrap();
    assert_eq!(
        (
            count(&s, "pages"),
            count(&s, "char_boxes"),
            count(&s, "chunks")
        ),
        (1, 1, chunks.len() as i64)
    );
}

#[test]
fn delete_document_removes_everything() {
    let (_d, s, _) = setup(&[pdf_page("Hello world")]);
    s.delete_document("d1").unwrap();
    assert!(s.document("d1").unwrap().is_none());
    for t in ["documents", "pages", "char_boxes", "chunks"] {
        assert_eq!(count(&s, t), 0, "{t}");
    }
}

#[test]
fn neighbours_returns_context() {
    let mk = |n: u32, seq: u32| Chunk {
        id: chunk_id("d1", n, seq),
        doc_id: "d1".into(),
        page_no: n,
        seq,
        page_char_start: 0,
        page_char_end: 1,
        text: "x".into(),
    };
    let chunks: Vec<Chunk> = vec![mk(1, 0), mk(1, 1), mk(2, 0), mk(2, 1), mk(3, 0)];
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(&dir.path().join("db")).unwrap();
    s.upsert_document(&doc("d1", "a.pdf")).unwrap();
    s.replace_content("d1", &[], &chunks).unwrap();
    let ids = |v: Vec<Chunk>| v.into_iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(
        ids(s.neighbours("d1:2:0", 1).unwrap()),
        ids(chunks[1..4].to_vec())
    );
    assert_eq!(
        ids(s.neighbours("d1:1:0", 2).unwrap()),
        ids(chunks[0..3].to_vec())
    );
    assert!(s.neighbours("nope", 1).unwrap().is_empty());
}

#[test]
fn open_sets_wal_and_user_version() {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(&dir.path().join("db")).unwrap();
    let c = s.conn.lock().unwrap();
    let v: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    let m: String = c
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!((v, m.as_str()), (Store::INDEX_VERSION, "wal"));
}

#[test]
fn store_is_send_sync() {
    fn f<T: Send + Sync>() {}
    f::<Store>();
}
