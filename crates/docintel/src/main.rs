//! docintel: local document indexer served to AIs over MCP.

use std::path::PathBuf;

use anyhow::{bail, Context};
use clap::{Parser, ValueEnum};
use docintel_engine::Engine;
use docintel_server::DocIntelServer;
use rmcp::ServiceExt;
use tracing_subscriber::EnvFilter;

mod http;

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Transport {
    Stdio,
    Http,
}

/// Index a document folder and serve it to AI clients via MCP.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Cli {
    /// Folder containing the documents to index.
    path: PathBuf,
    /// Where to store the index (default: <PATH>/.docintel).
    #[arg(long, env = "DOCINTEL_INDEX_DIR")]
    index_dir: Option<PathBuf>,
    /// Number of indexing worker threads (default: number of CPUs).
    #[arg(long, env = "DOCINTEL_WORKERS")]
    workers: Option<usize>,
    /// MCP transport.
    #[arg(long, env = "DOCINTEL_TRANSPORT", value_enum, default_value = "stdio")]
    transport: Transport,
    /// Address for the HTTP transport.
    #[arg(long, env = "DOCINTEL_LISTEN", default_value = "127.0.0.1:8080")]
    listen: String,
    /// Optional API key; when set, HTTP requests need `Authorization: Bearer <key>`.
    #[arg(long, env = "DOCINTEL_API_KEY", hide_env_values = true)]
    api_key: Option<String>,
    /// Extra allowed `Host` names for HTTP (comma-separated), besides localhost.
    #[arg(long, env = "DOCINTEL_ALLOWED_HOSTS", value_delimiter = ',')]
    allowed_hosts: Vec<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // stdout is the MCP channel: logs go to stderr only.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    if !cli.path.is_dir() {
        bail!("{} is not a directory", cli.path.display());
    }
    let index_dir = match cli.index_dir {
        Some(d) => d,
        None => {
            let d = cli.path.join(".docintel");
            std::fs::create_dir_all(&d).with_context(|| {
                format!(
                    "cannot create index directory {}; pass --index-dir DIR (or set DOCINTEL_INDEX_DIR) to choose a writable location",
                    d.display()
                )
            })?;
            d
        }
    };
    let workers = cli
        .workers
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));

    let engine = Engine::open(&cli.path, &index_dir)?;
    tracing::info!(root = %cli.path.display(), index = %index_dir.display(), workers, "starting docintel");

    let scan = engine.clone();
    tokio::task::spawn_blocking(move || {
        if let Err(e) = scan.run_full_scan(workers) {
            tracing::error!("full scan failed: {e:#}");
        }
    });

    if let Transport::Http = cli.transport {
        let result = http::serve(engine.clone(), &cli.listen, cli.api_key, cli.allowed_hosts).await;
        engine.cancel();
        result?;
        std::process::exit(0);
    }

    let service = DocIntelServer::new(engine.clone())
        .serve(rmcp::transport::stdio())
        .await
        .context("starting MCP server")?;
    let result = service.waiting().await.context("MCP server");
    // Client gone: stop scheduling new documents and exit without waiting
    // for the background scan (unfinished docs are re-indexed next start).
    engine.cancel();
    result?;
    std::process::exit(0);
}
