# docintel

Point it at a folder of PDFs, `.txt` and `.md` files and let your AI assistant search
them over MCP. Every result carries an exact citation: file, page, character offsets,
the quoted text, and the boxes on the PDF page.

Everything runs locally; no document content leaves your machine.

## Quick start

```sh
# 1. Build (inside the Nix dev shell, which provides Rust and libpdfium)
nix develop -c cargo build --release

# 2. Run against your documents
nix develop -c ./target/release/docintel /path/to/docs
```

Outside Nix, the binary needs `libpdfium` at runtime: set `PDFIUM_DYNAMIC_LIB_PATH`
to the directory containing it (prebuilt: https://github.com/bblanchon/pdfium-binaries).

The server answers immediately and indexes in the background. The index is written to
`<docs>/.docintel/` and only changed files are re-indexed on the next start.

## Connect your AI client

The client starts `docintel` itself and talks to it over stdio.

Claude Desktop / most MCP clients:

```json
{
  "mcpServers": {
    "docintel": {
      "command": "/abs/path/to/docintel",
      "args": ["/path/to/docs"],
      "env": { "PDFIUM_DYNAMIC_LIB_PATH": "/abs/path/to/pdfium/lib" }
    }
  }
}
```

OpenCode (`opencode.json`):

```json
{
  "mcp": {
    "docintel": {
      "type": "local",
      "command": ["/abs/path/to/docintel", "/path/to/docs"],
      "environment": { "PDFIUM_DYNAMIC_LIB_PATH": "/abs/path/to/pdfium/lib" }
    }
  }
}
```

Then just ask, e.g. *"Which documents discuss liability for damages? Quote the
passages with page numbers."*

## Tools

| Tool | What it does |
|---|---|
| `search` | Keyword search; pass several phrasings (synonyms, translations) in `queries` |
| `get_chunk` | A passage plus its neighbours |
| `get_text` | Exact text for a page + char range (to verify a quote) |
| `get_page_text` | Full text of one page |
| `list_documents` | Indexed files and their status |
| `index_status` | Indexing progress |

## Options

| Flag | Env | Default |
|---|---|---|
| `--index-dir DIR` | `DOCINTEL_INDEX_DIR` | `<docs>/.docintel` |
| `--workers N` | `DOCINTEL_WORKERS` | number of CPUs |
| `--transport stdio` | `DOCINTEL_TRANSPORT` | `stdio` |

If the docs folder is read-only, pass `--index-dir` with a writable location.
Logs go to stderr (`RUST_LOG=debug` for more).

## Container

```sh
podman build -t docintel .
podman run -i --rm -v /path/to/docs:/data:ro -v docintel-index:/index docintel
```

As an MCP client command:
`{"command": "podman", "args": ["run", "-i", "--rm", "-v", "/path/to/docs:/data:ro", "-v", "docintel-index:/index", "docintel"]}`
(`docker` works the same way.)

## Current limitations

- Scanned PDFs (no text layer) are not OCR'd yet.
- Keyword search only: matching is by words, not meaning.
- stdio only; HTTP transport is planned.

## Development

```sh
nix develop            # toolchain + pdfium
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Design: `docs/superpowers/specs/`, decisions: `docs/adr/`.
