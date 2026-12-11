# Plan 1: Core search with exact citations

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `docintel <path>` indexes digital PDFs and `.txt`/`.md` files and serves MCP tools over stdio that return passages with exact citations (file, page, char offsets, per-line boxes).

**Architecture:** Cargo workspace (see spec §3). Extraction (pdfium-render) produces page text aligned 1:1 with per-char boxes; a chunker splits pages; SQLite stores all positional truth; Tantivy indexes chunks; the server maps matches back to page offsets and boxes via the store.

**Tech Stack:** Rust 2021, pdfium-render, tantivy, rusqlite (bundled), whatlang, blake3, rmcp, tokio, clap, serde/schemars, tracing.

Later plans (not here): Plan 2 OCR (ocrs); Plan 3 figures + page images; Plan 4 remaining tools (find_exact, suggest_terms, term_stats, verify_quote, get_citation, get_outline, compare_documents, search_within, get_document_info); Plan 5 graph; Plan 6 HTTP transport, API key, folder watching.

## Global Constraints

- Spec: `docs/superpowers/specs/2026-12-11-docintel-design.md`. ADRs: `docs/adr/`.
- All commands run inside the Nix dev shell: `nix develop -c <cmd>`. `PDFIUM_DYNAMIC_LIB_PATH` is set there.
- Only required CLI parameter: the documents path.
- Coordinates: PDF points, origin **top-left**.
- Char offsets are **Unicode scalar (char) indices** into page text, never bytes, in every public type and tool output.
- Page numbers are 1-based. Text files have exactly one page (`page_no = 1`) and no boxes.
- IDs: `doc_id` = first 16 hex chars of blake3(relative path, `/`-separated); `chunk_id` = `{doc_id}:{page}:{seq}`.
- Index dir default `<root>/.docintel/`; files under it are never indexed.
- Every crate: `cargo clippy -- -D warnings` and `cargo test` must pass before commit.
- Commit after each task with a conventional message (`feat(<crate>): …`).

---

## File structure

```
crates/core/src/lib.rs          shared types: BBox, PageText, Citation, Chunk, DocMeta, ids
crates/extract/src/lib.rs       pub fn extract(path) -> ExtractedDoc
crates/extract/src/text.rs      .txt/.md
crates/extract/src/pdf.rs       pdfium-render
crates/extract/tests/fixtures.rs builds PDFs at test time with pdfium-render
crates/chunker/src/lib.rs       pub fn chunk_pages(doc_id, &[PageText]) -> Vec<Chunk>
crates/store/src/lib.rs         Store (SQLite)
crates/store/src/boxes.rs       char-range -> line boxes
crates/index/src/lib.rs         SearchIndex (Tantivy)
crates/index/src/analyzers.rs   per-language analyzers
crates/scanner/src/lib.rs       scan + diff
crates/docintel/src/pipeline.rs index one doc, run full scan
crates/server/src/lib.rs        rmcp tools
crates/docintel/src/main.rs     CLI wiring
crates/docintel/tests/e2e_stdio.rs
```

---

### Task 1: `core` crate with shared types

**Files:** Create `crates/core/{Cargo.toml,src/lib.rs}`; modify root `Cargo.toml` (add `[workspace.dependencies]`).

**Interfaces — Produces:**
```rust
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BBox { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }
impl BBox { pub fn union(&self, o: &BBox) -> BBox; }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextSource { TextLayer, Ocr, PlainText }

#[derive(Clone, Debug)]
pub struct PageText {
    pub page_no: u32, pub width_pt: f32, pub height_pt: f32,
    pub text: String,
    pub boxes: Vec<Option<BBox>>,   // len == text.chars().count(); None for synthetic chars (inserted \n, spaces)
    pub source: TextSource, pub ocr_confidence: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocMeta { pub title: Option<String>, pub author: Option<String>, pub year: Option<i32> }

#[derive(Clone, Debug)]
pub struct ExtractedDoc { pub meta: DocMeta, pub pages: Vec<PageText> }

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub id: String, pub doc_id: String, pub page_no: u32, pub seq: u32,
    pub page_char_start: usize, pub page_char_end: usize, pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Citation {
    pub doc_id: String, pub path: String, pub page: u32,
    pub char_start: usize, pub char_end: usize,
    pub boxes: Vec<BBox>,
    pub line: Option<u32>, pub column: Option<u32>,
    pub source: TextSource, pub ocr_confidence: Option<f32>,
    pub quote: String,
}

pub fn doc_id_for(rel_path: &str) -> String;           // blake3, 16 hex chars
pub fn chunk_id(doc_id: &str, page: u32, seq: u32) -> String;
pub fn char_slice(s: &str, start: usize, end: usize) -> &str; // char indices
```

- [ ] **Step 1:** Root `Cargo.toml` gains:
```toml
[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
schemars = "1"
blake3 = "1"
thiserror = "2"
anyhow = "1"
tracing = "0.1"
tempfile = "3"
docintel-core = { path = "crates/core" }
```
(Pin `schemars` to the major version `rmcp` re-exports; check `cargo tree -i schemars` in Task 8 and align if needed.)
- [ ] **Step 2: Failing tests** in `crates/core/src/lib.rs`:
```rust
#[cfg(test)] mod tests { use super::*;
  #[test] fn doc_id_is_stable_16_hex() { let a = doc_id_for("papers/a.pdf"); assert_eq!(a.len(), 16); assert_eq!(a, doc_id_for("papers/a.pdf")); assert_ne!(a, doc_id_for("papers/b.pdf")); }
  #[test] fn chunk_id_format() { assert_eq!(chunk_id("abc", 7, 2), "abc:7:2"); }
  #[test] fn char_slice_uses_chars() { assert_eq!(char_slice("äöü-x", 1, 3), "öü"); }
  #[test] fn bbox_union() { let u = BBox{x0:1.,y0:2.,x1:3.,y1:4.}.union(&BBox{x0:0.,y0:3.,x1:5.,y1:4.}); assert_eq!(u, BBox{x0:0.,y0:2.,x1:5.,y1:4.}); }
}
```
- [ ] **Step 3:** `nix develop -c cargo test -p docintel-core` → FAIL (not defined).
- [ ] **Step 4:** Implement. `char_slice` via `char_indices` to byte bounds (clamp to len).
- [ ] **Step 5:** Tests pass, clippy clean. Commit `feat(core): shared types`.

---

### Task 2: `extract` — text files

**Files:** `crates/extract/src/{lib.rs,text.rs}`.

**Interfaces — Produces:**
```rust
#[derive(Debug, thiserror::Error)]
pub enum ExtractError { #[error("unsupported file type")] Unsupported, #[error("io: {0}")] Io(#[from] std::io::Error), #[error("pdf: {0}")] Pdf(String) }
pub fn extract(path: &Path) -> Result<ExtractedDoc, ExtractError>; // dispatch by extension (case-insensitive): pdf, txt, md
pub fn line_col(text: &str, char_idx: usize) -> (u32, u32);        // 1-based
```
Text files: one `PageText{page_no:1, width_pt:0, height_pt:0, boxes: vec![None; n], source: PlainText}`. Invalid UTF-8 → lossy decode. Title = first non-empty line for `.md` starting with `# `, else file stem.

- [ ] **Step 1: Failing tests** (`text.rs`):
```rust
#[test] fn reads_txt_as_single_page() { let d = tempfile::tempdir().unwrap(); let p = d.path().join("a.txt"); std::fs::write(&p, "Hallo Welt\nzweite Zeile").unwrap();
  let doc = crate::extract(&p).unwrap(); assert_eq!(doc.pages.len(), 1); let pg = &doc.pages[0];
  assert_eq!(pg.text, "Hallo Welt\nzweite Zeile"); assert_eq!(pg.boxes.len(), pg.text.chars().count()); assert_eq!(pg.source, TextSource::PlainText); }
#[test] fn md_title_from_heading() { /* "# Titel\ntext" -> meta.title == Some("Titel") */ }
#[test] fn line_col_is_one_based() { assert_eq!(crate::line_col("ab\ncd", 3), (2, 1)); assert_eq!(crate::line_col("ab\ncd", 1), (1, 2)); }
#[test] fn unsupported_extension() { /* "x.docx" -> Err(Unsupported) */ }
```
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement. **Step 4:** Pass. **Step 5:** Commit `feat(extract): text files`.

---

### Task 3: `extract` — PDFs via pdfium-render

**Files:** `crates/extract/src/pdf.rs`, `crates/extract/tests/pdf.rs`, `crates/extract/tests/common/mod.rs`.

**Interfaces — Consumes:** Task 1 types. **Produces:**
```rust
pub struct PdfPageReport { pub page_no: u32, pub needs_ocr: bool }
pub fn extract_pdf(path: &Path) -> Result<(ExtractedDoc, Vec<PdfPageReport>), ExtractError>;
pub fn needs_ocr(page: &PageText, unmapped: usize) -> bool; // < 20 non-whitespace chars, or unmapped * 10 > 3 * total
```
`extract()` calls `extract_pdf` for `.pdf` and drops the reports.

Rules:
- Bind pdfium with `Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(env PDFIUM_DYNAMIC_LIB_PATH or "./"))`, falling back to `Pdfium::bind_to_system_library()`. Create once per call (Pdfium is not `Send`); this is fine for Plan 1.
- For each page iterate `page.text()?.chars()`: push `unicode_char()` and `loose_bounds()` converted to top-left origin (`y0 = height - top`, `y1 = height - bottom`). Chars that pdfium reports as generated line breaks (`\r`/`\n`) become `'\n'` with `None` box. Normalise `\r\n` to a single `\n`. Invariant: `boxes.len() == text.chars().count()`.
- Metadata: title/author from document metadata; year from creation date (first 4 digits after `D:`).
- Encrypted/corrupt → `ExtractError::Pdf(msg)`.

- [ ] **Step 1:** Test helper `common/mod.rs`: `pub fn make_pdf(path: &Path, pages: &[&str])` creating a PDF with pdfium-render (`pdfium.create_new_pdf()`, `pages.create_page_at_end(PdfPagePaperSize::a4())`, `objects_mut().create_text_object(PdfPoints::new(72.), PdfPoints::new(700.), text, font, PdfPoints::new(12.))` using `document.fonts_mut().helvetica()`), then `save_to_file`.
- [ ] **Step 2: Failing tests** (`tests/pdf.rs`):
```rust
#[test] fn extracts_text_and_aligned_boxes() { /* make_pdf with ["Liability for damages applies."] ; extract ; pages.len()==1 ; text contains "Liability"; boxes.len()==chars().count(); box of 'L' has 0<x0<x1 and y0<y1 and y0 < height/2 (top-left origin, text placed near top) */ }
#[test] fn two_pages_numbered_from_one() { /* page_no 1 and 2 */ }
#[test] fn empty_page_needs_ocr() { /* make_pdf with [""] -> report.needs_ocr == true */ }
#[test] fn corrupt_pdf_is_error() { /* write b"%PDF-garbage" -> Err(Pdf(_)) */ }
```
- [ ] **Step 3:** Run → FAIL. **Step 4:** Implement. **Step 5:** Pass. Commit `feat(extract): pdf text with char boxes`.

---

### Task 4: `chunker`

**Files:** `crates/chunker/src/lib.rs`.

**Interfaces — Produces:** `pub fn chunk_pages(doc_id: &str, pages: &[PageText]) -> Vec<Chunk>` with `pub const TARGET_WORDS: usize = 300; pub const MAX_WORDS: usize = 400;`

Algorithm: per page, split into paragraphs at `\n\n` (or `\n` followed by a line whose first char is uppercase after a line ending in `.`); accumulate paragraphs until ≥ `TARGET_WORDS`; a single paragraph > `MAX_WORDS` is split at the sentence boundary (`. `) nearest `TARGET_WORDS`, else at a word boundary. Chunk text = exact `char_slice(page.text, start, end)` with leading/trailing whitespace excluded **by moving the offsets**, never by trimming text. Empty pages produce no chunks. `seq` restarts at 0 per page.

- [ ] **Step 1: Failing tests:**
```rust
fn page(n: u32, t: &str) -> PageText { /* boxes vec![None; chars] */ }
#[test] fn chunk_text_equals_page_slice() { let p = page(1, "  Alpha beta.\n\nGamma delta.  "); for c in chunk_pages("d", &[p.clone()]) { assert_eq!(c.text, char_slice(&p.text, c.page_char_start, c.page_char_end)); assert!(!c.text.starts_with(' ')); } }
#[test] fn never_crosses_pages() { /* two pages -> chunks have page_no 1 and 2, seq restarts at 0 */ }
#[test] fn long_paragraph_is_split_under_max() { let t = "Wort. ".repeat(1000); assert!(chunk_pages("d",&[page(1,&t)]).iter().all(|c| c.text.split_whitespace().count() <= MAX_WORDS)); }
#[test] fn covers_all_words() { /* concatenated word count of chunks == page word count */ }
#[test] fn empty_page_no_chunks() {}
#[test] fn ids() { /* first chunk id == "d:1:0" */ }
```
- [ ] **Step 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat(chunker): page-bounded chunks with exact offsets`.

---

### Task 5: `store` — SQLite and line boxes

**Files:** `crates/store/src/{lib.rs,schema.sql,boxes.rs}`.

**Interfaces — Produces:**
```rust
pub enum DocStatus { Pending, Indexing, Ready, Failed }   // stored as text
pub struct DocumentRow { pub id: String, pub path: String, pub hash: String, pub status: DocStatus, pub error: Option<String>, pub lang: Option<String>, pub meta: DocMeta, pub page_count: u32 }
pub struct Store { /* rusqlite::Connection behind std::sync::Mutex */ }
impl Store {
  pub fn open(path: &Path) -> anyhow::Result<Store>;                 // creates schema, sets PRAGMA journal_mode=WAL, user_version = INDEX_VERSION
  pub const INDEX_VERSION: i64 = 1;
  pub fn upsert_document(&self, row: &DocumentRow) -> anyhow::Result<()>;
  pub fn set_status(&self, doc_id: &str, s: DocStatus, err: Option<&str>) -> anyhow::Result<()>;
  pub fn replace_content(&self, doc_id: &str, pages: &[PageText], chunks: &[Chunk]) -> anyhow::Result<()>; // single transaction; deletes old pages/chunks first
  pub fn delete_document(&self, doc_id: &str) -> anyhow::Result<()>;
  pub fn document(&self, doc_id: &str) -> anyhow::Result<Option<DocumentRow>>;
  pub fn documents(&self) -> anyhow::Result<Vec<DocumentRow>>;
  pub fn page(&self, doc_id: &str, page_no: u32) -> anyhow::Result<Option<PageText>>;
  pub fn chunk(&self, chunk_id: &str) -> anyhow::Result<Option<Chunk>>;
  pub fn neighbours(&self, chunk_id: &str, n: u32) -> anyhow::Result<Vec<Chunk>>; // same doc, ordered by (page_no, seq), n before and after, includes the chunk
  pub fn citation(&self, doc_id: &str, page_no: u32, char_start: usize, char_end: usize) -> anyhow::Result<Citation>; // errors if out of range
}
// boxes.rs
pub fn line_boxes(boxes: &[Option<BBox>]) -> Vec<BBox>;
```
Schema per spec §4 (tables `documents`, `pages`, `char_boxes`, `chunks`). `char_boxes.blob` = little-endian f32×4 per char, NaN×4 for `None`.

`line_boxes`: walk boxes in order, skipping `None`; start a new line box when the vertical overlap with the current line box is < 50 % of the smaller height or x goes backwards by > 1 pt; otherwise union.

`citation`: text files fill `line`/`column` via `extract::line_col` — to avoid a dependency cycle, copy `line_col` into `core` in this task (`docintel_core::line_col`) and have `extract` re-export it.

- [ ] **Step 1: Failing tests:**
```rust
#[test] fn line_boxes_merge_same_line_split_new_line() { let b = |x0,y0,x1,y1| Some(BBox{x0,y0,x1,y1}); let v = vec![b(0.,0.,5.,10.), b(5.,0.,10.,10.), None, b(0.,12.,5.,22.)]; assert_eq!(line_boxes(&v), vec![BBox{x0:0.,y0:0.,x1:10.,y1:10.}, BBox{x0:0.,y0:12.,x1:5.,y1:22.}]); }
#[test] fn roundtrip_page_and_chunk() { /* open temp db, upsert doc, replace_content with one PageText(boxes with a None) and chunks from chunker; page() equals input (NaN mapped back to None); chunk(id) equals */ }
#[test] fn citation_has_exact_quote_and_boxes() { /* page "Hello world", boxes per char; citation(…,6,11).quote=="world", boxes.len()==1, x0 == box of 'w'.x0 */ }
#[test] fn citation_out_of_range_errors() {}
#[test] fn text_file_citation_has_line_col() {}
#[test] fn replace_content_is_idempotent() { /* calling twice leaves one set of rows */ }
#[test] fn delete_document_removes_everything() {}
#[test] fn neighbours_returns_context() {}
```
- [ ] **Step 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat(store): sqlite store and line boxes`.

---

### Task 6: `index` — Tantivy with per-language analyzers and exact match spans

**Files:** `crates/index/src/{lib.rs,analyzers.rs}`.

**Interfaces — Produces:**
```rust
pub struct SearchIndex { /* Index, IndexReader, Mutex<IndexWriter>, fields */ }
pub struct IndexedChunk<'a> { pub chunk: &'a Chunk, pub path: &'a str, pub lang: &'a str } // lang = analyzer name
pub struct Hit { pub chunk_id: String, pub doc_id: String, pub score: f32, pub spans: Vec<(usize, usize)> } // spans: char offsets within chunk text of matched tokens, sorted, merged when adjacent (gap is only whitespace/punctuation)
impl SearchIndex {
  pub fn open_or_create(dir: &Path) -> anyhow::Result<Self>;
  pub fn replace_document(&self, doc_id: &str, chunks: &[IndexedChunk]) -> anyhow::Result<()>; // delete_term(doc_id) + add + commit + reader.reload
  pub fn delete_document(&self, doc_id: &str) -> anyhow::Result<()>;
  pub fn search(&self, queries: &[String], limit: usize, offset: usize, path_prefix: Option<&str>) -> anyhow::Result<Vec<Hit>>;
  pub fn num_chunks(&self) -> u64;
}
// analyzers.rs
pub fn analyzer_for(lang: whatlang::Lang) -> &'static str;   // "text_de", "text_en", … or "text_fallback"
pub fn register_all(index: &tantivy::Index);
pub const LANG_FIELDS: &[&str];                             // all text_* field names incl. text_fallback
```
Schema: `chunk_id` (STRING|STORED), `doc_id` (STRING|STORED), `path` (STRING|STORED — used for prefix filter via `RegexQuery`/term range on prefix), `text_<lang>` for every Tantivy stemmer language (Arabic excluded: Latin only) plus `text_fallback` — TEXT with positions, tokenizer = same-named analyzer, not stored. Plus `text` STORED-only field holding the raw chunk text.
Analyzers: `SimpleTokenizer` → `RemoveLongFilter::limit(40)` → `LowerCaser` → `AsciiFoldingFilter` → `Stemmer::new(lang)`; fallback omits the stemmer.
Indexing: put chunk text only into the field for its doc language.
Search: for each query string, parse with `QueryParser::for_index(&index, all text fields)` with `set_conjunction_by_default(false)`; on parse error, fall back to `parse_query_lenient`. Run each, take top `limit+offset`, fuse by reciprocal rank fusion (`k = 60`), apply offset/limit. Spans: re-tokenize the stored chunk text with the analyzer of its field (`index.tokenizer_for_field`), collect tokens whose (stemmed) text equals any query term for that field (`query.query_terms`), convert byte offsets (`offset_from`, `offset_to`) to char offsets.

- [ ] **Step 1: Failing tests:**
```rust
#[test] fn finds_stemmed_english() { /* chunk "Liability for damages applies." lang text_en; search ["damage"] -> 1 hit; spans map to "damages" */ }
#[test] fn finds_stemmed_german() { /* "Die Verträge wurden gekündigt." text_de ; search ["Vertrag"] hits; span text == "Verträge" */ }
#[test] fn multi_query_fuses_results() { /* chunk A matches q1 only, B q2 only -> both returned */ }
#[test] fn replace_document_removes_old_chunks() {}
#[test] fn delete_document() {}
#[test] fn path_prefix_filter() {}
#[test] fn garbage_query_does_not_error() { /* ["AND ((("] -> Ok */ }
#[test] fn spans_are_char_offsets() { /* text "ÄÖÜ damages" -> span (4, 11) */ }
```
- [ ] **Step 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat(index): tantivy search with exact spans`.

---

### Task 7: `scanner` + indexing pipeline

**Files:** `crates/scanner/src/lib.rs`, `crates/docintel/src/{lib.rs,pipeline.rs}` (make `docintel` a lib+bin).

**Interfaces — Produces:**
```rust
// scanner
pub struct FoundFile { pub rel_path: String, pub abs_path: PathBuf, pub hash: String }
pub struct ScanDiff { pub new_or_changed: Vec<FoundFile>, pub deleted: Vec<String /*doc_id*/> }
pub fn scan(root: &Path, index_dir: &Path, known: &HashMap<String /*doc_id*/, String /*hash*/>) -> std::io::Result<ScanDiff>;
// pipeline
pub struct Engine { pub root: PathBuf, pub store: Store, pub index: SearchIndex, pub progress: Progress }
#[derive(Default)] pub struct Progress { pub total: AtomicUsize, pub done: AtomicUsize, pub failed: AtomicUsize, pub running: AtomicBool }
impl Engine {
  pub fn open(root: &Path, index_dir: &Path) -> anyhow::Result<Arc<Engine>>; // index_dir/store.sqlite, index_dir/tantivy/
  pub fn index_file(&self, f: &FoundFile) -> anyhow::Result<()>;
  pub fn run_full_scan(self: &Arc<Self>, workers: usize) -> anyhow::Result<()>;
}
```
`scan`: walk recursively (std::fs, follow no symlinks), skip hidden entries and anything under `index_dir`, extensions pdf/txt/md (case-insensitive). Hash with blake3 streaming.
`index_file`: set Indexing → `extract` → language via `whatlang::detect` on first 20 000 chars (confidence < 0.5 → fallback) → `chunk_pages` → `store.replace_content` → `index.replace_document` → upsert Ready (lang, meta, page_count). Errors → `Failed` with message; never panics outward. Pages flagged `needs_ocr` are still stored (Plan 2 adds OCR).
`run_full_scan`: deleted → remove from store and index; new/changed processed on a `std::thread` pool of `workers` (use `rayon::ThreadPoolBuilder`). Progress counters updated.

- [ ] **Step 1: Failing tests** (`crates/docintel/tests/pipeline.rs`, use `extract`'s test helper copied as `tests/common/mod.rs` to make PDFs):
```rust
#[test] fn scan_finds_supported_files_and_skips_index_dir() {}
#[test] fn scan_reports_changed_and_deleted() {}
#[test] fn full_scan_indexes_and_search_finds() { /* root with a.txt "Schadensersatzpflicht des Herstellers" and b.pdf "Liability for damages"; run_full_scan(2); documents() both Ready; index.search(["damage"]) hits b's chunk; store.citation for that span has non-empty boxes */ }
#[test] fn corrupt_file_marked_failed_others_ready() {}
#[test] fn rescan_after_delete_removes_doc() {}
```
- [ ] **Step 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat(pipeline): scan and index documents`.

---

### Task 8: `server` — MCP tools over rmcp

**Files:** `crates/server/src/{lib.rs,tools.rs,dto.rs}`.

Check the rmcp version's API with Context7 (`/websites/rs_rmcp_rmcp`) before writing: `#[tool_router]`, `#[tool]`, `Parameters<T>`, `#[tool_handler]`, `ServerHandler::get_info`, `CallToolResult::success`, `Content::text`/`Content::json`, `ErrorData::invalid_params`.

**Interfaces — Consumes:** `Engine` (Task 7). **Produces:** `pub struct DocIntelServer { engine: Arc<Engine>, tool_router: ToolRouter<Self> }`, `impl DocIntelServer { pub fn new(engine: Arc<Engine>) -> Self }`.

Tools (all return JSON text content; errors via `ErrorData::invalid_params` with clear messages):
| Tool | Params | Result |
|---|---|---|
| `search` | `queries: Vec<String>` (1..=10), `limit?: u32` (default 10, max 50), `cursor?: u32`, `path_prefix?: String` | `{ hits: [{chunk_id, score, passage, citation}], next_cursor?, partial: bool }`. One citation per hit covering first-to-last span (char range mapped from chunk to page by adding `page_char_start`); if no spans, the whole chunk. `partial = progress.running`. |
| `get_chunk` | `chunk_id`, `context?: u32` (default 1, max 5) | `{ chunks: [{chunk_id, text, citation}] }` |
| `get_text` | `doc_id, page, char_start, char_end` (max 20 000 chars) | `citation` |
| `get_page_text` | `doc_id, page` | `{ text, source, citation }` |
| `list_documents` | `path_prefix?, cursor?` (page size 50) | `{ documents: [{doc_id, path, status, error, lang, title, page_count}], next_cursor? }` |
| `index_status` | — | `{ total, done, failed, running, chunks }` |

`search` description (verbatim):
> "Keyword (BM25) search over the indexed documents. Matching is by words, not meaning, so ALWAYS pass several phrasings in `queries`: synonyms, related technical/legal terms, abbreviations and their expansions, and translations into the documents' languages (e.g. English and German). Every hit includes a citation with file, page, character offsets and boxes; quote only text from `citation.quote` or from get_text."

`get_info`: server name `docintel`, version from Cargo, tools capability, instructions summarising the citation rule.

- [ ] **Step 1: Failing tests** (`tools.rs` unit tests calling tool methods directly on a server built from an `Engine` over a temp dir with a `.txt` and a generated PDF):
```rust
#[tokio::test] async fn search_returns_citation_with_quote_matching_page_text() { /* for each hit: get_text with citation range returns same quote */ }
#[tokio::test] async fn search_rejects_empty_queries() {}
#[tokio::test] async fn get_text_out_of_range_is_invalid_params() {}
#[tokio::test] async fn get_chunk_with_context() {}
#[tokio::test] async fn list_documents_paginates() {}
```
- [ ] **Step 2–4:** FAIL → implement → PASS. **Step 5:** Commit `feat(server): core MCP tools`.

---

### Task 9: CLI wiring and end-to-end stdio test

**Files:** `crates/docintel/src/main.rs`, `crates/docintel/tests/e2e_stdio.rs`, `tests/fixtures/` (add `law.txt` and `notes.md` with real-looking German/English content), `README.md`.

CLI (clap): `docintel <PATH> [--index-dir DIR] [--workers N] [--transport stdio]` with env fallbacks `DOCINTEL_INDEX_DIR`, `DOCINTEL_WORKERS`, `DOCINTEL_TRANSPORT` (only `stdio` accepted in Plan 1; `http` → clear error "not yet supported"). If `<PATH>/.docintel` cannot be created, error telling the user to pass `--index-dir`. Logging via `tracing_subscriber` to **stderr only** (stdout is the MCP channel). Startup: open engine, spawn `run_full_scan` on a blocking thread, serve `DocIntelServer` with `rmcp::transport::stdio()` until EOF.

- [ ] **Step 1: Failing test** `e2e_stdio.rs`: copy fixtures into a temp dir, spawn `env!("CARGO_BIN_EXE_docintel")` with the temp path, connect with an rmcp client over the child's stdio (`rmcp` client feature + `TokioChildProcess`, dev-dependency), `list_tools` contains the 6 tools; poll `index_status` until `running == false` (timeout 60 s); call `search` with `["Schadensersatz", "damages"]`; assert ≥1 hit and `citation.quote` is non-empty and appears in `get_page_text` text at `[char_start, char_end)`.
- [ ] **Step 2:** Run → FAIL. **Step 3:** Implement `main.rs`. **Step 4:** Pass; also `cargo clippy --workspace -- -D warnings`.
- [ ] **Step 5:** README: usage (`docintel /path/to/docs`), MCP client config snippet (`{"command": "docintel", "args": ["/path"]}`), dev setup (`nix develop`). Commit `feat: docintel CLI with stdio MCP server`.
- [ ] **Step 6:** `podman build -t docintel .` still succeeds (Containerfile may need `--transport stdio` default override note; HTTP comes in Plan 6 — set `DOCINTEL_TRANSPORT` default in Containerfile to `stdio` for now and add a comment).

---

## Self-review

- Spec coverage for Plan 1: §2 search/languages/PDF/citations ✔ (OCR, figures, graph, HTTP deferred to named plans), §4 data model subset ✔, §5 citation ✔, §6 six tools ✔, §7 steps 1–3 (no OCR/figures/graph/watch) ✔, §8 per-doc isolation, typed errors, index dir ✔ (version-triggered rebuild: `user_version` stored in Task 5; rebuild logic lands in Plan 6), §9 CLI subset ✔, §11 unit + e2e ✔.
- Types consistent: `PageText`, `Chunk`, `Citation`, `IndexedChunk`, `Hit`, `Engine`, `FoundFile` used with the same fields throughout.
