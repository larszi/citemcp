# 0014. Tag-only releases with binaries, SBOMs and checksums

Date: 2026-12-11
Status: Accepted (supersedes 0013)

## Context
ADR 0013 also published an `edge` image on every push to `main`. Releases should be
deliberate, reproducible and verifiable, and users who do not run containers need
binaries.

## Decision
- Only `vX.Y.Z` tags release; the tag must equal the Cargo version. `main` publishes nothing.
- Artifacts per release:
  - `ghcr.io/larszi/citemcp:{X.Y.Z,X.Y,latest}`, linux/amd64 + linux/arm64, with build
    provenance attestations (GitHub attestations, pushed to the registry);
  - `citemcp-X.Y.Z-linux-{x86_64,aarch64}.tar.gz`: binary + `libpdfium.so` + LICENSE +
    README, built on Ubuntu 22.04 (glibc 2.35), with provenance attestations;
  - SBOMs of the published image in SPDX and CycloneDX JSON (syft);
  - `SHA256SUMS` over all release files; the image digest in the release notes.
- Signing (Sigstore cosign, keyless via GitHub OIDC, identity = `release.yml` on a
  `v*` tag): the image is signed, both SBOMs are attached as signed attestations, and
  `SHA256SUMS` is signed (`SHA256SUMS.sigstore.json`), which covers every archive and SBOM.
  Release tags are GPG-signed by the maintainer.
- Every binary archive and the image are smoke-tested (`scripts/smoke-test.sh`:
  index a PDF and search it over MCP) before publishing.
- The binary looks for libpdfium in `PDFIUM_DYNAMIC_LIB_PATH`, its own directory, the
  current directory, then system paths.

## Consequences
No moving `edge` tag; testing unreleased code means building from source. Windows and
macOS binaries are not provided yet.
