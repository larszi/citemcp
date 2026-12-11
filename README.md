# CiteMCP — AI document search with exact citations

[![CI](https://github.com/larszi/citemcp/actions/workflows/ci.yml/badge.svg)](https://github.com/larszi/citemcp/actions/workflows/ci.yml)

Let Claude, OpenCode and other AI assistants search your PDFs and quote them with
page and position. Runs locally.

Point CiteMCP at a folder of research papers, laws, reports or lecture notes (PDF,
`.txt`, `.md`). Your AI assistant searches them over MCP, and every quote comes with
an exact citation: file, page, character offsets, the quoted text and its boxes on
the PDF page. You can check every statement against the source.

Built for researchers, students and anyone who needs answers they can verify.
No document content leaves your machine.

## Quick start (container + HTTP)

```sh
podman build -t citemcp .          # or: docker build -f Containerfile -t citemcp .
podman run -d --name citemcp -p 127.0.0.1:8090:8090 \
  -v /path/to/docs:/data:ro \
  -v citemcp-index:/index \
  citemcp
```

The MCP endpoint is now `http://localhost:8090/mcp` (health check: `/health`).
The server answers immediately and indexes in the background; only changed files are
re-indexed after a restart.

To require a token, add `-e CITEMCP_API_KEY=<secret>`; clients then send
`Authorization: Bearer <secret>`.

## Add it to your AI client

OpenCode (`opencode.json`):

```json
{
  "mcp": {
    "citemcp": {
      "type": "remote",
      "url": "http://localhost:8090/mcp",
      "headers": { "Authorization": "Bearer <secret>" }
    }
  }
}
```

Claude Code:

```sh
claude mcp add --transport http citemcp http://localhost:8090/mcp \
  --header "Authorization: Bearer <secret>"
```

Any other client that supports Streamable HTTP: use the URL above. Drop the
`Authorization` header if you did not set an API key.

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

| Flag | Env | Default (binary) | Default (container) |
|---|---|---|---|
| `--transport stdio\|http` | `CITEMCP_TRANSPORT` | `stdio` | `http` |
| `--listen ADDR` | `CITEMCP_LISTEN` | `127.0.0.1:8090` | `0.0.0.0:8090` |
| `--api-key KEY` | `CITEMCP_API_KEY` | none | none |
| `--allowed-hosts H1,H2` | `CITEMCP_ALLOWED_HOSTS` | localhost only | localhost only |
| `--index-dir DIR` | `CITEMCP_INDEX_DIR` | `<docs>/.citemcp` | `/index` |
| `--workers N` | `CITEMCP_WORKERS` | number of CPUs | number of CPUs |

`--allowed-hosts` is needed when clients reach the server under another hostname
(e.g. `citemcp.internal`); requests with other `Host` headers are rejected to prevent
DNS rebinding. Logs go to stderr (`RUST_LOG=debug` for more).

## Running without a container (stdio)

```sh
nix develop -c cargo build --release
```

The binary loads `libpdfium` at runtime; set `PDFIUM_DYNAMIC_LIB_PATH` to its directory
(prebuilt: https://github.com/bblanchon/pdfium-binaries; the Nix shell sets it). Let your
client start it over stdio:

```json
{ "command": "/abs/path/to/citemcp", "args": ["/path/to/docs"],
  "env": { "PDFIUM_DYNAMIC_LIB_PATH": "/abs/path/to/pdfium/lib" } }
```

or serve HTTP locally with `citemcp /path/to/docs --transport http`.

## Current limitations

- Scanned PDFs (no text layer) are not OCR'd yet.
- Keyword search only: matching is by words, not meaning.
- The API key is a single shared token; put a TLS reverse proxy in front for remote use.

## Development

```sh
nix develop            # toolchain + pdfium
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Design: `docs/superpowers/specs/`, decisions: `docs/adr/`.

## License

Apache-2.0, see [LICENSE](LICENSE).
