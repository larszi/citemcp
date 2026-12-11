# 0004. Rust-native PDF parsing (pdfium-render + ocrs) instead of Docling

Date: 2026-12-11
Status: Accepted

## Context
Docling has strong layout and figure detection but is Python-only, slow on CPU, and gives element-level (not word-level) boxes. Tesseract requires system libraries.

## Decision
Use pdfium-render for text, per-character boxes, rendering, metadata and bookmarks; ocrs (pure Rust) for pages without a usable text layer; rule-based figure detection (image objects + caption patterns).

## Consequences
Exact per-character quote boxes and fast indexing. Weaker figure detection and reading order on complex layouts until an ONNX layout model is added. ocrs is less accurate than Tesseract.
