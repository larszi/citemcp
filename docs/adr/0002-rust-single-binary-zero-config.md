# 0002. Rust, single binary, zero-config

Date: 2026-12-11
Status: Accepted

## Context
docintel is a product. Users should run it with one argument (the documents path), as a binary or Docker image, without installing anything.

## Decision
Write it in Rust as a Cargo workspace producing one binary `docintel <path>`. All other settings are optional flags/env vars with defaults. The only non-Rust runtime piece is a bundled libpdfium.

## Consequences
No Python/JVM sidecars. Libraries that only exist in Python (e.g. Docling) are out unless run as a separate service.
