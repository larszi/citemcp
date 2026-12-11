# 0013. Publish container images to GHCR

Date: 2026-12-11
Status: Superseded by 0014

## Context
Users should run CiteMCP without cloning or building. Code and CI live on GitHub.

## Decision
Publish multi-arch images (linux/amd64, linux/arm64) to `ghcr.io/larszi/citemcp` from
`.github/workflows/release.yml`, authenticated with the built-in `GITHUB_TOKEN`.
Tags: `vX.Y.Z` git tags produce `X.Y.Z`, `X.Y`, `latest` and a GitHub Release; pushes to
`main` produce `edge`; every build also gets `sha-<short>`. The tag must match the Cargo
version. Images are smoke-tested before pushing and carry provenance and SBOM
attestations. Rust and pdfium versions are pinned in the Containerfile.

## Consequences
No extra registry account or secret. The package must be made public once in GitHub's
package settings. Docker Hub can be added later as a mirror.
