//! Streamable HTTP transport (MCP endpoint at `/mcp`).

use std::sync::Arc;

use anyhow::Context;
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use docintel_engine::Engine;
use docintel_server::DocIntelServer;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};

pub async fn serve(
    engine: Arc<Engine>,
    listen: &str,
    api_key: Option<String>,
    extra_hosts: Vec<String>,
) -> anyhow::Result<()> {
    let mut config = StreamableHttpServerConfig::default();
    config.allowed_hosts.extend(extra_hosts);
    let mcp = StreamableHttpService::new(
        move || Ok(DocIntelServer::new(engine.clone())),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    let app = Router::new()
        .nest_service("/mcp", mcp)
        .layer(middleware::from_fn_with_state(
            api_key.map(Arc::<str>::from),
            auth,
        ))
        .route("/health", get(|| async { "ok" }));

    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .with_context(|| format!("cannot listen on {listen}"))?;
    tracing::info!("MCP over HTTP at http://{}/mcp", listener.local_addr()?);
    // Open SSE streams would block a graceful drain, so stop on the first
    // SIGINT/SIGTERM; unfinished documents are re-indexed on next start.
    tokio::select! {
        r = axum::serve(listener, app) => r.context("http server"),
        _ = shutdown_signal() => {
            tracing::info!("shutting down");
            Ok(())
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

async fn auth(State(key): State<Option<Arc<str>>>, req: Request, next: Next) -> Response {
    if let Some(key) = key {
        let ok = req
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|v| v == &*key);
        if !ok {
            return (StatusCode::UNAUTHORIZED, "missing or invalid API key").into_response();
        }
    }
    next.run(req).await
}
