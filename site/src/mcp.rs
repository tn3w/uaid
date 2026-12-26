// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use crate::{api::describe, catalog::TAGS, uaid::robots_txt};
use rmcp::{
    ServerHandler,
    handler::server::wrapper::Parameters,
    model::{
        CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig,
    },
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService,
        session::never::NeverSessionManager,
    },
};
use serde::Deserialize;

const INSTRUCTIONS: &str = "Identifies browsers, operating systems, devices and crawlers \
    from user agents, offline. Anyone can send any user agent: pass the IP address of the \
    request too and read `verified` before trusting that a crawler is genuine.";

#[derive(Clone)]
pub struct Tools;

#[derive(Deserialize, JsonSchema)]
struct Visitor {
    #[schemars(description = "Value of the User-Agent header")]
    user_agent: String,
    #[schemars(description = "IPv4 or IPv6 address the request came from")]
    ip: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Blocked {
    #[schemars(description = "Categories to block: search-engine, ai-crawler, \
        ai-fetcher, seo, monitoring, http-library, scanner, feed-reader, \
        social-preview, advertising, academic, archiver, browser-automation")]
    categories: Vec<String>,
    #[schemars(description = "Disallowed path, / if missing")]
    path: Option<String>,
}

pub fn service() -> StreamableHttpService<Tools, NeverSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .disable_allowed_hosts();
    StreamableHttpService::new(
        || Ok(Tools),
        NeverSessionManager::default().into(),
        config,
    )
}

#[tool_router]
impl Tools {
    #[tool(
        description = "Identify the browser, operating system, device or crawler behind \
            a user agent. With an IP address also whether it belongs to that crawler",
        annotations(
            title = "Analyze a user agent",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn analyze_user_agent(
        &self,
        Parameters(visitor): Parameters<Visitor>,
    ) -> CallToolResult {
        let ip = visitor.ip.unwrap_or_default();
        CallToolResult::structured(describe(&visitor.user_agent, ip.trim()).into())
    }

    #[tool(
        description = "Write robots.txt rules that block whole categories of crawlers",
        annotations(
            title = "Generate robots.txt",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    fn generate_robots_txt(
        &self,
        Parameters(blocked): Parameters<Blocked>,
    ) -> CallToolResult {
        let categories: Vec<&str> =
            blocked.categories.iter().map(String::as_str).collect();
        let is_known = |category: &&str| TAGS.iter().any(|tag| tag.id == *category);
        if let Some(unknown) = categories.iter().find(|category| !is_known(category)) {
            return failure(format!("unknown category {unknown}"));
        }
        match robots_txt(&categories, blocked.path.as_deref().unwrap_or("/")) {
            Ok(rules) => CallToolResult::success(vec![ContentBlock::text(rules)]),
            Err(reason) => failure(reason),
        }
    }
}

#[tool_handler]
impl ServerHandler for Tools {
    fn get_info(&self) -> ServerConfig {
        let tools = ServerCapabilities::builder().enable_tools().build();
        ServerConfig::new(tools)
            .with_server_info(Implementation::new("ua.tn3w.dev", "1.1.0"))
            .with_instructions(INSTRUCTIONS)
    }
}

fn failure(reason: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(reason)])
}
