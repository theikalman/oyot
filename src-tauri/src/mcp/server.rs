//! The MCP server one client talks to.

use super::prompts;
use super::resources;
use super::tools::{self, Context};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, GetPromptRequestParams, GetPromptResponse,
    Implementation, ListPromptsResult, ListResourceTemplatesResult, ListResourcesResult,
    ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use std::sync::Arc;

/// What a client is told about using Oyot, once, when it connects. It is
/// built then because it carries the date, and it is worded to be true at
/// every access level, since it is sent whatever the setting is.
fn instructions() -> String {
    let now = chrono::Local::now();
    format!(
        "Oyot is the user's note-taking app. Notes and journals live on their \
devices and sync between them. This session began on {day} ({weekday}), \
UTC{offset}: take that as today, as of then. Search before listing. A note's \
id is what other tools take. Journals are one per day, titled YYYY-MM-DD, \
with ids like {id}: read_note takes that id, and get_journal takes the date. \
To read several notes at once use read_notes, and for a range of days \
get_journals. For a long note, get_outline first, then read_note with \
heading. list_todos with to gives the open or done tasks up to a day. With \
write access, use replace_in_note to change a passage, and edit_note only to \
rewrite a note whole: it needs the revision read_note gave. Use toggle_todo \
to tick a task (todos are numbered by their ordinal within their note), and \
append_to_note (under_heading for a section) or append_to_journal to add. Tags are written #name, and links to notes are oyot://note/<id>. Notes \
can't be deleted through these tools: tell the user which to delete. If no \
tools are listed, the user has not turned on access for AI assistants in \
Oyot's settings.",
        day = now.format("%Y-%m-%d"),
        weekday = now.format("%A"),
        offset = now.format("%:z"),
        id = now.format("%-d %b %Y"),
    )
}

pub struct OyotServer {
    ctx: Arc<Context>,
}

impl OyotServer {
    pub fn new(ctx: Arc<Context>) -> Self {
        Self { ctx }
    }
}

impl ServerHandler for OyotServer {
    fn get_info(&self) -> ServerConfig {
        let mut implementation = Implementation::new("oyot", env!("CARGO_PKG_VERSION"));
        implementation.title = Some("Oyot".into());
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_prompts()
            .build();
        ServerConfig::new(capabilities)
            .with_server_info(implementation)
            .with_instructions(instructions())
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        Ok(ListPromptsResult {
            prompts: prompts::list(self.ctx.access.get()),
            ..Default::default()
        })
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResponse, ErrorData> {
        prompts::get(self.ctx.access.get(), request, prompts::today()).map(Into::into)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult {
            tools: tools::list(self.ctx.access.get()),
            ..Default::default()
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        Ok(tools::call(self.ctx.clone(), &request.name, arguments)
            .await
            .into())
    }

    async fn list_resources(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        resources::list(&self.ctx, request.and_then(|r| r.cursor)).await
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(resources::templates(&self.ctx))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        Ok(resources::read(&self.ctx, &request.uri).await?.into())
    }
}
