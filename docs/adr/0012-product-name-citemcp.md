# 0012. Product name: CiteMCP

Date: 2026-12-11
Status: Accepted

## Context
The working name "docintel" is generic and collides with Azure "Document Intelligence".
Candidates checked: Citadel (taken by several popular projects, incl. a Claude Code tool),
Pinpoint/Folio/Verbatim/Marginalia/Scriptorium (crates taken), "AI Document Searcher"
(too generic to be found), cite-for-ai (confused with "how to cite ChatGPT").

## Decision
Name the product **CiteMCP**, subtitle "AI document search with exact citations".
Binary `citemcp`, crates `citemcp-*`, env vars `CITEMCP_*`, index dir `.citemcp`,
image `citemcp`. Discoverability comes from the subtitle and README wording aimed at
researchers and students.

## Consequences
The name ties the product to MCP; a future REST/web UI would still use the brand.
Existing indexes in `.docintel/` are not migrated (re-index on first start).
