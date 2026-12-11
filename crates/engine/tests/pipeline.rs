mod common;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;

use docintel_core::doc_id_for;
use docintel_engine::Engine;
use docintel_scanner::{scan, KnownDoc};
use docintel_store::DocStatus;

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

fn known_of(entries: &[(&str, &str)]) -> HashMap<String, KnownDoc> {
    entries
        .iter()
        .map(|(path, hash)| {
            (
                doc_id_for(path),
                KnownDoc {
                    path: path.to_string(),
                    hash: hash.to_string(),
                },
            )
        })
        .collect()
}

fn rels(diff: &docintel_scanner::ScanDiff) -> Vec<String> {
    let mut v: Vec<String> = diff
        .new_or_changed
        .iter()
        .map(|f| f.rel_path.clone())
        .collect();
    v.sort();
    v
}

#[test]
fn scan_finds_supported_files_and_skips_index_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "a.txt", "alpha");
    write(root, "sub/b.MD", "beta");
    common::make_pdf(&root.join("sub/c.pdf"), &["gamma"]);
    write(root, "ignored.docx", "x");
    write(root, ".hidden/d.txt", "x");
    write(root, ".e.txt", "x");
    write(root, "idx/f.txt", "x");
    let diff = scan(root, &root.join("idx"), &HashMap::new()).unwrap();
    assert_eq!(rels(&diff), vec!["a.txt", "sub/b.MD", "sub/c.pdf"]);
    assert!(diff.deleted.is_empty());
    let a = diff
        .new_or_changed
        .iter()
        .find(|f| f.rel_path == "a.txt")
        .unwrap();
    assert_eq!(a.abs_path, root.join("a.txt"));
    assert_eq!(a.hash, blake3::hash(b"alpha").to_hex().to_string());
}

#[test]
fn scan_reports_changed_and_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "same.txt", "same");
    write(root, "changed.txt", "new content");
    let known = known_of(&[
        ("same.txt", blake3::hash(b"same").to_hex().as_ref()),
        ("changed.txt", "oldhash"),
        ("gone.txt", "h"),
    ]);
    let diff = scan(root, &root.join("idx"), &known).unwrap();
    assert_eq!(rels(&diff), vec!["changed.txt"]);
    assert_eq!(diff.deleted, vec![doc_id_for("gone.txt")]);
}

#[test]
fn full_scan_indexes_and_search_finds() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "a.txt", "Schadensersatzpflicht des Herstellers");
    common::make_pdf(&root.join("b.pdf"), &[
        "Liability for damages caused by defective products is governed by the law of the country where the harm occurred.",
    ]);
    let engine = Engine::open(&root, &tmp.path().join("idx")).unwrap();
    engine.run_full_scan(2).unwrap();

    let docs = engine.store.documents().unwrap();
    assert_eq!(docs.len(), 2);
    assert!(
        docs.iter().all(|d| d.status == DocStatus::Ready),
        "{docs:?}"
    );
    let b = docs.iter().find(|d| d.path == "b.pdf").unwrap();
    assert_eq!(b.lang.as_deref(), Some("text_en"));
    assert_eq!(engine.progress.total.load(Ordering::SeqCst), 2);
    assert_eq!(engine.progress.done.load(Ordering::SeqCst), 2);
    assert_eq!(engine.progress.failed.load(Ordering::SeqCst), 0);
    assert!(!engine.progress.running.load(Ordering::SeqCst));

    let hits = engine
        .index
        .search(&["damage".to_string()], 10, 0, None)
        .unwrap();
    let b_id = doc_id_for("b.pdf");
    let hit = hits
        .iter()
        .find(|h| h.doc_id == b_id)
        .expect("hit in b.pdf");
    let chunk = engine.store.chunk(&hit.chunk_id).unwrap().unwrap();
    let (s, e) = hit.spans[0];
    let cit = engine
        .store
        .citation(
            &b_id,
            chunk.page_no,
            chunk.page_char_start + s,
            chunk.page_char_start + e,
        )
        .unwrap();
    assert!(!cit.boxes.is_empty());
    assert_eq!(cit.quote, "damages");
}

#[test]
fn corrupt_file_marked_failed_others_ready() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "good.txt", "perfectly fine text");
    write(&root, "bad.pdf", "this is not a pdf");
    let engine = Engine::open(&root, &tmp.path().join("idx")).unwrap();
    engine.run_full_scan(2).unwrap();

    let bad = engine
        .store
        .document(&doc_id_for("bad.pdf"))
        .unwrap()
        .unwrap();
    assert_eq!(bad.status, DocStatus::Failed);
    assert!(bad.error.as_deref().is_some_and(|e| !e.is_empty()));
    let good = engine
        .store
        .document(&doc_id_for("good.txt"))
        .unwrap()
        .unwrap();
    assert_eq!(good.status, DocStatus::Ready);
    assert_eq!(engine.progress.failed.load(Ordering::SeqCst), 1);
    assert_eq!(engine.progress.done.load(Ordering::SeqCst), 2);

    // Failed docs are retried on the next scan (and fail again); Ready ones are not.
    engine.run_full_scan(2).unwrap();
    assert_eq!(engine.progress.total.load(Ordering::SeqCst), 1);
    assert_eq!(engine.progress.failed.load(Ordering::SeqCst), 1);
}

#[test]
fn rescan_after_delete_removes_doc() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "keep.txt", "keeper words");
    write(&root, "drop.txt", "vanishing words");
    let engine = Engine::open(&root, &tmp.path().join("idx")).unwrap();
    engine.run_full_scan(1).unwrap();
    assert_eq!(engine.store.documents().unwrap().len(), 2);

    fs::remove_file(root.join("drop.txt")).unwrap();
    engine.run_full_scan(1).unwrap();
    let docs = engine.store.documents().unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].path, "keep.txt");
    let hits = engine
        .index
        .search(&["vanishing".to_string()], 10, 0, None)
        .unwrap();
    assert!(hits.is_empty());
    assert_eq!(engine.index.num_chunks(), 1);
}

/// Set unix permissions; returns false if they are not enforced (e.g. running as root).
#[cfg(unix)]
fn restrict(path: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    if path.is_dir() {
        fs::read_dir(path).is_err()
    } else {
        fs::File::open(path).is_err()
    }
}

#[cfg(unix)]
fn unrestrict(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if path.is_dir() { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[test]
fn scan_skips_unreadable_entries_and_continues() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "ok.txt", "fine");
    write(root, "locked.txt", "secret");
    write(root, "closed/inner.txt", "hidden");
    let enforced = restrict(&root.join("locked.txt"), 0o000);
    let enforced = restrict(&root.join("closed"), 0o000) && enforced;
    let result = scan(root, &root.join("idx"), &HashMap::new());
    unrestrict(&root.join("closed"));
    unrestrict(&root.join("locked.txt"));
    if !enforced {
        eprintln!("permissions not enforced (root?), skipping assertions");
        return;
    }
    assert_eq!(rels(&result.unwrap()), vec!["ok.txt"]);
}

#[cfg(unix)]
#[test]
fn known_docs_under_unreadable_entries_are_not_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "locked.txt", "secret");
    write(root, "closed/sub/inner.txt", "hidden");
    let known = known_of(&[
        ("locked.txt", "h1"),
        ("closed/sub/inner.txt", "h2"),
        ("closedness.txt", "h3"),
    ]);
    let enforced = restrict(&root.join("locked.txt"), 0o000);
    let enforced = restrict(&root.join("closed"), 0o000) && enforced;
    let result = scan(root, &root.join("idx"), &known);
    unrestrict(&root.join("closed"));
    unrestrict(&root.join("locked.txt"));
    if !enforced {
        eprintln!("permissions not enforced (root?), skipping assertions");
        return;
    }
    let diff = result.unwrap();
    assert!(diff.new_or_changed.is_empty());
    assert_eq!(diff.deleted, vec![doc_id_for("closedness.txt")]);
}

#[test]
fn scan_fails_if_root_unreadable() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("nope");
    assert!(scan(&missing, &tmp.path().join("idx"), &HashMap::new()).is_err());
}

#[test]
fn interrupted_and_failed_docs_are_reindexed() {
    use docintel_core::DocMeta;
    use docintel_store::DocumentRow;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    write(&root, "interrupted.txt", "unterbrochene Indexierung");
    write(&root, "failed.txt", "fehlgeschlagene Verarbeitung");
    let engine = Engine::open(&root, &tmp.path().join("idx")).unwrap();
    for (rel, content, status) in [
        (
            "interrupted.txt",
            "unterbrochene Indexierung",
            DocStatus::Indexing,
        ),
        (
            "failed.txt",
            "fehlgeschlagene Verarbeitung",
            DocStatus::Failed,
        ),
    ] {
        engine
            .store
            .upsert_document(&DocumentRow {
                id: doc_id_for(rel),
                path: rel.to_string(),
                hash: blake3::hash(content.as_bytes()).to_hex().to_string(),
                status,
                error: None,
                lang: None,
                meta: DocMeta::default(),
                page_count: 0,
            })
            .unwrap();
    }
    engine.run_full_scan(2).unwrap();
    assert_eq!(engine.progress.total.load(Ordering::SeqCst), 2);
    for (rel, word) in [
        ("interrupted.txt", "unterbrochene"),
        ("failed.txt", "fehlgeschlagene"),
    ] {
        let d = engine.store.document(&doc_id_for(rel)).unwrap().unwrap();
        assert_eq!(d.status, DocStatus::Ready, "{rel}");
        let hits = engine
            .index
            .search(&[word.to_string()], 10, 0, None)
            .unwrap();
        assert!(hits.iter().any(|h| h.doc_id == doc_id_for(rel)), "{rel}");
    }
}

#[test]
fn cancelled_scan_stops_early_and_next_start_completes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let idx = tmp.path().join("idx");
    for i in 0..50 {
        write(&root, &format!("f{i}.txt"), &format!("dokument nummer {i}"));
    }
    {
        let engine = Engine::open(&root, &idx).unwrap();
        engine.cancel();
        engine.run_full_scan(2).unwrap();
        assert_eq!(engine.progress.total.load(Ordering::SeqCst), 50);
        assert!(engine.progress.done.load(Ordering::SeqCst) < 50);
        assert!(!engine.progress.running.load(Ordering::SeqCst));
    }
    // Next start (fresh engine) indexes everything that was skipped.
    let engine = Engine::open(&root, &idx).unwrap();
    engine.run_full_scan(2).unwrap();
    let docs = engine.store.documents().unwrap();
    assert_eq!(docs.len(), 50);
    assert!(docs.iter().all(|d| d.status == DocStatus::Ready));
}
