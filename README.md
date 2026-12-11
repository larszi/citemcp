<div align="center">

<img src="docs/assets/banner.webp" alt="CiteMCP — AI document search with exact citations" width="100%">

Let Claude, OpenCode and other AI assistants answer from **your** documents —
and quote them with file, page and position. Runs locally.

[![CI](https://github.com/larszi/citemcp/actions/workflows/ci.yml/badge.svg)](https://github.com/larszi/citemcp/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![MCP](https://img.shields.io/badge/MCP-Streamable%20HTTP%20%7C%20stdio-6f42c1)
![Rust](https://img.shields.io/badge/built%20with-Rust-dea584)

[Quick start](#quick-start) · [Workflows](#example-workflows) · [Use cases](docs/use-cases.md) · [How it works](docs/how-it-works.md) · [Configuration](docs/configuration.md)

</div>

---

AI assistants answer from training data: often outdated, never with a source. CiteMCP
indexes a folder you choose (laws, guidance, papers, archives), and the assistant
answers from it with a citation you can check:

```text
You:  Which entities must report significant security incidents under NIS-2?
AI:   "Besonders wichtige" und "wichtige Einrichtungen" müssen dem BSI erhebliche
      Sicherheitsvorfälle melden …
      — BSI_nis-2-meldepflicht-onepager.pdf, p. 1, chars 6–795
```

- 📚 **Your sources, not training data** — current laws, official guidance, published papers.
- 📍 **Exact citations** — file, page, character range and position on the page; re-checkable with `get_text`.
- 📦 **Built for large collections** — hundreds of PDFs indexed once, searched in milliseconds.
- 🔒 **Local** — nothing leaves your machine. 🌍 Multilingual (de, en, fr, …).

## Quick start

```sh
podman run -d --name citemcp -p 127.0.0.1:8090:8090 \
  -v /path/to/your/docs:/data:ro -v citemcp-index:/index \
  ghcr.io/larszi/citemcp:latest        # docker works the same way
```

Image for amd64 and arm64. Prefer a plain binary? Grab it from the
[releases](https://github.com/larszi/citemcp/releases) (see [configuration](docs/configuration.md)).

Add `http://localhost:8090/mcp` to your AI client:

OpenCode (`opencode.json`):

```json
{ "mcp": { "citemcp": { "type": "remote", "url": "http://localhost:8090/mcp" } } }
```

```sh
# Claude Code
claude mcp add --transport http citemcp http://localhost:8090/mcp
```

## Example workflows

### 1. Collect the sources, then ask

Build the folder first — with your assistant or by hand — then let CiteMCP index it.

```text
You:  Download the official NIS-2 directive (EUR-Lex, EN and DE), the German BSIG,
      and all NIS-2 guidance PDFs from bsi.bund.de into ~/Documents/nis2/.
      Use clear file names like EU_2022-2555_NIS2_EN.pdf.
```

```sh
podman run -d --name nis2 -p 127.0.0.1:8090:8090 \
  -v ~/Documents/nis2:/data:ro -v nis2-index:/index ghcr.io/larszi/citemcp
```

```text
You:  Using citemcp: what must we report to the BSI and by when?
      Quote every statement with file and page.
```

### 2. Keep the folder current

Add, replace or delete files, then restart. Only changed files are re-indexed.

```sh
cp ~/Downloads/BSI_new-guidance.pdf ~/Documents/nis2/
podman restart nis2
```

```text
You:  What is the index status? Did any file fail?
```

### 3. Write a report with checked quotes

```text
You:  Draft a one-page summary of the KRITIS evidence requirements (§ 8a BSIG).
      Use only citemcp search results, check each quote with get_text,
      and list the sources with page numbers at the end.
```

### 4. One folder per project

Run one container per collection on its own port and add each as a separate MCP
server (`eu-laws`, `thesis`, `contracts`), so answers never mix sources.

```sh
podman run -d --name thesis -p 127.0.0.1:8091:8090 \
  -v ~/Thesis/sources:/data:ro -v thesis-index:/index ghcr.io/larszi/citemcp
```

More scenarios (EU laws, NIS-2, KRITIS, large archives, theses, research):
**[docs/use-cases.md](docs/use-cases.md)**

## Status

Works today: digital PDFs, `.txt`, `.md`, exact citations, HTTP + stdio, optional API key.
Coming: OCR for scanned PDFs, figures and page images, quote verification, folder watching.
Search is keyword-based (BM25); the assistant searches with several phrasings.

CiteMCP makes answers **checkable** — read the cited passages yourself and follow your
university's or employer's rules on AI. Quoted law is not legal advice.

## More

[How it works](docs/how-it-works.md) · [Configuration & stdio](docs/configuration.md) ·
[Contributing / AGENTS.md](AGENTS.md) · [Design](docs/superpowers/specs/) · [Decisions](docs/adr/)

Apache-2.0, see [LICENSE](LICENSE).
