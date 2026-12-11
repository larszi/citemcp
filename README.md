<div align="center">

# CiteMCP

**AI document search with exact citations**

Let Claude, OpenCode and other AI assistants search your PDFs —
and quote them with file, page and position. Runs locally.

[![CI](https://github.com/larszi/citemcp/actions/workflows/ci.yml/badge.svg)](https://github.com/larszi/citemcp/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![MCP](https://img.shields.io/badge/MCP-Streamable%20HTTP%20%7C%20stdio-6f42c1)
![Rust](https://img.shields.io/badge/built%20with-Rust-dea584)

[Quick start](#quick-start) · [Use cases](docs/use-cases.md) · [Tools](#tools) · [Options](#options)

</div>

---

AI assistants answer from what they learned in training: often outdated, sometimes
wrong, never with a source. CiteMCP changes **what the answer is based on**: you choose
the documents — current laws, peer-reviewed papers, official guidance — and the
assistant answers from those, quoting them with a citation you can check:

```text
You:  Which entities must report significant security incidents under NIS-2?

AI:   "Besonders wichtige" und "wichtige Einrichtungen" müssen dem BSI erhebliche
      Sicherheitsvorfälle melden …
      — BSI_nis-2-meldepflicht-onepager.pdf, p. 1, chars 6–795
```

## Why CiteMCP

- 📚 **Answers from sources you trust.** The assistant works from the documents you
  put in the folder, not from half-remembered training data. Use the current version
  of a law, the published paper, the official guidance.
- 🎯 **Fewer hallucinations.** Quotes come straight from the indexed text. If something
  is not in your documents, the search finds nothing, and the assistant can say so.
- 📍 **Exact citations.** File, page, character range, the quoted text and its boxes on
  the PDF page. No "somewhere in chapter 3".
- ✅ **Verifiable.** The AI can re-read any range with `get_text`, so quotes can be checked
  instead of trusted.
- 🔒 **Local and private.** Parsing, indexing and search run on your machine. No document
  content is sent anywhere.
- 🌍 **Multilingual.** Language detection and stemming for German, English, French,
  Spanish, Italian, Dutch and other Latin-script languages.
- ⚡ **Fast and incremental.** Rust + Tantivy. Hundreds of PDFs in minutes; only changed
  files are re-indexed.
- 🔌 **Works with any MCP client.** Streamable HTTP (container) or stdio (binary).

## Use cases

| | Who | Example question |
|---|---|---|
| 🎓 | **Thesis & coursework** | *"Which of my sources define 'digital sovereignty'? Quote each definition with page."* |
| 🔬 | **Research** | *"Which papers report results on transformer pruning, and with what numbers?"* |
| ⚖️ | **Large EU laws** | *"Where does the AI Act define high-risk systems? Give me the article text."* |
| 🛡️ | **NIS-2 & compliance** | *"What must we report to the BSI, and by when? Cite the guidance."* |
| 🏢 | **Internal knowledge** | *"What does our security policy say about remote access?"* |

➡️ Walkthroughs with real queries: **[docs/use-cases.md](docs/use-cases.md)**

## Quick start

**1. Start the server** with your document folder:

```sh
git clone https://github.com/larszi/citemcp && cd citemcp
podman build -t citemcp .            # or: docker build -f Containerfile -t citemcp .
podman run -d --name citemcp -p 127.0.0.1:8090:8090 \
  -v /path/to/your/docs:/data:ro \
  -v citemcp-index:/index \
  citemcp
```

The MCP endpoint is `http://localhost:8090/mcp`. Indexing starts in the background;
the server answers right away.

**2. Add it to your AI client:**

<details open>
<summary><b>OpenCode</b> (<code>opencode.json</code>)</summary>

```json
{
  "mcp": {
    "citemcp": { "type": "remote", "url": "http://localhost:8090/mcp" }
  }
}
```
</details>

<details>
<summary><b>Claude Code</b></summary>

```sh
claude mcp add --transport http citemcp http://localhost:8090/mcp
```
</details>

<details>
<summary><b>Any other MCP client</b></summary>

Use the Streamable HTTP URL `http://localhost:8090/mcp`. Clients that only support
stdio can launch the binary instead, see [Running without a container](#running-without-a-container).
</details>

**3. Ask.** *"Search my documents for the reporting obligations and quote them with
page numbers."*

> **Tip:** ask the assistant to "quote only from `citation.quote`" — CiteMCP's tool
> descriptions already nudge it to, and to search with synonyms and translations.

## How it works

```text
 your folder ──▶ extract text + per-character boxes (pdfium)
                 ──▶ split into page-bounded passages
                 ──▶ SQLite (positions)  +  Tantivy (search)
                                   ▲
 AI assistant ◀── MCP ── search · read · verify ──┘
```

Every hit is resolved back to the exact characters on the page, so the citation points
at the quoted words, not just the document.

## Tools

| Tool | What it does |
|---|---|
| `search` | Keyword search with several phrasings at once (synonyms, abbreviations, translations) |
| `get_chunk` | A passage plus its neighbours for context |
| `get_text` | Exact text for a page and character range — to verify a quote |
| `get_page_text` | Full text of one page |
| `list_documents` | Indexed files with status, language and page count |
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

## Limitations & roadmap

| Status | |
|---|---|
| ✅ | Digital PDFs, `.txt`, `.md`; exact citations; HTTP + stdio; API key |
| 🚧 | OCR for scanned PDFs |
| 🚧 | Figures and page images (`get_figure`, `get_page_image`) |
| 🚧 | `verify_quote`, `find_exact`, `suggest_terms`, outlines, related passages |
| 🚧 | Folder watching (today: changes are picked up on restart) |

Search is keyword-based (BM25): it matches words, not meaning. The assistant
compensates by searching with several phrasings. The API key is a single shared token;
put a TLS reverse proxy in front for remote use.

## Using it responsibly

CiteMCP is meant to make AI answers **checkable**, not to write your thesis. Follow your
university's or employer's rules on AI use, read the cited passages yourself, and cite
the original documents — not the assistant. For legal and compliance questions, the
quoted text is a starting point, not legal advice.

## Development

```sh
nix develop                                   # Rust toolchain + pdfium
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Contributor and agent guide: [AGENTS.md](AGENTS.md) · Design: [docs/superpowers/specs](docs/superpowers/specs/) · Decisions: [docs/adr](docs/adr/)

## License

Apache-2.0, see [LICENSE](LICENSE).
