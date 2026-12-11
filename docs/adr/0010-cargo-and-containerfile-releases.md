# 0010. Releases via cargo and Containerfile; Nix for the dev shell only

Date: 2026-12-11
Status: Accepted (supersedes 0009)

## Context
ADR 0009 used Nix to build the binary and Docker image too. Nix builds cover Linux well, but macOS and especially Windows need extra work, and a Containerfile is more familiar to users and contributors.

## Decision
- Nix (`flake.nix`) provides only the developer shell.
- Release binaries are built with `cargo build --release` in per-platform CI jobs; libpdfium is shipped next to the binary.
- The container image is built from a multi-stage `Containerfile` (podman or docker): Rust build stage, prebuilt libpdfium (bblanchon/pdfium-binaries), slim Debian runtime, non-root user, HTTP transport, `/data` and `/index` volumes, port 8080.

## Consequences
Release builds are less hermetic than Nix builds; pin the Rust image and the libpdfium release version before the first public release. The dev shell and release toolchains can drift, so CI should run tests in both.
