# 0009. Nix for dev shell, builds and Docker image

Date: 2026-12-11
Status: Superseded by 0010

## Context
Contributors and CI must use identical tooling, and releases should be reproducible.

## Decision
A flake provides the dev shell (pinned Rust toolchain, libpdfium, sqlite, test tools), builds the binary (`nix build`) and the Docker image (`nix build .#docker`, dockerTools). No Dockerfile. CI runs inside `nix develop`.

## Consequences
Fully reproducible Linux builds and image. macOS builds via Nix on macOS runners; Windows needs extra work (cross-compilation or a separate cargo job).
