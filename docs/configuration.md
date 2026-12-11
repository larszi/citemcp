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

## Verifying the container image

```sh
cosign verify ghcr.io/larszi/citemcp:0.1.0 \
  --certificate-identity-regexp '^https://github.com/larszi/citemcp/.github/workflows/release.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
cosign verify-attestation --type spdxjson ghcr.io/larszi/citemcp:0.1.0 \
  --certificate-identity-regexp '^https://github.com/larszi/citemcp/.github/workflows/release.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## Running without a container

Download `citemcp-<version>-linux-<arch>.tar.gz` from the
[releases](https://github.com/larszi/citemcp/releases), check it, and unpack it:

```sh
# 1. signature of the checksum file (Sigstore keyless)
cosign verify-blob SHA256SUMS --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp '^https://github.com/larszi/citemcp/.github/workflows/release.yml@refs/tags/v' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
# 2. checksums
sha256sum -c SHA256SUMS --ignore-missing
tar -xzf citemcp-0.1.0-linux-x86_64.tar.gz
./citemcp-0.1.0-linux-x86_64/citemcp /path/to/docs --transport http
```

The archive ships `libpdfium.so` next to the binary, which is found automatically.
To use another copy, set `PDFIUM_DYNAMIC_LIB_PATH` to its directory. Lookup order:
`PDFIUM_DYNAMIC_LIB_PATH`, the binary's directory, the current directory, system paths.

For clients that start servers themselves, use stdio:

```json
{ "command": "/abs/path/to/citemcp", "args": ["/path/to/docs"] }
```

To build from source: `nix develop -c cargo build --release` (the Nix shell provides pdfium).

## Development

```sh
nix develop                                   # Rust toolchain + pdfium
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Contributor and agent guide: [AGENTS.md](AGENTS.md) · Design: [docs/superpowers/specs](docs/superpowers/specs/) · Decisions: [docs/adr](docs/adr/)
