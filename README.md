# docintel

Local document indexer exposed to AI assistants via MCP. It indexes PDFs, `.txt`
and `.md` files under a folder and offers keyword search with verifiable citations
(file, page, character offsets, boxes).

## Usage

```sh
docintel /path/to/docs
```

This serves MCP over stdio (stdout is the MCP channel; logs go to stderr, `RUST_LOG`
controls verbosity, default `info`). Indexing runs in the background; `index_status`
reports progress.

| Option | Env | Default |
|---|---|---|
| `--index-dir DIR` | `DOCINTEL_INDEX_DIR` | `<PATH>/.docintel` |
| `--workers N` | `DOCINTEL_WORKERS` | number of CPUs |
| `--transport stdio` | `DOCINTEL_TRANSPORT` | `stdio` (`http` is not yet supported) |

If the docs folder is read-only, pass `--index-dir` to a writable location.

Tools: `search`, `get_chunk`, `get_text`, `get_page_text`, `list_documents`, `index_status`.

## MCP client config

```json
{
  "mcpServers": {
    "docintel": { "command": "docintel", "args": ["/path/to/docs"] }
  }
}
```

## Development

```sh
nix develop            # toolchain + pdfium (sets PDFIUM_DYNAMIC_LIB_PATH)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Container

```sh
podman build -t docintel .
podman run -i --rm -v /path/to/docs:/data:ro -v docintel-index:/index docintel
```

As an MCP client command: `{"command": "podman", "args": ["run", "-i", "--rm", "-v", "/path/to/docs:/data:ro", "-v", "docintel-index:/index", "docintel"]}`.
