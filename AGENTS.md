# AGENTS.md

Guidance for AI coding agents working on CiteMCP.

## What this is

CiteMCP is a Rust MCP server that indexes a folder of PDFs, `.txt` and `.md` files
and lets AI assistants search them. **Its core promise: every quote returned carries an
exact citation** (file, page, char offsets, quote, per-line boxes on the PDF page).
Anything that could break that promise needs a test.

- Design spec: `docs/superpowers/specs/2026-12-11-citemcp-design.md`
- Decisions: `docs/adr/` (read the index in `docs/adr/README.md`)
- Plans and open follow-ups: `docs/superpowers/plans/`

## Commands

Run everything inside the Nix dev shell (it provides Rust and libpdfium and sets
`PDFIUM_DYNAMIC_LIB_PATH`; PDF tests fail without it):

```sh
nix develop -c cargo test --workspace
nix develop -c cargo clippy --workspace --all-targets -- -D warnings
nix develop -c cargo fmt --all
podman build -t citemcp .        # release image (Containerfile)
```

All three cargo commands must pass before every commit. CI (`.github/workflows/ci.yml`)
additionally runs `nix flake check`, `cargo deny check` (licenses/advisories, config in
`deny.toml`), `cargo doc` with `-D warnings`, and builds plus smoke-tests the container.
New dependencies must use a license allowed in `deny.toml`.

## Layout

| Crate | Responsibility |
|---|---|
| `core` | Shared types (`PageText`, `Chunk`, `Citation`, `BBox`), IDs, `char_slice`, `line_col` |
| `extract` | Text files and PDFs (pdfium-render) → page text aligned 1:1 with per-char boxes |
| `chunker` | Page-bounded chunks with exact char offsets |
| `store` | SQLite; single source of truth for positions; builds `Citation`s |
| `index` | Tantivy; per-language analyzers; hits with char spans |
| `scanner` | Folder walk, blake3 hashes, new/changed/deleted diff |
| `engine` | Pipeline: scan → extract → chunk → store → index; progress, cancel |
| `server` | rmcp MCP tools (read-only) |
| `citemcp` | Binary: CLI, stdio and Streamable HTTP transports, API key |
| `ocr`, `figures`, `graph` | Placeholders for later plans |

Dependency direction: `core` ← everything; `server` → `engine` → `extract`/`chunker`/`store`/`index`/`scanner`; the binary depends on `server` + `engine`. Don't create cycles.

## Invariants (do not break)

- Char offsets are **Unicode char indices**, never bytes, in every public type and tool output.
- `PageText.boxes.len() == PageText.text.chars().count()`; synthetic chars get `None`.
- Coordinates are PDF points with **top-left** origin. Pages are 1-based.
- Chunk text is an exact slice of page text; offsets move, text is never trimmed.
- IDs: `doc_id` = 16 hex of blake3(relative path with `/`); `chunk_id` = `{doc_id}:{page}:{seq}`.
- Positions returned to the AI are always resolved through `store`, not Tantivy.
- In stdio mode, stdout is the MCP channel: log to stderr only.
- One bad file must never stop a scan or crash the server.

## Conventions

- Rust 2021, crate names `citemcp-<name>`, env vars `CITEMCP_*`.
- Shared dependency versions go in `[workspace.dependencies]`; crates use `{ workspace = true }`.
- TDD: write the failing test first. Tests use real files in temp dirs; PDFs are generated with the `make_pdf` test helper.
- Commits: conventional style, e.g. `feat(index): …`, `fix(engine): …`, `docs: …`.
- Architecture-relevant changes get a new ADR in `docs/adr/` (never edit an accepted one; supersede it).
- Verify third-party crate APIs in `~/.cargo/registry/src` or the docs before using them; versions move fast (e.g. rmcp, tantivy).
- Keep the README user-facing; keep the spec and ADRs in sync with behaviour changes.

## Defaults to keep consistent

Binary defaults to stdio; the container defaults to HTTP on `0.0.0.0:8090`, endpoint `/mcp`,
health `/health`, index in `/index`, docs in `/data`. Optional `CITEMCP_API_KEY` enforces
`Authorization: Bearer`.

## Releases

Releases happen **only** from version tags; `main` publishes nothing.

1. Bump `version` in the root `Cargo.toml`, run `cargo build` to update `Cargo.lock`, commit.
2. `git tag -s vX.Y.Z -m vX.Y.Z && git push origin vX.Y.Z` (tags are GPG-signed).
3. `.github/workflows/release.yml` then:
   - checks the tag matches the Cargo version,
   - builds `citemcp-X.Y.Z-linux-{x86_64,aarch64}.tar.gz` (binary + `libpdfium.so`) and
     smoke-tests each packaged binary with `scripts/smoke-test.sh`,
   - builds, smoke-tests and pushes `ghcr.io/larszi/citemcp:{X.Y.Z, X.Y, latest}`
     (amd64 + arm64) with provenance attestations,
   - generates SBOMs of the pushed image (SPDX and CycloneDX),
   - signs the image, its SBOM attestations and `SHA256SUMS` with cosign (keyless),
   - creates a GitHub Release with the archives, SBOMs, `SHA256SUMS` and its signature bundle.

Rust and pdfium versions are pinned in `Containerfile` and `release.yml`
(`RUST_VERSION`, `PDFIUM_RELEASE`); bump them together, deliberately.
