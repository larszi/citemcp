# docintel

Point it at a folder of PDFs, `.txt` and `.md` files and let your AI assistant search
them over MCP. Every result carries an exact citation: file, page, character offsets,
the quoted text, and the boxes on the PDF page.

Everything runs locally; no document content leaves your machine.

## Quick start (container + HTTP)

```sh
podman build -t docintel .          # or: docker build -f Containerfile -t docintel .
podman run -d --name docintel -p 127.0.0.1:8080:8080 \
  -v /path/to/docs:/data:ro \
  -v docintel-index:/index \
  docintel
```

The MCP endpoint is now `http://localhost:8080/mcp` (health check: `/health`).
The server answers immediately and indexes in the background; only changed files are
re-indexed after a restart.

To require a token, add `-e DOCINTEL_API_KEY=<secret>`; clients then send
`Authorization: Bearer <secret>`.

## Add it to your AI client

OpenCode (`opencode.json`):

```json
{
  "mcp": {
    "docintel": {
      "type": "remote",
      "url": "http://localhost:8080/mcp",
      "headers": { "Authorization": "Bearer <secret>" }
    }
  }
}
```

Claude Code:

```sh
claude mcp add --transport http docintel http://localhost:8080/mcp \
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
| `--transport stdio\|http` | `DOCINTEL_TRANSPORT` | `stdio` | `http` |
| `--listen ADDR` | `DOCINTEL_LISTEN` | `127.0.0.1:8080` | `0.0.0.0:8080` |
| `--api-key KEY` | `DOCINTEL_API_KEY` | none | none |
| `--allowed-hosts H1,H2` | `DOCINTEL_ALLOWED_HOSTS` | localhost only | localhost only |
| `--index-dir DIR` | `DOCINTEL_INDEX_DIR` | `<docs>/.docintel` | `/index` |
| `--workers N` | `DOCINTEL_WORKERS` | number of CPUs | number of CPUs |

`--allowed-hosts` is needed when clients reach the server under another hostname
(e.g. `docintel.internal`); requests with other `Host` headers are rejected to prevent
DNS rebinding. Logs go to stderr (`RUST_LOG=debug` for more).

## Running without a container (stdio)

```sh
nix develop -c cargo build --release
```

The binary loads `libpdfium` at runtime; set `PDFIUM_DYNAMIC_LIB_PATH` to its directory
(prebuilt: https://github.com/bblanchon/pdfium-binaries; the Nix shell sets it). Let your
client start it over stdio:

```json
{ "command": "/abs/path/to/docintel", "args": ["/path/to/docs"],
  "env": { "PDFIUM_DYNAMIC_LIB_PATH": "/abs/path/to/pdfium/lib" } }
```

or serve HTTP locally with `docintel /path/to/docs --transport http`.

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
