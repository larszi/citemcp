//! docintel-server: MCP tools over the docintel engine (rmcp).
//!
//! Store/index calls are blocking; they are fast local SQLite/Tantivy reads and
//! are called directly from the async tool fns for now.

use std::sync::Arc;

use docintel_engine::Engine;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::{tool_handler, ServerHandler};

pub mod dto;
#[cfg(test)]
mod test_pdf;
mod tools;

pub const INSTRUCTIONS: &str = "docintel searches a local document collection. \
Use `search` with several phrasings (synonyms, abbreviations, translations). \
Every result carries a citation (file, page, character offsets, boxes). \
Quote only text from `citation.quote` or from `get_text`, and always cite file and page.";

#[derive(Clone)]
pub struct DocIntelServer {
    engine: Arc<Engine>,
    tool_router: ToolRouter<Self>,
}

impl DocIntelServer {
    pub fn new(engine: Arc<Engine>) -> Self {
        Self {
            engine,
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for DocIntelServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("docintel", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}
