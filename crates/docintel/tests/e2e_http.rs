//! End-to-end: run `docintel --transport http` and talk MCP over Streamable HTTP.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rmcp::model::CallToolRequestParams;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::ServiceExt;
use serde_json::Value;

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn start(docs: &std::path::Path, index: &std::path::Path, port: u16, key: &str) -> Server {
    let child = Command::new(env!("CARGO_BIN_EXE_docintel"))
        .arg(docs)
        .args(["--index-dir"])
        .arg(index)
        .args([
            "--transport",
            "http",
            "--listen",
            &format!("127.0.0.1:{port}"),
        ])
        .env("DOCINTEL_API_KEY", key)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "server did not start");
        std::thread::sleep(Duration::from_millis(100));
    }
    Server(child)
}

#[tokio::test(flavor = "multi_thread")]
async fn http_search_with_api_key() {
    let tmp = tempfile::tempdir().unwrap();
    let docs = tmp.path().join("docs");
    std::fs::create_dir(&docs).unwrap();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    for name in ["law.txt", "notes.md"] {
        std::fs::copy(fixtures.join(name), docs.join(name)).unwrap();
    }
    let port = free_port();
    let _server = start(&docs, &tmp.path().join("index"), port, "s3cret");
    let url = format!("http://127.0.0.1:{port}/mcp");

    // Without the key the request is rejected.
    let unauth = ().serve(StreamableHttpClientTransport::from_uri(url.clone())).await;
    assert!(unauth.is_err(), "connecting without API key must fail");

    let transport = StreamableHttpClientTransport::from_config(
        StreamableHttpClientTransportConfig::with_uri(url).auth_header("s3cret"),
    );
    let client = ().serve(transport).await.expect("connect with key");

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let r = client
            .call_tool(CallToolRequestParams::new("index_status"))
            .await
            .unwrap();
        let s: Value = serde_json::from_str(&r.content[0].as_text().unwrap().text).unwrap();
        if s["running"] == false && s["total"].as_u64() > Some(0) && s["done"] == s["total"] {
            break;
        }
        assert!(Instant::now() < deadline, "indexing did not finish: {s}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let mut p = CallToolRequestParams::new("search");
    p = p.with_arguments(
        serde_json::json!({"queries": ["Schadensersatz", "damages"]})
            .as_object()
            .unwrap()
            .clone(),
    );
    let r = client.call_tool(p).await.unwrap();
    let v: Value = serde_json::from_str(&r.content[0].as_text().unwrap().text).unwrap();
    let hits = v["hits"].as_array().unwrap();
    assert!(!hits.is_empty(), "no hits: {v}");
    assert!(!hits[0]["citation"]["quote"].as_str().unwrap().is_empty());
    client.cancel().await.unwrap();
}
