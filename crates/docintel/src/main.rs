//! docintel: local document indexer served to AIs over MCP.

use std::path::PathBuf;

use anyhow::{bail, Context};
use clap::{Parser, ValueEnum};
use docintel_engine::Engine;
use docintel_server::DocIntelServer;
use rmcp::ServiceExt;
use tracing_subscriber::EnvFilter;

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
    if let Transport::Http = cli.transport {
        bail!("http transport is not yet supported; use --transport stdio");
    }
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
