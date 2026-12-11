# 0005. SQLite as the single source of truth for positions

Date: 2026-12-11
Status: Accepted

## Context
Tantivy highlight offsets are fragment-relative, not document-relative. Citations need stable page offsets and boxes.

## Decision
Store documents, pages, page text, per-char boxes, chunks, figures, outline and graph edges in SQLite (rusqlite, bundled). Tantivy only holds what is needed to search and points back via chunk_id.

## Consequences
Index can be rebuilt from the store. Every position returned to the AI is resolved through the store.
