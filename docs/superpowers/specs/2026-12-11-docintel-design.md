# docintel — Design Spec

Date: 2026-12-11
Status: Draft (awaiting user review)

## 1. Goal

A self-contained product that indexes a folder of PDF and text files (digital and scanned, including research papers, laws, and documents with charts) and exposes them to an AI through an MCP server. The AI can find passages, read them, look at figures and pages, and **always get the exact source position** of any quote.

### Product constraints

- Written in **Rust**, shipped as a single binary (Linux, macOS, Windows) plus one Docker image.
- **Only required parameter: the documents path.** `docintel /path/to/docs` or `docker run -v /docs:/data docintel`.
- **Fully local / offline.** Document content never leaves the machine. No external APIs, no ML services.
- Users never install system libraries. The only non-Rust runtime piece (libpdfium) is bundled.

### Non-goals (v1)

- Semantic / embedding search, vector stores, rerankers.
- Legal structure parsing (§/Art. hierarchies as citation paths). Laws are treated as generic documents.
- Vision-model figure descriptions.
- Non-Latin scripts (CJK, Arabic, Cyrillic…).
- Doc-to-doc citation graph (reference-list matching).
- Summarization, write tools, AI-triggered reindex.

## 2. Key decisions

| Topic | Decision |
|---|---|
| Search | Tantivy BM25 only. Vocabulary mismatch handled by (a) multi-query `search` with tool descriptions instructing the AI to send synonyms, abbreviations and translations, and (b) `suggest_terms` exposing the corpus vocabulary. |
| Languages | Latin scripts only. Per-document language detection; matching Tantivy stemmer, fallback analyzer (lowercase + ASCII folding) otherwise. |
| PDF parsing | Rust-native: pdfium-render (per-character boxes, rendering, metadata, bookmarks). |
| OCR | ocrs (pure Rust, embedded/first-run-downloaded models) for pages without a usable text layer. |
| Figures | Rule-based detection (image objects + caption patterns). Caption and in-figure text are indexed; cropped PNG returned via `get_figure`. ONNX layout model is a later upgrade. |
| Citations | File, page, character offsets, boxes of exactly the quoted characters (merged per line), source (`text_layer` / `ocr`), OCR confidence. |
| Transport | stdio (local binary) and Streamable HTTP (Docker), optional API key for HTTP. |
| Graph | Light graph in SQLite: `similar_to`, `references_figure`, `mentions_term`, `next`/`prev`. |

## 3. Architecture

```
 AI client ──MCP (stdio | Streamable HTTP)──▶ ┌──────────────────────────┐
                                              │ server (rmcp, 20 tools)  │
                                              └──────┬─────────────┬─────┘
                                           ┌─────────▼──┐   ┌──────▼──────────────┐
                                           │ index      │   │ store (SQLite)      │
                                           │ (Tantivy)  │   │ docs, pages, chunks,│
                                           └─────▲──────┘   │ char boxes, figures,│
                                                 │          │ edges, identifiers  │
                                                 │          └──────▲──────────────┘
                                           ┌─────┴─────────────────┴──────┐
                                           │ indexer (background)         │
                                           │ scanner → extract → ocr? →   │
                                           │ figures → chunker → lang →   │
                                           │ index/store → graph          │
                                           └──────────────────────────────┘
```

Cargo workspace; each crate has one responsibility:

| Crate | Responsibility | Depends on |
|---|---|---|
| `scanner` | Walk folders, BLAKE3 hashes, diff against store → new/changed/deleted. Watch folder (debounced). | store |
| `extract` | pdfium-render: per-page text, per-char boxes, font info, metadata, bookmarks. `.txt`/`.md` read with line/column mapping. Decides when a page needs OCR. | — |
| `ocr` | Render page → ocrs → words with boxes and confidence, in the same char+box format as `extract`. | — |
| `figures` | Detect figure regions (image objects + caption regex `Figure|Fig.|Abb.|Abbildung|Table|Tab.` + n), crop PNG, collect in-region text. | extract |
| `chunker` | Group page text into ~200–400-word chunks along paragraph boundaries; never crosses a page. Records page and document char ranges. | — |
| `store` | SQLite schema, all positional truth, char-range → line-box lookup. | — |
| `index` | Tantivy schema, analyzers per language, queries, snippets, more-like-this. | — |
| `graph` | Build/update edges after a document is indexed. | index, store |
| `server` | rmcp tools, transports, auth, limits. Read-only. | index, store |
| `docintel` (bin) | CLI, config defaults, wiring, startup. | all |

## 4. Data model

### SQLite (store)

- `documents(id, path, hash, size, mtime, status[pending|indexing|ready|failed], error, lang, title, author, year, page_count, ocr_page_count, index_version)`
- `pages(doc_id, page_no, width_pt, height_pt, source[text_layer|ocr], ocr_confidence, text)`
- `char_boxes(doc_id, page_no, blob)` — compact array of per-char boxes aligned to `pages.text` (one row per page).
- `chunks(id, doc_id, page_no, seq, page_char_start, page_char_end, doc_char_start, doc_char_end, text)`
- `figures(id, doc_id, page_no, bbox, caption, inner_text, png_path)`
- `outline(doc_id, level, title, page_no, source[bookmark|detected])`
- `identifiers(id, normalized_form, kind)`
- `edges(from_id, to_id, type, weight, evidence_json)`

IDs: `doc_id` = stable hash of relative path; `chunk_id` = `{doc_id}:{page}:{seq}`; `figure_id` = `{doc_id}#p{page}-fig{n}`.

Text files: `page_no = 1`, no boxes; `line`/`column` derived from offsets.

### Tantivy (index)

One document per chunk, plus one per figure (caption + inner text). Fields:
- `chunk_id` / `doc_id` / `path` / `kind[chunk|figure]` / `lang` (stored, raw)
- `text_<lang>` — stemmed, with positions and offsets (one field per supported stemmer language; only the doc's language field is filled)
- `text_fallback` — lowercase + ASCII folding
- `text_exact` — lowercase only, positions, used for `find_exact` and `suggest_terms`

### Coordinates

PDF points, origin **top-left** (converted from PDF's bottom-left). Boxes in results are merged per line from the per-char boxes of the exact span.

## 5. Citation object

Returned by every tool that yields text:

```json
{
  "doc_id": "a1b2…", "path": "papers/smith2021.pdf", "page": 7,
  "char_start": 1834, "char_end": 1971,
  "boxes": [{"x0": 72.1, "y0": 410.2, "x1": 523.8, "y1": 421.6}],
  "source": "text_layer", "ocr_confidence": null,
  "quote": "…exact text…"
}
```
Text files: `line`, `column` instead of `page`/`boxes`.

Highlight mapping: Tantivy snippet ranges are fragment-relative → mapped back to chunk → page char range → char boxes.

## 6. MCP tools (20)

| Group | Tool | Summary |
|---|---|---|
| Search | `search(queries[], limit?, path_filter?, lang?, cursor?)` | Runs each phrasing, merges by reciprocal rank fusion. Hits: passage, citation of matched span, related `figure_ids`. Description tells the AI to always add synonyms, abbreviations, translations and use `suggest_terms`. |
| | `search_within(doc_id, queries[], limit?)` | Same, restricted to one document. |
| | `find_exact(phrase, doc_id?, limit?)` | Phrase query on `text_exact`; every occurrence with citation. |
| | `find_similar(chunk_id, limit?, cross_document_only=true)` | Reads precomputed `similar_to` edges. |
| | `suggest_terms(prefix? \| query?, limit?)` | Terms from the index with document frequency; fuzzy (edit distance ≤2). |
| | `term_stats(term)` | Documents containing a term, with counts. |
| Reading | `get_chunk(chunk_id, context?)` | Chunk plus N neighbours. |
| | `get_text(doc_id, page, char_start, char_end)` | Exact range with citation. |
| | `get_page_text(doc_id, page)` | Full page text with citation data. |
| | `get_outline(doc_id)` | Bookmarks, else headings detected via font size/weight. |
| | `get_document_info(doc_id)` | Metadata, language, OCR stats, figure list. |
| | `list_documents(path_filter?, cursor?)` | Files with status, pages, language. |
| Figures/pages | `get_figure(figure_id)` | PNG image + caption, page, bbox. |
| | `list_figures(doc_id? \| query?)` | Figures with captions. |
| | `get_page_image(doc_id, page, bbox?, highlight?)` | Rendered page/region, optional highlight boxes drawn. |
| Citations | `verify_quote(quote, doc_id?)` | Normalized match (whitespace, hyphenation, case, accents) with OCR tolerance; returns score + citation or `not_found`. |
| | `get_citation(chunk_id \| doc_id+range, style=short\|full\|link)` | "Smith 2021, p. 7", full form, or `file://…#page=7`. Metadata falls back to filename. |
| Analysis | `compare_documents(doc_ids[], queries[], per_doc?)` | Top passages per document side by side. |
| | `get_related(id, edge_types?, depth≤2, limit?)` | Graph walk from chunk/figure/identifier; each link with evidence + citation. |
| Ops | `index_status()` | Progress, failures, last scan, graph state. |

Limits: page images max 2000 px long edge, results paginated (default 10, max 50), every path argument must resolve inside the documents root.

## 7. Indexing pipeline

1. **Startup:** server starts serving immediately; background task begins scanning.
2. **Scan:** hash files (`.pdf`, `.txt`, `.md`), diff with store. Deleted → remove from index, store, edges.
3. **Per document** (parallel, default = CPU cores):
   1. `extract` each page. A page needs OCR if it has < 20 chars or > 30 % chars with unicode-map errors.
   2. `ocr` those pages.
   3. `figures`.
   4. `chunker`.
   5. Detect language (`whatlang`) on the full text.
   6. Write store rows + Tantivy docs in one batch; commit so a document becomes searchable atomically.
4. **Graph** (after document commit):
   - `next`/`prev` from chunk order.
   - `references_figure`: regex for figure references matched to captions in the same doc.
   - `mentions_term`: extract identifiers (§/Art. refs, ISO/DIN/EN standards, DOIs, all-caps abbreviations ≥2 chars), normalize (`§823` = `§ 823`).
   - `similar_to`: more-like-this per chunk, top 10 above a threshold, cross-document by default; evidence = shared top terms.
   - On change/delete: drop the doc's edges; a low-priority pass recomputes inbound `similar_to` edges. `index_status` shows `graph: updating` meanwhile.
5. **Watch:** `notify` with debounce (2 s quiet period) to avoid half-copied files.

## 8. Error handling

- Per-document isolation: encrypted, corrupt or timed-out (default 10 min) PDFs are marked `failed` with a reason; retried only when the hash changes.
- Tool errors are typed MCP errors: unknown ID, page out of range, path outside root, invalid arguments. Searches during indexing return results with `partial: true`.
- Index storage: `<root>/.docintel/`; if not writable, `/index` in Docker or `--index-dir`. A stored `index_version` triggers automatic rebuild on format change.
- The server never crashes on a single bad file or request.

## 9. Configuration

Required: `<path>`. Optional flags/env vars:

| Flag | Env | Default |
|---|---|---|
| `--transport stdio\|http` | `DOCINTEL_TRANSPORT` | stdio for binary, http in Docker image |
| `--listen` | `DOCINTEL_LISTEN` | 127.0.0.1:8080 (0.0.0.0:8080 in the image) |
| `--index-dir` | `DOCINTEL_INDEX_DIR` | `<path>/.docintel` |
| `--no-ocr` | `DOCINTEL_OCR=0` | OCR on |
| `--workers` | `DOCINTEL_WORKERS` | CPU cores |
| — | `DOCINTEL_API_KEY` | none (no auth) |

## 10. Dependencies

| Crate | Role |
|---|---|
| tantivy | Index, BM25, stemmers (17 Latin languages), phrases, snippets, more-like-this |
| pdfium-render + bundled libpdfium | PDF text, per-char boxes, rendering, metadata, bookmarks |
| ocrs | OCR |
| rmcp (features: server, macros, transport-io, transport-streamable-http-server) | MCP |
| tokio, axum | Runtime, HTTP |
| rusqlite (bundled) | Store |
| whatlang | Language detection |
| blake3 | Hashes |
| notify | Folder watching |
| image | Crop, PNG encode, highlight drawing |
| serde, serde_json, schemars | Tool I/O and schemas |
| clap, tracing | CLI, logging |
| rayon | Parallel extraction |
| unicode-normalization, strsim | `verify_quote` normalization and fuzzy matching |

Verified in current docs: rmcp (tools, stdio, Streamable HTTP, image content), pdfium-render (char bounds, rendering, runtime binding), tantivy features list.
**To verify during planning:** tantivy `MoreLikeThisQuery` API, ocrs API and model distribution, licences of all crates (pdfium is BSD/Apache-style).

## 10a. Developer tooling

All developer tooling is provided by **Nix** (a `flake.nix` with a `devShell`); contributors install nothing else.

- The dev shell provides: a pinned Rust toolchain (rustc, cargo, clippy, rustfmt, rust-analyzer), libpdfium (with `PDFIUM_DYNAMIC_LIB_PATH` set), the ocrs model files, SQLite CLI, and test helpers (e.g. an MCP inspector client).
- `flake.lock` pins every version, so all developers and CI use identical tools.
- CI runs inside the same dev shell (`nix develop -c cargo test`).
- Nix is for development only. Releases are built with `cargo build --release` (per-platform CI jobs, libpdfium shipped alongside the binary) and a multi-stage `Containerfile` (works with podman and docker) that bundles libpdfium.
- Architecture decisions are recorded as ADRs in `docs/adr/` (see ADR 0001).

## 11. Testing

- **Unit:** chunk offsets, fragment→document offset mapping, char-box → line-box merging, identifier normalization, quote normalization/matching.
- **Fixtures** in repo: two-column digital paper, scanned page, law text, page with charts, German/English mixed document, `.txt`/`.md` files.
- **End-to-end:** a real MCP client calls every tool over stdio and HTTP against the fixtures.
- **Quality set:** ~30 realistic questions with expected passages on the user's real documents; measure recall@5/@10 and box accuracy. Used to judge later additions (embeddings, layout model).

## 12. Future work

Semantic/hybrid search and reranking, ONNX layout model for figures and reading order, vision-model figure descriptions, legal structure parsing, doc-to-doc citation graph, optional Tesseract engine in the Docker image.
