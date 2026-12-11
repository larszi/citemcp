# 0006. Citation model: char offsets + per-line boxes

Date: 2026-12-11
Status: Accepted

## Context
The core promise is that every quote can be traced to its exact source.

## Decision
Every text result carries a citation: doc_id, path, page, char_start/char_end in page text, boxes of exactly those characters merged per line (PDF points, top-left origin), source (text_layer|ocr), ocr_confidence, quote. Text files use line/column.

## Consequences
Extraction must keep a 1:1 alignment between page text and char boxes. `verify_quote` and `get_page_image(highlight)` build on this.
