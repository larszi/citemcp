//! End-to-end: spawn the `docintel` binary and talk MCP over its stdio.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{json, Value};
use tokio::process::Command;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

async fn call(client: &RunningService<RoleClient, ()>, name: &'static str, args: Value) -> Value {
    let mut p = CallToolRequestParams::new(name);
    if let Value::Object(map) = args {
        p = p.with_arguments(map);
    }
    let r: CallToolResult = client.call_tool(p).await.expect("call_tool");
    assert_ne!(r.is_error, Some(true), "{name} returned error: {r:?}");
    let text = &r.content[0].as_text().expect("text content").text;
    serde_json::from_str(text).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn stdio_search_returns_verifiable_citation() {
    let tmp = tempfile::tempdir().unwrap();
    let docs = tmp.path().join("docs");
    std::fs::create_dir(&docs).unwrap();
    for name in ["law.txt", "notes.md"] {
        std::fs::copy(fixtures_dir().join(name), docs.join(name)).unwrap();
    }

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_docintel"));
    cmd.arg(&docs)
        .arg("--index-dir")
        .arg(tmp.path().join("index"));
    let client = ().serve(TokioChildProcess::new(cmd).unwrap()).await.unwrap();

    let tools: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name.to_string())
        .collect();
    for t in [
        "search",
        "get_chunk",
        "get_text",
        "get_page_text",
        "list_documents",
        "index_status",
    ] {
        assert!(
            tools.iter().any(|n| n == t),
            "missing tool {t} in {tools:?}"
        );
    }

    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let st = call(&client, "index_status", json!({})).await;
        if st["running"] == false
            && st["done"].as_u64() == st["total"].as_u64()
            && st["total"].as_u64() > Some(0)
        {
            break;
        }
        assert!(Instant::now() < deadline, "indexing did not finish: {st}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let res = call(
        &client,
        "search",
        json!({"queries": ["Schadensersatz", "damages"]}),
    )
    .await;
    let hits = res["hits"].as_array().unwrap();
    assert!(!hits.is_empty(), "no hits: {res}");
    let docs: std::collections::HashSet<&str> = hits
        .iter()
        .map(|h| h["citation"]["doc_id"].as_str().unwrap())
        .collect();
    assert_eq!(docs.len(), 2, "expected hits from both fixtures: {res}");
    for hit in hits {
        let c = &hit["citation"];
        let quote = c["quote"].as_str().unwrap();
        assert!(!quote.is_empty(), "empty quote: {hit}");
        let page = call(
            &client,
            "get_page_text",
            json!({"doc_id": c["doc_id"], "page": c["page"]}),
        )
        .await;
        let text: Vec<char> = page["text"].as_str().unwrap().chars().collect();
        let (s, e) = (
            c["char_start"].as_u64().unwrap() as usize,
            c["char_end"].as_u64().unwrap() as usize,
        );
        assert!(
            s <= e && e <= text.len(),
            "bad range {s}..{e} for page of {} chars",
            text.len()
        );
        let slice: String = text[s..e].iter().collect();
        assert_eq!(slice, quote);
    }

    client.cancel().await.unwrap();
}
