//! Tool parameter and result types.

use docintel_core::{Citation, TextSource};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchParams {
    /// 1 to 10 alternative phrasings of the query (synonyms, translations, abbreviations).
    pub queries: Vec<String>,
    /// Hits per page (default 10, max 50).
    pub limit: Option<u32>,
    /// Pagination cursor from a previous `next_cursor`.
    pub cursor: Option<u32>,
    /// Only search documents whose path starts with this prefix.
    pub path_prefix: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchHit {
    pub chunk_id: String,
    pub score: f32,
    pub passage: String,
    pub citation: Citation,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<u32>,
    /// True while indexing is still running; results may be incomplete.
    pub partial: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetChunkParams {
    pub chunk_id: String,
    /// Neighbouring chunks to include before and after (default 1, max 5).
    pub context: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChunkOut {
    pub chunk_id: String,
    pub text: String,
    pub citation: Citation,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GetChunkResult {
    pub chunks: Vec<ChunkOut>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetTextParams {
    pub doc_id: String,
    /// 1-based page number.
    pub page: u32,
    /// Start char offset within the page text (inclusive).
    pub char_start: u32,
    /// End char offset within the page text (exclusive); at most 20000 chars after char_start.
    pub char_end: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetPageTextParams {
    pub doc_id: String,
    /// 1-based page number.
    pub page: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PageTextResult {
    pub text: String,
    pub source: TextSource,
    pub citation: Citation,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListDocumentsParams {
    /// Only list documents whose path starts with this prefix.
    pub path_prefix: Option<String>,
    /// Pagination cursor from a previous `next_cursor`.
    pub cursor: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DocumentOut {
    pub doc_id: String,
    pub path: String,
    pub status: String,
    pub error: Option<String>,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub page_count: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ListDocumentsResult {
    pub documents: Vec<DocumentOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IndexStatus {
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub running: bool,
    pub chunks: u64,
}
