# Plan 1 follow-ups

Collected from per-task and final reviews. Triage at the start of Plan 2.

## Early Plan 2
- Final: parked — process::exit during deletion phase can orphan Tantivy chunks without store row — ruling: real but not user-visible (server skips hits whose chunk is missing from store, Task 8); fix early Plan 2 by deleting from index before store + startup reconcile
- Final: deferred to early Plan 2 — batch Tantivy commits; pdfium global lock limits PDF parallelism (document); spawn_blocking for tool bodies; query parser restricted to text fields; store errors -> internal_error; lang as ISO code; user_version overwrite before Plan 6

## Backlog
- Task 1: minor (deferred): char_slice/line_col edge cases (past-end, inverted, multibyte) untested
- Task 1: minor (deferred): remove unused workspace deps at end of plan
- Task 2: minor (deferred): .md with UTF-8 BOM loses heading title
- Task 3: minor (deferred): no tests for encrypted PDF, metadata, multi-line \r\n handling against real pdfium output
- Task 3: minor (deferred): redundant pdfium-render dev-dep; duplicated bind logic in test helper; document None-box for generated spaces
- Task 4: minor (deferred): chunk-quality tuning (tiny split pieces, undersized last chunk, abbreviations as sentence ends, no test for uppercase-line paragraph rule)
- Task 5: minor (deferred): open() overwrites user_version so old version is unreadable (matters for Plan 6 rebuild); silent box clamp; decode ignores trailing bytes; citation takes lock twice; line_boxes boundary tests
- Task 6: minor (deferred): spans mix terms across queries (document); user query can target non-text fields (chunk_id:, path:) via QueryParser; quadratic byte->char; Nynorsk unmapped; TDD RED not observed (mutation check substituted)
- Task 7: decision: short docs with unreliable language detection fall back to text_fallback (no stemming) — accepted for now
- Task 7: minor (deferred): lang detection joins full text; panic recovery may hit poisoned locks; non-UTF8 names silently skipped; no guard against concurrent run_full_scan (needed by Plan 6 watcher); canonicalize per dir
- Task 8: minor (deferred): store errors in get_text/get_page_text mapped to invalid_params; lang returned as analyzer name (text_en) not ISO code; missing-chunk hits skipped silently; no-spans fallback untested; make_pdf helper duplicated 3x (test-support crate); whitespace-only queries passed through; TDD RED skipped
- Task 9: minor (deferred): e2e always passes --index-dir (default path untested e2e); DOCINTEL_PORT/EXPOSE leftover in Containerfile; scan not cancelled on stdin EOF; engine/tests/pipeline.rs not rustfmt-clean
