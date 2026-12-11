//! docintel-store: SQLite store, the single source of truth for positions.
//! See docs/superpowers/specs/2026-12-11-docintel-design.md section 4.

mod boxes;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use anyhow::{anyhow, bail, Context};
use docintel_core::{char_slice, line_col, BBox, Chunk, Citation, DocMeta, PageText, TextSource};
use rusqlite::{params, Connection, OptionalExtension, Row};

pub use boxes::line_boxes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocStatus {
    Pending,
    Indexing,
    Ready,
    Failed,
}

impl DocStatus {
    fn as_str(self) -> &'static str {
        match self {
            DocStatus::Pending => "pending",
            DocStatus::Indexing => "indexing",
            DocStatus::Ready => "ready",
            DocStatus::Failed => "failed",
        }
    }
    fn parse(s: &str) -> anyhow::Result<Self> {
        Ok(match s {
            "pending" => DocStatus::Pending,
            "indexing" => DocStatus::Indexing,
            "ready" => DocStatus::Ready,
            "failed" => DocStatus::Failed,
            _ => bail!("unknown doc status {s:?}"),
        })
    }
}

#[derive(Clone, Debug)]
pub struct DocumentRow {
    pub id: String,
    /// Root-relative path with `/` separators.
    pub path: String,
    pub hash: String,
    pub status: DocStatus,
    pub error: Option<String>,
    pub lang: Option<String>,
    pub meta: DocMeta,
    pub page_count: u32,
}

fn source_str(s: TextSource) -> &'static str {
    match s {
        TextSource::TextLayer => "text_layer",
        TextSource::Ocr => "ocr",
        TextSource::PlainText => "plain_text",
    }
}

fn parse_source(s: &str) -> anyhow::Result<TextSource> {
    Ok(match s {
        "text_layer" => TextSource::TextLayer,
        "ocr" => TextSource::Ocr,
        "plain_text" => TextSource::PlainText,
        _ => bail!("unknown text source {s:?}"),
    })
}

/// Little-endian f32×4 per char; NaN×4 for `None`.
fn encode_boxes(boxes: &[Option<BBox>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(boxes.len() * 16);
    for b in boxes {
        let v = b.map_or([f32::NAN; 4], |b| [b.x0, b.y0, b.x1, b.y1]);
        for f in v {
            out.extend_from_slice(&f.to_le_bytes());
        }
    }
    out
}

fn decode_boxes(blob: &[u8]) -> Vec<Option<BBox>> {
    blob.as_chunks::<16>()
        .0
        .iter()
        .map(|c| {
            let f = |i: usize| f32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap());
            let (x0, y0, x1, y1) = (f(0), f(1), f(2), f(3));
            (!x0.is_nan()).then_some(BBox { x0, y0, x1, y1 })
        })
        .collect()
}

const DOC_COLS: &str = "id, path, hash, status, error, lang, title, author, year, page_count";
const CHUNK_COLS: &str = "id, doc_id, page_no, seq, page_char_start, page_char_end, text";

fn doc_from_row(r: &Row) -> rusqlite::Result<(DocumentRow, String)> {
    Ok((
        DocumentRow {
            id: r.get(0)?,
            path: r.get(1)?,
            hash: r.get(2)?,
            status: DocStatus::Pending,
            error: r.get(4)?,
            lang: r.get(5)?,
            meta: DocMeta {
                title: r.get(6)?,
                author: r.get(7)?,
                year: r.get(8)?,
            },
            page_count: r.get(9)?,
        },
        r.get(3)?,
    ))
}

fn finish_doc((mut d, status): (DocumentRow, String)) -> anyhow::Result<DocumentRow> {
    d.status = DocStatus::parse(&status)?;
    Ok(d)
}

fn chunk_from_row(r: &Row) -> rusqlite::Result<Chunk> {
    Ok(Chunk {
        id: r.get(0)?,
        doc_id: r.get(1)?,
        page_no: r.get(2)?,
        seq: r.get(3)?,
        page_char_start: r.get::<_, i64>(4)? as usize,
        page_char_end: r.get::<_, i64>(5)? as usize,
        text: r.get(6)?,
    })
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub const INDEX_VERSION: i64 = 1;

    /// Open (or create) the database, apply the schema, enable WAL.
    pub fn open(path: &Path) -> anyhow::Result<Store> {
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(include_str!("schema.sql"))?;
        conn.pragma_update(None, "user_version", Self::INDEX_VERSION)?;
        Ok(Store {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn upsert_document(&self, row: &DocumentRow) -> anyhow::Result<()> {
        self.conn().execute(
            "INSERT INTO documents (id, path, hash, status, error, lang, title, author, year, page_count, index_version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET path=excluded.path, hash=excluded.hash, status=excluded.status,
               error=excluded.error, lang=excluded.lang, title=excluded.title, author=excluded.author,
               year=excluded.year, page_count=excluded.page_count, index_version=excluded.index_version",
            params![
                row.id, row.path, row.hash, row.status.as_str(), row.error, row.lang,
                row.meta.title, row.meta.author, row.meta.year, row.page_count, Self::INDEX_VERSION
            ],
        )?;
        Ok(())
    }

    pub fn set_status(&self, doc_id: &str, s: DocStatus, err: Option<&str>) -> anyhow::Result<()> {
        let n = self.conn().execute(
            "UPDATE documents SET status = ?2, error = ?3 WHERE id = ?1",
            params![doc_id, s.as_str(), err],
        )?;
        if n == 0 {
            bail!("unknown document {doc_id}");
        }
        Ok(())
    }

    /// Replace all pages, char boxes and chunks of a document in one transaction.
    pub fn replace_content(
        &self,
        doc_id: &str,
        pages: &[PageText],
        chunks: &[Chunk],
    ) -> anyhow::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        delete_content(&tx, doc_id)?;
        {
            let mut ins_page = tx.prepare(
                "INSERT INTO pages (doc_id, page_no, width_pt, height_pt, source, ocr_confidence, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            let mut ins_boxes =
                tx.prepare("INSERT INTO char_boxes (doc_id, page_no, blob) VALUES (?1, ?2, ?3)")?;
            for p in pages {
                ins_page.execute(params![
                    doc_id,
                    p.page_no,
                    p.width_pt,
                    p.height_pt,
                    source_str(p.source),
                    p.ocr_confidence,
                    p.text
                ])?;
                ins_boxes.execute(params![doc_id, p.page_no, encode_boxes(&p.boxes)])?;
            }
            let mut ins_chunk = tx.prepare(
                "INSERT INTO chunks (id, doc_id, page_no, seq, page_char_start, page_char_end, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for c in chunks {
                ins_chunk.execute(params![
                    c.id,
                    doc_id,
                    c.page_no,
                    c.seq,
                    c.page_char_start as i64,
                    c.page_char_end as i64,
                    c.text
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_document(&self, doc_id: &str) -> anyhow::Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        delete_content(&tx, doc_id)?;
        tx.execute("DELETE FROM documents WHERE id = ?1", [doc_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn document(&self, doc_id: &str) -> anyhow::Result<Option<DocumentRow>> {
        let raw = self
            .conn()
            .query_row(
                &format!("SELECT {DOC_COLS} FROM documents WHERE id = ?1"),
                [doc_id],
                doc_from_row,
            )
            .optional()?;
        raw.map(finish_doc).transpose()
    }

    pub fn documents(&self) -> anyhow::Result<Vec<DocumentRow>> {
        let conn = self.conn();
        let mut st = conn.prepare(&format!("SELECT {DOC_COLS} FROM documents ORDER BY path"))?;
        let rows = st
            .query_map([], doc_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(finish_doc).collect()
    }

    pub fn page(&self, doc_id: &str, page_no: u32) -> anyhow::Result<Option<PageText>> {
        let raw = self
            .conn()
            .query_row(
                "SELECT p.width_pt, p.height_pt, p.source, p.ocr_confidence, p.text, b.blob
                 FROM pages p LEFT JOIN char_boxes b ON b.doc_id = p.doc_id AND b.page_no = p.page_no
                 WHERE p.doc_id = ?1 AND p.page_no = ?2",
                params![doc_id, page_no],
                |r| {
                    Ok((
                        r.get::<_, f32>(0)?,
                        r.get::<_, f32>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<f32>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<Vec<u8>>>(5)?,
                    ))
                },
            )
            .optional()?;
        raw.map(
            |(width_pt, height_pt, source, ocr_confidence, text, blob)| {
                Ok(PageText {
                    page_no,
                    width_pt,
                    height_pt,
                    text,
                    boxes: blob.as_deref().map(decode_boxes).unwrap_or_default(),
                    source: parse_source(&source)?,
                    ocr_confidence,
                })
            },
        )
        .transpose()
    }

    pub fn chunk(&self, chunk_id: &str) -> anyhow::Result<Option<Chunk>> {
        Ok(self
            .conn()
            .query_row(
                &format!("SELECT {CHUNK_COLS} FROM chunks WHERE id = ?1"),
                [chunk_id],
                chunk_from_row,
            )
            .optional()?)
    }

    /// The chunk plus up to `n` chunks before and after it in the same document,
    /// ordered by (page_no, seq). Empty if the chunk does not exist.
    pub fn neighbours(&self, chunk_id: &str, n: u32) -> anyhow::Result<Vec<Chunk>> {
        let conn = self.conn();
        let target = conn
            .query_row(
                "SELECT doc_id, page_no, seq FROM chunks WHERE id = ?1",
                [chunk_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, u32>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((doc_id, page_no, seq)) = target else {
            return Ok(Vec::new());
        };
        let query = |cond: &str, order: &str, limit: u32| -> anyhow::Result<Vec<Chunk>> {
            let mut st = conn.prepare(&format!(
                "SELECT {CHUNK_COLS} FROM chunks WHERE doc_id = ?1 AND (page_no, seq) {cond} (?2, ?3)
                 ORDER BY page_no {order}, seq {order} LIMIT ?4"
            ))?;
            let rows = st.query_map(params![doc_id, page_no, seq, limit], chunk_from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        };
        let mut out = query("<", "DESC", n)?;
        out.reverse();
        out.extend(query(">=", "ASC", n.saturating_add(1))?);
        Ok(out)
    }

    /// Build a citation for the char range `[char_start, char_end)` of a page.
    pub fn citation(
        &self,
        doc_id: &str,
        page_no: u32,
        char_start: usize,
        char_end: usize,
    ) -> anyhow::Result<Citation> {
        let doc = self
            .document(doc_id)?
            .ok_or_else(|| anyhow!("unknown document {doc_id}"))?;
        let page = self
            .page(doc_id, page_no)?
            .ok_or_else(|| anyhow!("document {doc_id} has no page {page_no}"))?;
        let len = page.text.chars().count();
        if char_start > char_end || char_end > len {
            bail!("char range {char_start}..{char_end} out of bounds for page {page_no} ({len} chars)");
        }
        let (boxes, line, column) = if page.source == TextSource::PlainText {
            let (l, c) = line_col(&page.text, char_start);
            (Vec::new(), Some(l), Some(c))
        } else {
            let end = char_end.min(page.boxes.len());
            (
                line_boxes(&page.boxes[char_start.min(end)..end]),
                None,
                None,
            )
        };
        Ok(Citation {
            doc_id: doc.id,
            path: doc.path,
            page: page_no,
            char_start,
            char_end,
            boxes,
            line,
            column,
            source: page.source,
            ocr_confidence: page.ocr_confidence,
            quote: char_slice(&page.text, char_start, char_end).to_string(),
        })
    }
}

fn delete_content(conn: &Connection, doc_id: &str) -> rusqlite::Result<()> {
    for t in ["pages", "char_boxes", "chunks"] {
        conn.execute(&format!("DELETE FROM {t} WHERE doc_id = ?1"), [doc_id])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
