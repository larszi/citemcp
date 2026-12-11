//! MCP tool implementations.

use std::sync::atomic::Ordering;

use docintel_core::Chunk;
use docintel_store::DocStatus;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router, ErrorData};
use serde::Serialize;

use crate::dto::*;
use crate::DocIntelServer;

const MAX_QUERIES: usize = 10;
const DEFAULT_LIMIT: u32 = 10;
const MAX_LIMIT: u32 = 50;
const DEFAULT_CONTEXT: u32 = 1;
const MAX_CONTEXT: u32 = 5;
const MAX_TEXT_CHARS: u32 = 20_000;
pub(crate) const DOCUMENTS_PAGE_SIZE: usize = 50;

const SEARCH_DESCRIPTION: &str = "Keyword (BM25) search over the indexed documents. Matching is by words, not meaning, so ALWAYS pass several phrasings in `queries`: synonyms, related technical/legal terms, abbreviations and their expansions, and translations into the documents' languages (e.g. English and German). Every hit includes a citation with file, page, character offsets and boxes; quote only text from `citation.quote` or from get_text.";

fn json<T: Serialize>(v: &T) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![ContentBlock::json(v)?]))
}

fn internal(e: anyhow::Error) -> ErrorData {
    ErrorData::internal_error(format!("{e:#}"), None)
}

fn invalid(msg: impl Into<String>) -> ErrorData {
    ErrorData::invalid_params(msg.into(), None)
}

fn status_str(s: DocStatus) -> &'static str {
    match s {
        DocStatus::Pending => "pending",
        DocStatus::Indexing => "indexing",
        DocStatus::Ready => "ready",
        DocStatus::Failed => "failed",
    }
}

impl DocIntelServer {
    fn chunk_out(&self, c: Chunk) -> Result<ChunkOut, ErrorData> {
        let citation = self
            .engine
            .store
            .citation(&c.doc_id, c.page_no, c.page_char_start, c.page_char_end)
            .map_err(internal)?;
        Ok(ChunkOut {
            chunk_id: c.id,
            text: c.text,
            citation,
        })
    }
}

#[tool_router(vis = "pub(crate)")]
impl DocIntelServer {
    #[tool(description = SEARCH_DESCRIPTION)]
    pub async fn search(
        &self,
        Parameters(p): Parameters<SearchParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if p.queries.is_empty() || p.queries.len() > MAX_QUERIES {
            return Err(invalid(format!(
                "`queries` must contain 1 to {MAX_QUERIES} entries (got {})",
                p.queries.len()
            )));
        }
        if p.queries.iter().all(|q| q.trim().is_empty()) {
            return Err(invalid(
                "`queries` must contain at least one non-empty query",
            ));
        }
        let limit = p.limit.unwrap_or(DEFAULT_LIMIT);
        if limit == 0 || limit > MAX_LIMIT {
            return Err(invalid(format!(
                "`limit` must be 1 to {MAX_LIMIT} (got {limit})"
            )));
        }
        let offset = p.cursor.unwrap_or(0);
        let engine = &self.engine;
        let hits = engine
            .index
            .search(
                &p.queries,
                limit as usize,
                offset as usize,
                p.path_prefix.as_deref(),
            )
            .map_err(internal)?;
        let full = hits.len() == limit as usize;
        let mut out = Vec::with_capacity(hits.len());
        for h in hits {
            // Index and store can briefly disagree during re-indexing; skip such hits.
            let Some(c) = engine.store.chunk(&h.chunk_id).map_err(internal)? else {
                continue;
            };
            let (start, end) = match (
                h.spans.iter().map(|s| s.0).min(),
                h.spans.iter().map(|s| s.1).max(),
            ) {
                (Some(s), Some(e)) => (c.page_char_start + s, c.page_char_start + e),
                _ => (c.page_char_start, c.page_char_end),
            };
            let citation = engine
                .store
                .citation(&c.doc_id, c.page_no, start, end)
                .map_err(internal)?;
            out.push(SearchHit {
                chunk_id: c.id,
                score: h.score,
                passage: c.text,
                citation,
            });
        }
        json(&SearchResult {
            hits: out,
            next_cursor: full.then(|| offset + limit),
            partial: engine.progress.running.load(Ordering::SeqCst),
        })
    }

    #[tool(
        description = "Get a chunk by id plus `context` neighbouring chunks before and after it, each with a citation."
    )]
    pub async fn get_chunk(
        &self,
        Parameters(p): Parameters<GetChunkParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let context = p.context.unwrap_or(DEFAULT_CONTEXT);
        if context > MAX_CONTEXT {
            return Err(invalid(format!(
                "`context` must be 0 to {MAX_CONTEXT} (got {context})"
            )));
        }
        let chunks = self
            .engine
            .store
            .neighbours(&p.chunk_id, context)
            .map_err(internal)?;
        if chunks.is_empty() {
            return Err(invalid(format!("unknown chunk_id {:?}", p.chunk_id)));
        }
        let chunks = chunks
            .into_iter()
            .map(|c| self.chunk_out(c))
            .collect::<Result<_, _>>()?;
        json(&GetChunkResult { chunks })
    }

    #[tool(
        description = "Get the exact text of a page character range [char_start, char_end) (max 20000 chars) as a citation with quote, boxes and location."
    )]
    pub async fn get_text(
        &self,
        Parameters(p): Parameters<GetTextParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if p.char_start > p.char_end {
            return Err(invalid("`char_start` must not exceed `char_end`"));
        }
        if p.char_end - p.char_start > MAX_TEXT_CHARS {
            return Err(invalid(format!(
                "range too long: at most {MAX_TEXT_CHARS} chars per call"
            )));
        }
        let citation = self
            .engine
            .store
            .citation(
                &p.doc_id,
                p.page,
                p.char_start as usize,
                p.char_end as usize,
            )
            .map_err(|e| invalid(format!("{e:#}")))?;
        json(&citation)
    }

    #[tool(
        description = "Get the full text of one page, its text source and a citation covering the whole page."
    )]
    pub async fn get_page_text(
        &self,
        Parameters(p): Parameters<GetPageTextParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = &self.engine.store;
        let page = store
            .page(&p.doc_id, p.page)
            .map_err(internal)?
            .ok_or_else(|| invalid(format!("document {:?} has no page {}", p.doc_id, p.page)))?;
        let len = page.text.chars().count();
        let citation = store
            .citation(&p.doc_id, p.page, 0, len)
            .map_err(|e| invalid(format!("{e:#}")))?;
        json(&PageTextResult {
            text: page.text,
            source: page.source,
            citation,
        })
    }

    #[tool(
        description = "List indexed documents (50 per page) with status, language, title and page count."
    )]
    pub async fn list_documents(
        &self,
        Parameters(p): Parameters<ListDocumentsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut docs = self.engine.store.documents().map_err(internal)?;
        if let Some(prefix) = &p.path_prefix {
            docs.retain(|d| d.path.starts_with(prefix.as_str()));
        }
        docs.sort_by(|a, b| a.path.cmp(&b.path));
        let offset = p.cursor.unwrap_or(0) as usize;
        let end = (offset + DOCUMENTS_PAGE_SIZE).min(docs.len());
        let next_cursor = (end < docs.len()).then_some(end as u32);
        let documents = docs
            .into_iter()
            .skip(offset)
            .take(DOCUMENTS_PAGE_SIZE)
            .map(|d| DocumentOut {
                doc_id: d.id,
                path: d.path,
                status: status_str(d.status).to_string(),
                error: d.error,
                lang: d.lang,
                title: d.meta.title,
                page_count: d.page_count,
            })
            .collect();
        json(&ListDocumentsResult {
            documents,
            next_cursor,
        })
    }

    #[tool(
        description = "Indexing progress: total, done and failed documents, whether indexing is running, and the number of indexed chunks."
    )]
    pub async fn index_status(&self) -> Result<CallToolResult, ErrorData> {
        let p = &self.engine.progress;
        json(&IndexStatus {
            total: p.total.load(Ordering::SeqCst),
            done: p.done.load(Ordering::SeqCst),
            failed: p.failed.load(Ordering::SeqCst),
            running: p.running.load(Ordering::SeqCst),
            chunks: self.engine.index.num_chunks(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use docintel_core::Citation;
    use docintel_engine::Engine;
    use rmcp::model::ErrorCode;
    use serde::de::DeserializeOwned;
    use tempfile::TempDir;

    use super::*;
    use crate::test_pdf::make_pdf;

    const TXT: &str = "The quarterly maintenance report describes how the hydraulic pump failed during testing.\n\nEngineers replaced the damaged seal and the pump worked again without any further leaks.";
    const PDF_P1: &str =
        "The warranty contract covers every hydraulic component for five full years.";
    const PDF_P2: &str =
        "Customers must register their product online within thirty days of purchase.";

    fn setup(extra_txt: usize) -> (TempDir, DocIntelServer) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("docs");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("report.txt"), TXT).unwrap();
        make_pdf(&root.join("contract.pdf"), &[PDF_P1, PDF_P2]);
        std::fs::create_dir_all(root.join("extra")).unwrap();
        for i in 0..extra_txt {
            std::fs::write(
                root.join(format!("extra/note{i:03}.txt")),
                format!("This short note number {i} talks about nothing in particular today."),
            )
            .unwrap();
        }
        let engine = Engine::open(&root, &tmp.path().join("index")).unwrap();
        engine.run_full_scan(1).unwrap();
        (tmp, DocIntelServer::new(engine))
    }

    fn parse<T: DeserializeOwned>(r: CallToolResult) -> T {
        let text = &r.content[0].as_text().expect("text content").text;
        serde_json::from_str(text).unwrap()
    }

    fn search_params(queries: &[&str]) -> Parameters<SearchParams> {
        Parameters(SearchParams {
            queries: queries.iter().map(|s| s.to_string()).collect(),
            limit: None,
            cursor: None,
            path_prefix: None,
        })
    }

    #[tokio::test]
    async fn search_returns_citation_with_quote_matching_page_text() {
        let (_tmp, s) = setup(0);
        let r: SearchResult = parse(
            s.search(search_params(&["hydraulic pump", "warranty"]))
                .await
                .unwrap(),
        );
        assert!(!r.partial);
        assert!(r.next_cursor.is_none());
        let paths: Vec<&str> = r.hits.iter().map(|h| h.citation.path.as_str()).collect();
        assert!(paths.contains(&"report.txt"), "{paths:?}");
        assert!(paths.contains(&"contract.pdf"), "{paths:?}");
        for h in &r.hits {
            let c = &h.citation;
            assert!(!c.quote.is_empty());
            let lower = c.quote.to_lowercase();
            assert!(
                lower.starts_with("hydraulic")
                    || lower.starts_with("pump")
                    || lower.starts_with("warranty"),
                "quote should start at first span: {:?}",
                c.quote
            );
            assert!(h.passage.contains(&c.quote), "{:?} not in passage", c.quote);
            let t: Citation = parse(
                s.get_text(Parameters(GetTextParams {
                    doc_id: c.doc_id.clone(),
                    page: c.page,
                    char_start: c.char_start as u32,
                    char_end: c.char_end as u32,
                }))
                .await
                .unwrap(),
            );
            assert_eq!(t.quote, c.quote);
        }
        let pdf_hit = r
            .hits
            .iter()
            .find(|h| h.citation.path == "contract.pdf")
            .unwrap();
        assert_eq!(pdf_hit.citation.page, 1);
        assert!(!pdf_hit.citation.boxes.is_empty());
    }

    #[tokio::test]
    async fn search_paginates_with_cursor() {
        let (_tmp, s) = setup(0);
        let mut p = search_params(&["hydraulic"]);
        p.0.limit = Some(1);
        let r1: SearchResult = parse(s.search(p).await.unwrap());
        assert_eq!(r1.hits.len(), 1);
        assert_eq!(r1.next_cursor, Some(1));
        let mut p = search_params(&["hydraulic"]);
        p.0.limit = Some(1);
        p.0.cursor = r1.next_cursor;
        let r2: SearchResult = parse(s.search(p).await.unwrap());
        assert_eq!(r2.hits.len(), 1);
        assert_ne!(r1.hits[0].chunk_id, r2.hits[0].chunk_id);
    }

    #[tokio::test]
    async fn search_rejects_empty_queries() {
        let (_tmp, s) = setup(0);
        let e = s.search(search_params(&[])).await.unwrap_err();
        assert_eq!(e.code, ErrorCode::INVALID_PARAMS);
        let e = s.search(search_params(&["a"; 11])).await.unwrap_err();
        assert_eq!(e.code, ErrorCode::INVALID_PARAMS);
        let mut p = search_params(&["pump"]);
        p.0.limit = Some(51);
        assert_eq!(
            s.search(p).await.unwrap_err().code,
            ErrorCode::INVALID_PARAMS
        );
    }

    #[tokio::test]
    async fn get_text_out_of_range_is_invalid_params() {
        let (_tmp, s) = setup(0);
        let doc_id = docintel_core::doc_id_for("report.txt");
        let call = |start, end, page| {
            s.get_text(Parameters(GetTextParams {
                doc_id: doc_id.clone(),
                page,
                char_start: start,
                char_end: end,
            }))
        };
        let ok: Citation = parse(call(4, 13, 1).await.unwrap());
        assert_eq!(ok.quote, "quarterly");
        assert_eq!(ok.line, Some(1));
        for (start, end, page) in [(0, 100_000, 1), (10, 5, 1), (0, 5, 99), (0, 20_001, 1)] {
            let e = call(start, end, page).await.unwrap_err();
            assert_eq!(e.code, ErrorCode::INVALID_PARAMS, "{start}..{end} p{page}");
        }
    }

    #[tokio::test]
    async fn get_chunk_with_context() {
        let (_tmp, s) = setup(0);
        let doc_id = docintel_core::doc_id_for("contract.pdf");
        let p2 = docintel_core::chunk_id(&doc_id, 2, 0);
        let r: GetChunkResult = parse(
            s.get_chunk(Parameters(GetChunkParams {
                chunk_id: p2.clone(),
                context: None,
            }))
            .await
            .unwrap(),
        );
        assert_eq!(r.chunks.len(), 2);
        assert_eq!(r.chunks[1].chunk_id, p2);
        assert_eq!(r.chunks[0].citation.page, 1);
        for c in &r.chunks {
            assert_eq!(c.citation.quote, c.text);
        }
        let r: GetChunkResult = parse(
            s.get_chunk(Parameters(GetChunkParams {
                chunk_id: p2.clone(),
                context: Some(0),
            }))
            .await
            .unwrap(),
        );
        assert_eq!(r.chunks.len(), 1);
        for (id, ctx) in [("nope".to_string(), None), (p2, Some(6))] {
            let e = s
                .get_chunk(Parameters(GetChunkParams {
                    chunk_id: id,
                    context: ctx,
                }))
                .await
                .unwrap_err();
            assert_eq!(e.code, ErrorCode::INVALID_PARAMS);
        }
    }

    #[tokio::test]
    async fn get_page_text_returns_whole_page() {
        let (_tmp, s) = setup(0);
        let doc_id = docintel_core::doc_id_for("contract.pdf");
        let r: PageTextResult = parse(
            s.get_page_text(Parameters(GetPageTextParams {
                doc_id: doc_id.clone(),
                page: 2,
            }))
            .await
            .unwrap(),
        );
        assert!(r.text.contains("thirty days"));
        assert_eq!(r.citation.quote, r.text);
        let e = s
            .get_page_text(Parameters(GetPageTextParams { doc_id, page: 3 }))
            .await
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::INVALID_PARAMS);
    }

    #[tokio::test]
    async fn list_documents_paginates() {
        let (_tmp, s) = setup(DOCUMENTS_PAGE_SIZE);
        let call = |prefix: Option<&str>, cursor| {
            s.list_documents(Parameters(ListDocumentsParams {
                path_prefix: prefix.map(str::to_string),
                cursor,
            }))
        };
        let r1: ListDocumentsResult = parse(call(None, None).await.unwrap());
        assert_eq!(r1.documents.len(), DOCUMENTS_PAGE_SIZE);
        assert_eq!(r1.next_cursor, Some(DOCUMENTS_PAGE_SIZE as u32));
        let r2: ListDocumentsResult = parse(call(None, r1.next_cursor).await.unwrap());
        assert_eq!(r2.documents.len(), 2);
        assert!(r2.next_cursor.is_none());
        let pdf = r2
            .documents
            .iter()
            .chain(&r1.documents)
            .find(|d| d.path == "contract.pdf")
            .unwrap();
        assert_eq!(pdf.status, "ready");
        assert_eq!(pdf.page_count, 2);
        assert_eq!(pdf.lang.as_deref(), Some("text_en"));
        let r: ListDocumentsResult = parse(call(Some("report"), None).await.unwrap());
        assert_eq!(r.documents.len(), 1);
        assert_eq!(r.documents[0].path, "report.txt");
    }

    #[tokio::test]
    async fn index_status_reports_progress() {
        let (_tmp, s) = setup(0);
        let r: IndexStatus = parse(s.index_status().await.unwrap());
        assert_eq!((r.total, r.done, r.failed, r.running), (2, 2, 0, false));
        assert!(r.chunks >= 3);
    }

    #[test]
    fn server_info_and_tools() {
        let tmp = tempfile::tempdir().unwrap();
        let engine: Arc<Engine> =
            Engine::open(Path::new(tmp.path()), &tmp.path().join("idx")).unwrap();
        let s = DocIntelServer::new(engine);
        let info = rmcp::ServerHandler::get_info(&s);
        assert_eq!(info.server_info.name, "docintel");
        assert!(info.capabilities.tools.is_some());
        let mut names: Vec<String> = s
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "get_chunk",
                "get_page_text",
                "get_text",
                "index_status",
                "list_documents",
                "search"
            ]
        );
    }
}
