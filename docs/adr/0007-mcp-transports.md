# 0007. MCP over stdio and Streamable HTTP (rmcp)

Date: 2026-12-11
Status: Accepted

## Context
Local AI clients launch servers over stdio; Docker/hosted use needs a network transport.

## Decision
Use rmcp (official Rust SDK). stdio is the default for the binary; Streamable HTTP (axum) is the default in Docker, with optional API key via DOCINTEL_API_KEY. Tools are shared between transports and are read-only.

## Consequences
One tool implementation, two entry points. Auth is minimal (single key) in v1.
