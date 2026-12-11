# Release image. Build: podman build -t docintel .   (docker build -f Containerfile . also works)
# Run:   podman run -d -p 127.0.0.1:8080:8080 -v /path/to/docs:/data:ro -v docintel-index:/index docintel
#        MCP endpoint: http://localhost:8080/mcp   (set DOCINTEL_API_KEY to require a bearer token)

FROM docker.io/library/rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p docintel

FROM docker.io/library/debian:bookworm-slim AS pdfium
ARG TARGETARCH
ADD https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-x64.tgz /tmp/pdfium-amd64.tgz
ADD https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-arm64.tgz /tmp/pdfium-arm64.tgz
RUN mkdir /pdfium && tar -xzf /tmp/pdfium-${TARGETARCH:-amd64}.tgz -C /pdfium

FROM docker.io/library/debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 docintel \
    && mkdir /index && chown docintel /index
COPY --from=pdfium /pdfium/lib/libpdfium.so /usr/local/lib/
COPY --from=build /src/target/release/docintel /usr/local/bin/docintel
ENV PDFIUM_DYNAMIC_LIB_PATH=/usr/local/lib \
    DOCINTEL_TRANSPORT=http \
    DOCINTEL_LISTEN=0.0.0.0:8080 \
    DOCINTEL_INDEX_DIR=/index
USER docintel
VOLUME ["/data", "/index"]
EXPOSE 8080
ENTRYPOINT ["docintel"]
CMD ["/data"]
