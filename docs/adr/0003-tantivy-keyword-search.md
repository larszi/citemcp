# 0003. Tantivy keyword search, no embeddings in v1

Date: 2026-12-11
Status: Accepted

## Context
Research and legal texts often phrase the same idea differently. Embeddings would help but add models, RAM and indexing time. The client is already an LLM that can rephrase.

## Decision
Use embedded Tantivy (BM25, per-language stemmers for 17 Latin languages). Handle vocabulary mismatch via a multi-query `search` tool whose description instructs the AI to send synonyms/translations, and a `suggest_terms` tool exposing corpus vocabulary.

## Consequences
Paraphrase recall depends on the AI's rephrasing. Chunk storage is designed so a hybrid/semantic layer can be added later without re-parsing. Measured with the quality set.
