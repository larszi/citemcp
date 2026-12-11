# Architecture Decision Records

Format: [Michael Nygard](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions).
One file per decision, numbered, never rewritten. To change a decision, add a new ADR that supersedes the old one.

| # | Title | Status |
|---|---|---|
| 0001 | Record architecture decisions | Accepted |
| 0002 | Rust, single binary, zero-config | Accepted |
| 0003 | Tantivy keyword search, no embeddings in v1 | Accepted |
| 0004 | Rust-native PDF parsing (pdfium-render + ocrs) instead of Docling | Accepted |
| 0005 | SQLite as the single source of truth for positions | Accepted |
| 0006 | Citation model: char offsets + per-line boxes | Accepted |
| 0007 | MCP over stdio and Streamable HTTP (rmcp) | Accepted |
| 0008 | Light relationship graph in SQLite | Accepted |
| 0009 | Nix for dev shell, builds and Docker image | Superseded by 0010 |
| 0010 | Releases via cargo and Containerfile; Nix for the dev shell only | Accepted |
| 0011 | Container + Streamable HTTP as the default way to run | Accepted |
| 0012 | Product name: CiteMCP | Accepted |
| 0013 | Publish container images to GHCR | Superseded by 0014 |
| 0014 | Tag-only releases with binaries, SBOMs and checksums | Accepted |

Note: the default port changed from 8080 to 8090 after ADR 0011 (avoids clashing with common local LLM servers such as llama.cpp).

Template: `0000-template.md`.
