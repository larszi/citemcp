//! docintel-engine: indexing pipeline: scan -> extract -> chunk -> store -> index.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Context};
use docintel_chunker::chunk_pages;
use docintel_core::{doc_id_for, DocMeta};
use docintel_extract::extract;
use docintel_index::{analyzer_for, analyzers::FALLBACK, IndexedChunk, SearchIndex};
use docintel_scanner::{scan, FoundFile, KnownDoc};
use docintel_store::{DocStatus, DocumentRow, Store};
use rayon::prelude::*;

/// Number of leading chars used for language detection.
const LANG_SAMPLE_CHARS: usize = 20_000;
const LANG_MIN_CONFIDENCE: f64 = 0.5;

#[derive(Default, Debug)]
pub struct Progress {
    pub total: AtomicUsize,
    pub done: AtomicUsize,
    pub failed: AtomicUsize,
    pub running: AtomicBool,
}

pub struct Engine {
    pub root: PathBuf,
    pub index_dir: PathBuf,
    pub store: Store,
    pub index: SearchIndex,
    pub progress: Progress,
    /// Set by [`Engine::cancel`]; scans skip documents not yet started.
    cancelled: AtomicBool,
}

/// Resets `running` on drop so it is cleared on every exit path.
struct RunningGuard<'a>(&'a AtomicBool);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn detect_lang(text: &str) -> &'static str {
    let sample: String = text.chars().take(LANG_SAMPLE_CHARS).collect();
    match whatlang::detect(&sample) {
        Some(info) if info.is_reliable() || info.confidence() >= LANG_MIN_CONFIDENCE => {
            analyzer_for(info.lang())
        }
        _ => FALLBACK,
    }
}

impl Engine {
    /// Open the store at `index_dir/store.sqlite` and the index at `index_dir/tantivy/`.
    pub fn open(root: &Path, index_dir: &Path) -> anyhow::Result<Arc<Engine>> {
        std::fs::create_dir_all(index_dir)
            .with_context(|| format!("create {}", index_dir.display()))?;
        let store = Store::open(&index_dir.join("store.sqlite"))?;
        let index = SearchIndex::open_or_create(&index_dir.join("tantivy"))?;
        Ok(Arc::new(Engine {
            root: root.to_path_buf(),
            index_dir: index_dir.to_path_buf(),
            store,
            index,
            progress: Progress::default(),
            cancelled: AtomicBool::new(false),
        }))
    }

    /// Ask running and future scans to stop: documents not yet started are
    /// skipped (and re-indexed on the next start); in-flight ones finish.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Index one file. On failure the document is recorded as `Failed` with the
    /// error message, its stale content is removed, and the error is returned.
    pub fn index_file(&self, f: &FoundFile) -> anyhow::Result<()> {
        let doc_id = doc_id_for(&f.rel_path);
        let result = catch_unwind(AssertUnwindSafe(|| self.try_index(&doc_id, f)))
            .unwrap_or_else(|_| Err(anyhow!("panic while indexing {}", f.rel_path)));
        if let Err(e) = &result {
            let msg = format!("{e:#}");
            let row = DocumentRow {
                id: doc_id.clone(),
                path: f.rel_path.clone(),
                hash: f.hash.clone(),
                status: DocStatus::Failed,
                error: Some(msg),
                lang: None,
                meta: DocMeta::default(),
                page_count: 0,
            };
            self.store.upsert_document(&row)?;
            self.store.replace_content(&doc_id, &[], &[])?;
            self.index.delete_document(&doc_id)?;
        }
        result
    }

    fn try_index(&self, doc_id: &str, f: &FoundFile) -> anyhow::Result<()> {
        let mut row = DocumentRow {
            id: doc_id.to_string(),
            path: f.rel_path.clone(),
            hash: f.hash.clone(),
            status: DocStatus::Indexing,
            error: None,
            lang: None,
            meta: DocMeta::default(),
            page_count: 0,
        };
        self.store.upsert_document(&row)?;

        let doc = extract(&f.abs_path).with_context(|| format!("extract {}", f.rel_path))?;
        let full: String = doc
            .pages
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let lang = detect_lang(&full);
        let chunks = chunk_pages(doc_id, &doc.pages);
        self.store.replace_content(doc_id, &doc.pages, &chunks)?;
        let indexed: Vec<IndexedChunk> = chunks
            .iter()
            .map(|chunk| IndexedChunk {
                chunk,
                path: &f.rel_path,
                lang,
            })
            .collect();
        self.index.replace_document(doc_id, &indexed)?;

        row.status = DocStatus::Ready;
        row.lang = Some(lang.to_string());
        row.page_count = doc.pages.len() as u32;
        row.meta = doc.meta;
        self.store.upsert_document(&row)?;
        Ok(())
    }

    /// Scan the root, remove deleted documents and (re)index new or changed files
    /// on a pool of `workers` threads.
    pub fn run_full_scan(self: &Arc<Self>, workers: usize) -> anyhow::Result<()> {
        let p = &self.progress;
        p.running.store(true, Ordering::SeqCst);
        let _guard = RunningGuard(&p.running);
        p.total.store(0, Ordering::SeqCst);
        p.done.store(0, Ordering::SeqCst);
        p.failed.store(0, Ordering::SeqCst);

        // Only Ready documents count as up to date; anything else (interrupted,
        // failed, pending) keeps an empty hash so it is re-indexed, while still
        // being known for deletion detection.
        let known: HashMap<String, KnownDoc> = self
            .store
            .documents()?
            .into_iter()
            .map(|d| {
                let hash = if d.status == DocStatus::Ready {
                    d.hash
                } else {
                    String::new()
                };
                (d.id, KnownDoc { path: d.path, hash })
            })
            .collect();
        let diff = scan(&self.root, &self.index_dir, &known)?;
        for doc_id in &diff.deleted {
            self.store.delete_document(doc_id)?;
            self.index.delete_document(doc_id)?;
        }

        p.total.store(diff.new_or_changed.len(), Ordering::SeqCst);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers.max(1))
            .build()?;
        pool.install(|| {
            diff.new_or_changed.par_iter().for_each(|f| {
                if self.cancelled.load(Ordering::SeqCst) {
                    return;
                }
                if self.index_file(f).is_err() {
                    p.failed.fetch_add(1, Ordering::SeqCst);
                }
                p.done.fetch_add(1, Ordering::SeqCst);
            });
        });
        Ok(())
    }
}
