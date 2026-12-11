# Release image. Build: podman build -t citemcp .   (docker build -f Containerfile . also works)
# Run:   podman run -d -p 127.0.0.1:8090:8090 -v /path/to/docs:/data:ro -v citemcp-index:/index citemcp
#        MCP endpoint: http://localhost:8090/mcp   (set CITEMCP_API_KEY to require a bearer token)

ARG RUST_VERSION=1.100.1
ARG PDFIUM_RELEASE=chromium/8206

FROM docker.io/library/rust:${RUST_VERSION}-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p citemcp

FROM docker.io/library/debian:bookworm-slim AS pdfium
ARG TARGETARCH
ARG PDFIUM_RELEASE
ADD https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_RELEASE}/pdfium-linux-x64.tgz /tmp/pdfium-amd64.tgz
ADD https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_RELEASE}/pdfium-linux-arm64.tgz /tmp/pdfium-arm64.tgz
RUN mkdir /pdfium && tar -xzf /tmp/pdfium-${TARGETARCH:-amd64}.tgz -C /pdfium

FROM docker.io/library/debian:bookworm-slim
LABEL org.opencontainers.image.source="https://github.com/larszi/citemcp" \
      org.opencontainers.image.description="CiteMCP: AI document search with exact citations" \
      org.opencontainers.image.licenses="Apache-2.0"
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 citemcp \
    && mkdir /index && chown citemcp /index
COPY --from=pdfium /pdfium/lib/libpdfium.so /usr/local/lib/
COPY --from=build /src/target/release/citemcp /usr/local/bin/citemcp
ENV PDFIUM_DYNAMIC_LIB_PATH=/usr/local/lib \
    CITEMCP_TRANSPORT=http \
    CITEMCP_LISTEN=0.0.0.0:8090 \
    CITEMCP_INDEX_DIR=/index
USER citemcp
VOLUME ["/data", "/index"]
EXPOSE 8090
ENTRYPOINT ["citemcp"]
CMD ["/data"]
