# 0011. Container + Streamable HTTP as the default way to run docintel

Date: 2026-12-11
Status: Accepted

## Context
Running the binary over stdio requires users to build it and make libpdfium findable
(`PDFIUM_DYNAMIC_LIB_PATH`). The container already bundles libpdfium.

## Decision
The documented default is the container image serving MCP over Streamable HTTP at
`/mcp` (port 8080), configured into AI clients by URL. The image sets
`DOCINTEL_TRANSPORT=http`, `DOCINTEL_LISTEN=0.0.0.0:8080`, `DOCINTEL_INDEX_DIR=/index`.
Optional `DOCINTEL_API_KEY` enforces `Authorization: Bearer`. Host validation stays
on (localhost only by default, extend with `DOCINTEL_ALLOWED_HOSTS`). The binary keeps
stdio as its own default for local launches. SIGINT/SIGTERM stop the server immediately.

## Consequences
One long-running server can serve several clients/sessions. No TLS in the binary:
remote use needs a reverse proxy. A single shared token is the only auth in v1.
