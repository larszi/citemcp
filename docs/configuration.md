# Configuration

## Options

| Flag | Env | Default (binary) | Default (container) |
|---|---|---|---|
| `--transport stdio\|http` | `CITEMCP_TRANSPORT` | `stdio` | `http` |
| `--listen ADDR` | `CITEMCP_LISTEN` | `127.0.0.1:8090` | `0.0.0.0:8090` |
| `--api-key KEY` | `CITEMCP_API_KEY` | none | none |
| `--allowed-hosts H1,H2` | `CITEMCP_ALLOWED_HOSTS` | localhost only | localhost only |
| `--index-dir DIR` | `CITEMCP_INDEX_DIR` | `<docs>/.citemcp` | `/index` |
| `--workers N` | `CITEMCP_WORKERS` | number of CPUs | number of CPUs |

- **API key:** with `CITEMCP_API_KEY` set, clients must send `Authorization: Bearer <key>`
  (OpenCode: `"headers": { "Authorization": "Bearer <key>" }`).
- **Other hostnames:** requests are only accepted for `localhost` unless you list the
  hostname in `--allowed-hosts` (protection against DNS rebinding).
- **Logs** go to stderr; `RUST_LOG=debug` for more.

## Running without a container

```sh
nix develop -c cargo build --release
```

The binary loads `libpdfium` at runtime: set `PDFIUM_DYNAMIC_LIB_PATH` to its directory
([prebuilt binaries](https://github.com/bblanchon/pdfium-binaries); the Nix shell sets it).
Let your client start it over stdio:

```json
{ "command": "/abs/path/to/citemcp", "args": ["/path/to/docs"],
  "env": { "PDFIUM_DYNAMIC_LIB_PATH": "/abs/path/to/pdfium/lib" } }
```

or serve HTTP locally: `citemcp /path/to/docs --transport http`.

## Development

```sh
nix develop                                   # Rust toolchain + pdfium
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Contributor and agent guide: [AGENTS.md](AGENTS.md) · Design: [docs/superpowers/specs](docs/superpowers/specs/) · Decisions: [docs/adr](docs/adr/)
