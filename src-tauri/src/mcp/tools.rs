//! The tools an MCP client can call, and what each one reads (ADR 0037,
//! decision 5).
//!
//! The tools defined here are answered from the tables the index keeps, so
//! none of them waits on the page; the ones that read a note or an image are
//! in `notes`. Each returns its answer twice: as text, which is what an
//! assistant reads, and as `structuredContent`, for a client that wants the
//! fields.

use super::access::{Access, Current};
use super::notes;
use super::page::Page;
use super::schemas;
use super::writes;
use crate::commands::documents::{
    query_all_documents, query_all_tags, query_all_todos, query_backlinks,
    query_documents_with_tag, run_agent_search, DocumentSummary, Matched,
};
use parking_lot::Mutex;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

pub struct Context {
    pub db: Arc<Mutex<Connection>>,
    pub access: Arc<Current>,
    /// Where attachments are stored, which their rows name paths under.
    pub data_dir: PathBuf,
    pub page: Arc<dyn Page>,
    /// Ask connected devices for an image this one does not hold yet.
    pub fetch_attachment: Arc<dyn Fn(&str) + Send + Sync>,
}

impl Context {
    /// Run `f` on the database, off the async runtime's threads.
    pub async fn sql<T, F>(self: &Arc<Self>, f: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> Result<T, String> + Send + 'static,
    {
        let ctx = self.clone();
        tauri::async_runtime::spawn_blocking(move || f(&ctx.db.lock()))
            .await
            .map_err(|e| format!("Oyot could not answer: {e}"))?
    }
}

const SEARCH_DEFAULT: u64 = 10;
const SEARCH_MAX: u64 = 50;
const LIST_DEFAULT: u64 = 50;
const LIST_MAX: u64 = 200;
const TODOS_DEFAULT: u64 = 100;
const TODOS_MAX: u64 = 500;

/// The tools `access` allows, in the order a client shows them.
pub fn list(access: Access) -> Vec<Tool> {
    let tools = match access {
        Access::Off => Vec::new(),
        Access::ReadOnly => read_tools(),
        Access::ReadWrite => {
            let mut tools = read_tools();
            tools.extend(writes::tools());
            tools
        }
    };
    tools.into_iter().map(described).collect()
}

/// `tool` with the title and the answer's schema `schemas` has for it.
fn described(mut tool: Tool) -> Tool {
    tool.title = schemas::title(&tool.name).map(str::to_string);
    tool.output_schema = match schemas::output(&tool.name) {
        Some(Value::Object(schema)) => Some(Arc::new(schema)),
        _ => None,
    };
    tool
}

fn read_tools() -> Vec<Tool> {
    let mut tools = index_tools();
    // Reading a note goes after finding one, and images last.
    let mut page = notes::tools();
    let read_attachment = page.pop();
    tools.splice(2..2, page);
    tools.extend(read_attachment);
    tools
}

fn index_tools() -> Vec<Tool> {
    let kind = json!({
        "type": "string",
        "enum": ["note", "journal"],
        "description": "Only notes, or only journals. Both when left out."
    });
    vec![
        tool(
            "search_notes",
            "Search the user's notes and journals by words in their titles and text, best match first. If no note has every word, finds notes with some of them. Put a phrase in double quotes.",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Words to find." },
                    "type": kind,
                    "tag": { "type": "string", "description": "Only notes carrying this tag, with or without its #." },
                    "updated_after": { "type": "string", "description": "Only notes changed on or after this day (YYYY-MM-DD, your local day) or RFC 3339 time." },
                    "updated_before": { "type": "string", "description": "Only notes changed on or before this day (YYYY-MM-DD, your local day) or RFC 3339 time." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": SEARCH_MAX, "default": SEARCH_DEFAULT }
                },
                "required": ["query"]
            }),
        ),
        tool(
            "list_notes",
            "List notes and journals, most recently changed first.",
            json!({
                "type": "object",
                "properties": {
                    "type": kind,
                    "pinned": { "type": "boolean", "description": "Only pinned notes, or only unpinned ones." },
                    "sort": { "type": "string", "enum": ["updated", "created"], "default": "updated", "description": "Order by last change (the default) or by creation, newest first." },
                    "updated_after": { "type": "string", "description": "Only notes changed on or after this day (YYYY-MM-DD, your local day) or RFC 3339 time." },
                    "updated_before": { "type": "string", "description": "Only notes changed on or before this day (YYYY-MM-DD, your local day) or RFC 3339 time." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": LIST_MAX, "default": LIST_DEFAULT },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 }
                }
            }),
        ),
        tool(
            "list_todos",
            "List the tasks in the user's notes and journals, grouped by note. Each has the note's id and the task's ordinal within it.",
            json!({
                "type": "object",
                "properties": {
                    "checked": { "type": "boolean", "description": "Only done tasks, or only open ones." },
                    "note_id": { "type": "string", "description": "Only the tasks in this note." },
                    "type": kind,
                    "from": { "type": "string", "description": "Only tasks in journals from this day on (YYYY-MM-DD, inclusive). Tasks in notes are left out, since a note has no day." },
                    "to": { "type": "string", "description": "Only tasks in journals up to this day (YYYY-MM-DD, inclusive). Tasks in notes are left out, since a note has no day." },
                    "tag": { "type": "string", "description": "Only tasks tagged with it: in their own text, or in a note (not a journal) that carries it." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": TODOS_MAX, "default": TODOS_DEFAULT },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 }
                }
            }),
        ),
        tool(
            "list_tags",
            "List every tag in use, with how many notes carry it, most used first.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "notes_with_tag",
            "List the notes and journals carrying a tag.",
            json!({
                "type": "object",
                "properties": {
                    "tag": { "type": "string", "description": "The tag, with or without its #." }
                },
                "required": ["tag"]
            }),
        ),
        tool(
            "get_backlinks",
            "List the notes and journals that link to a note.",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The note's id." }
                },
                "required": ["id"]
            }),
        ),
    ]
}

pub(super) fn tool(name: &'static str, description: &'static str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else {
        unreachable!("every schema here is an object")
    };
    Tool::new(name, description, schema)
        .annotate(ToolAnnotations::new().read_only(true).open_world(false))
}

/// Call `name` with `args`. Every failure is a tool error, which the client
/// shows the assistant, rather than a protocol error, which it does not.
pub async fn call(ctx: Arc<Context>, name: &str, args: JsonObject) -> CallToolResult {
    let access = ctx.access.get();
    if access == Access::Off {
        return failed("Access for AI assistants is off in Oyot's settings.");
    }
    if !list(access).iter().any(|tool| tool.name == name) {
        return failed(&format!("There is no tool called {name:?}."));
    }

    let args = Args(args);
    let answer = if notes::handles(name) {
        notes::answer(&ctx, name, &args).await
    } else if writes::handles(name) {
        writes::answer(&ctx, name, &args).await
    } else {
        let name = name.to_string();
        ctx.sql(move |db| answer(db, &name, &args)).await
    };
    match answer {
        Ok(Answer { text, data, images }) => {
            let mut content = vec![ContentBlock::text(text)];
            for image in images {
                content.push(ContentBlock::text(image.label));
                content.push(ContentBlock::image(image.base64, image.mime));
            }
            let mut result = CallToolResult::success(content);
            result.structured_content = Some(data);
            result
        }
        Err(message) => failed(&message),
    }
}

fn failed(message: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.to_string())])
}

/// A tool's answer: what the assistant reads, the same as fields, and any
/// images, each after a line saying which it is.
pub(super) struct Answer {
    pub text: String,
    pub data: Value,
    pub images: Vec<ImageBlock>,
}

impl Answer {
    pub fn new(text: String, data: Value) -> Self {
        Self {
            text,
            data,
            images: Vec::new(),
        }
    }
}

pub(super) struct ImageBlock {
    pub label: String,
    pub mime: String,
    pub base64: String,
}

fn answer(db: &Connection, name: &str, args: &Args) -> Result<Answer, String> {
    match name {
        "search_notes" => search_notes(db, args),
        "list_notes" => list_notes(db, args),
        "list_todos" => list_todos(db, args),
        "list_tags" => list_tags(db),
        "notes_with_tag" => notes_with_tag(db, args),
        "get_backlinks" => get_backlinks(db, args),
        _ => Err(format!("There is no tool called {name:?}.")),
    }
}

fn search_notes(db: &Connection, args: &Args) -> Result<Answer, String> {
    let query = args.required_str("query")?;
    let kind = args.kind()?;
    let tag = match args.optional_str("tag")? {
        Some(raw) => match normalize_tag(raw) {
            tag if tag.is_empty() => return Err("A tag needs a name.".to_string()),
            tag => Some(tag),
        },
        None => None,
    };
    let after = args.day("updated_after", false)?;
    let before = args.day("updated_before", true)?;
    if let (Some(a), Some(b)) = (after, before) {
        if a > b {
            return Err(format!(
                "updated_after ({}) is after updated_before ({}). Give the earlier day as updated_after.",
                day(a),
                day(b)
            ));
        }
    }
    let limit = args.count("limit", SEARCH_DEFAULT, 1, SEARCH_MAX)?;
    let (hits, matched) = run_agent_search(
        db,
        query,
        kind,
        tag.as_deref(),
        (after, before),
        limit as usize,
    )?;
    let matched_name = match matched {
        Matched::All => "all",
        Matched::Any => "any",
    };
    if hits.is_empty() {
        return Ok(Answer {
            images: Vec::new(),
            text: format!("Nothing matches {query:?}."),
            data: json!({ "results": [], "matched": matched_name }),
        });
    }
    let mut text = String::new();
    if matched == Matched::Any {
        text.push_str("No note has all of these words. These have some of them.\n");
    }
    let mut results = Vec::new();
    for hit in hits {
        let snippet = unmark(&hit.snippet);
        text.push_str(&format!(
            "- {} ({}, id {}, updated {})\n",
            hit.title,
            hit.doc_type,
            hit.id,
            day(hit.updated_at)
        ));
        if let Some(subject) = &hit.in_email {
            let subject = if subject.is_empty() {
                "(no subject)"
            } else {
                subject
            };
            text.push_str(&format!("  in an attached email, {subject:?}\n"));
        }
        if !snippet.is_empty() {
            text.push_str(&format!("  {snippet}\n"));
        }
        let mut result = json!({
            "id": hit.id,
            "title": hit.title,
            "type": hit.doc_type,
            "updated_at": iso(hit.updated_at),
            "snippet": snippet,
        });
        if let Some(subject) = &hit.in_email {
            result["in_email"] = json!(subject);
        }
        results.push(result);
    }
    Ok(Answer {
        images: Vec::new(),
        text,
        data: json!({ "results": results, "matched": matched_name }),
    })
}

fn list_notes(db: &Connection, args: &Args) -> Result<Answer, String> {
    let kind = args.kind()?;
    let pinned = args.optional_bool("pinned")?;
    let by_creation = match args.optional_str("sort")? {
        None | Some("updated") => false,
        Some("created") => true,
        Some(_) => return Err("sort must be \"updated\" or \"created\".".to_string()),
    };
    let after = args.day("updated_after", false)?;
    let before = args.day("updated_before", true)?;
    if let (Some(a), Some(b)) = (after, before) {
        if a > b {
            return Err(format!(
                "updated_after ({}) is after updated_before ({}). Give the earlier day as updated_after.",
                args.optional_str("updated_after")?.unwrap_or_default(),
                args.optional_str("updated_before")?.unwrap_or_default()
            ));
        }
    }
    let limit = args.count("limit", LIST_DEFAULT, 1, LIST_MAX)? as usize;
    let offset = args.count("offset", 0, 0, u64::MAX)? as usize;

    let mut matching: Vec<DocumentSummary> = query_all_documents(db)?
        .documents
        .into_iter()
        .filter(|d| kind.is_none_or(|k| d.doc_type == k))
        .filter(|d| pinned.is_none_or(|p| d.pinned == p))
        .filter(|d| after.is_none_or(|t| d.updated_at >= t))
        .filter(|d| before.is_none_or(|t| d.updated_at <= t))
        .collect();
    // The shared query is newest created first. A stable sort keeps that
    // order between notes changed at the same moment.
    if !by_creation {
        matching.sort_by_key(|d| std::cmp::Reverse(d.updated_at));
    }
    let total = matching.len();
    let page: Vec<&DocumentSummary> = matching.iter().skip(offset).take(limit).collect();
    let next = (offset + page.len() < total).then_some(offset + page.len());

    let mut text = if page.is_empty() {
        "No notes.\n".to_string()
    } else {
        page.iter().map(|d| summary_line(d)).collect::<String>()
    };
    if let Some(next) = next {
        text.push_str(&format!(
            "\n{} of {total} shown. Pass offset {next} for more.\n",
            page.len()
        ));
    }
    Ok(Answer {
        images: Vec::new(),
        text,
        data: json!({
            "notes": page.iter().map(|d| summary_json(d)).collect::<Vec<_>>(),
            "total": total,
            "next_offset": next,
        }),
    })
}

fn list_todos(db: &Connection, args: &Args) -> Result<Answer, String> {
    let checked = args.optional_bool("checked")?;
    let note_id = args.optional_str("note_id")?;
    let kind = args.kind()?;
    // Journals are titled by their day, so a bound is compared as one.
    let from = args.day("from", false)?.map(day);
    let to = args.day("to", true)?.map(day);
    if let (Some(f), Some(t)) = (&from, &to) {
        if f > t {
            return Err(format!(
                "from ({}) is after to ({}). Give the earlier day as from.",
                args.optional_str("from")?.unwrap_or_default(),
                args.optional_str("to")?.unwrap_or_default()
            ));
        }
    }
    let tag = match args.optional_str("tag")? {
        None => None,
        Some(raw) => match normalize_tag(raw) {
            tag if tag.is_empty() => return Err("A tag needs a name.".to_string()),
            tag => Some(tag),
        },
    };
    let limit = args.count("limit", TODOS_DEFAULT, 1, TODOS_MAX)? as usize;
    let offset = args.count("offset", 0, 0, u64::MAX)? as usize;

    let mut tagged: HashSet<String> = HashSet::new();
    if let Some(tag) = &tag {
        let mut stmt = db
            .prepare("SELECT document_id FROM document_tags WHERE name = ?1")
            .map_err(|e| e.to_string())?;
        let ids = stmt
            .query_map(params![tag], |row| row.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        for id in ids {
            tagged.insert(id.map_err(|e| e.to_string())?);
        }
    }

    let matching: Vec<_> = query_all_todos(db)?
        .into_iter()
        .filter(|t| checked.is_none_or(|c| t.checked == c))
        .filter(|t| note_id.is_none_or(|id| t.document_id == id))
        .filter(|t| kind.is_none_or(|k| t.doc_type == k))
        .filter(|t| {
            // A note has no day, so a day range leaves notes out.
            if from.is_none() && to.is_none() {
                return true;
            }
            t.doc_type == "journal"
                && from.as_ref().is_none_or(|f| t.document_title >= *f)
                && to.as_ref().is_none_or(|e| t.document_title <= *e)
        })
        .filter(|t| {
            let Some(tag) = &tag else { return true };
            // A journal is about many things, so its tags say nothing of
            // one task. A note's tags do.
            (t.doc_type == "note" && tagged.contains(&t.document_id)) || text_has_tag(&t.text, tag)
        })
        .collect();
    let total = matching.len();
    let page: Vec<_> = matching.iter().skip(offset).take(limit).collect();
    let next = (offset + page.len() < total).then_some(offset + page.len());

    let mut text = String::new();
    let mut last_note: Option<&str> = None;
    for todo in &page {
        if last_note != Some(todo.document_id.as_str()) {
            if last_note.is_some() {
                text.push('\n');
            }
            text.push_str(&format!(
                "## {} (id {})\n",
                todo.document_title, todo.document_id
            ));
            last_note = Some(&todo.document_id);
        }
        let indent = "  ".repeat(todo.depth.max(0) as usize);
        let mark = if todo.checked { "x" } else { " " };
        text.push_str(&format!(
            "{indent}- [{mark}] {} (ordinal {})\n",
            todo.text, todo.ordinal
        ));
    }
    if text.is_empty() {
        text = "No tasks.\n".to_string();
    }
    if let Some(next) = next {
        text.push_str(&format!(
            "\n{} of {total} shown. Pass offset {next} for more.\n",
            page.len()
        ));
    }
    let todos: Vec<Value> = page
        .iter()
        .map(|t| {
            json!({
                "note_id": t.document_id,
                "note_title": t.document_title,
                "note_type": t.doc_type,
                "ordinal": t.ordinal,
                "text": t.text,
                "checked": t.checked,
                "depth": t.depth,
            })
        })
        .collect();
    Ok(Answer {
        images: Vec::new(),
        text,
        data: json!({ "todos": todos, "total": total, "next_offset": next }),
    })
}

fn list_tags(db: &Connection) -> Result<Answer, String> {
    let tags = query_all_tags(db)?;
    let text = if tags.is_empty() {
        "No tags.\n".to_string()
    } else {
        tags.iter()
            .map(|t| {
                format!(
                    "- #{} ({} {})\n",
                    t.name,
                    t.document_count,
                    plural(t.document_count, "note")
                )
            })
            .collect()
    };
    Ok(Answer {
        images: Vec::new(),
        text,
        data: json!({
            "tags": tags.iter().map(|t| json!({ "name": t.name, "notes": t.document_count })).collect::<Vec<_>>()
        }),
    })
}

fn notes_with_tag(db: &Connection, args: &Args) -> Result<Answer, String> {
    let tag = normalize_tag(args.required_str("tag")?);
    if tag.is_empty() {
        return Err("A tag needs a name.".to_string());
    }
    let notes = query_documents_with_tag(db, &tag)?;
    Ok(summaries(notes, &format!("No note carries #{tag}.")))
}

fn get_backlinks(db: &Connection, args: &Args) -> Result<Answer, String> {
    let id = args.required_str("id")?;
    let title: Option<String> = db
        .query_row(
            "SELECT title FROM documents WHERE id = ?1 AND is_deleted = 0",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(title) = title else {
        return Err(format!("There is no note with id {id:?}."));
    };
    let notes = query_backlinks(db, id)?;
    Ok(summaries(notes, &format!("Nothing links to {title}.")))
}

fn summaries(notes: Vec<DocumentSummary>, none: &str) -> Answer {
    let text = if notes.is_empty() {
        format!("{none}\n")
    } else {
        notes.iter().map(summary_line).collect()
    };
    Answer {
        images: Vec::new(),
        text,
        data: json!({ "notes": notes.iter().map(summary_json).collect::<Vec<_>>() }),
    }
}

fn summary_line(d: &DocumentSummary) -> String {
    let mut line = format!(
        "- {} ({}, id {}, updated {}",
        d.title,
        d.doc_type,
        d.id,
        day(d.updated_at)
    );
    if d.pinned {
        line.push_str(", pinned");
    }
    if d.todo_count > 0 {
        line.push_str(&format!(
            ", {} of {} tasks done",
            d.completed_todo_count, d.todo_count
        ));
    }
    line.push_str(")\n");
    line
}

fn summary_json(d: &DocumentSummary) -> Value {
    json!({
        "id": d.id,
        "title": d.title,
        "type": d.doc_type,
        "created_at": iso(d.created_at),
        "updated_at": iso(d.updated_at),
        "pinned": d.pinned,
        "todos": d.todo_count,
        "todos_done": d.completed_todo_count,
    })
}

/// The search snippet's match markers, ASCII STX and ETX, as Markdown bold.
fn unmark(snippet: &str) -> String {
    snippet.replace(['\u{2}', '\u{3}'], "**")
}

/// As `normalizeTagName` in src/lib/tiptap/tags.ts: what the index stores.
fn normalize_tag(raw: &str) -> String {
    let trimmed = raw.trim_start_matches(|c: char| c == '#' || c.is_whitespace());
    let collapsed = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .to_lowercase()
        .chars()
        .take(50)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Whether a task's text carries `#tag`, where `tag` is as the index stores
/// it. A name can hold spaces, so it ends where a name character does not
/// follow.
fn text_has_tag(text: &str, tag: &str) -> bool {
    let text = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let needle = format!("#{tag}");
    text.match_indices(&needle).any(|(at, found)| {
        text[at + found.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '-'))
    })
}

/// A day (`YYYY-MM-DD`, the user's local day) or an RFC 3339 time, as
/// milliseconds. A day is both bounds of itself: its first moment, or with
/// `end_of_day` its last, so a range of days includes both ends.
pub(super) fn day_bound(raw: &str, end_of_day: bool) -> Result<i64, String> {
    use chrono::{Duration, Local, NaiveDate, TimeZone};
    let raw = raw.trim();
    if let Ok(time) = chrono::DateTime::parse_from_rfc3339(raw) {
        return Ok(time.timestamp_millis());
    }
    let bad = || {
        format!(
            "\"{raw}\" is not a day. Use YYYY-MM-DD, such as 2026-12-16, or an RFC 3339 time, such as 2026-12-16T09:00:00+07:00."
        )
    };
    let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| bad())?;
    // Midnight may not exist where the clocks skip it, so take the first
    // moment of the day that does.
    let start_of = |date: NaiveDate| {
        let midnight = date.and_hms_opt(0, 0, 0)?;
        (0..=3)
            .find_map(|hours| {
                Local
                    .from_local_datetime(&(midnight + Duration::hours(hours)))
                    .earliest()
            })
            .map(|t| t.timestamp_millis())
    };
    let ms = if end_of_day {
        date.succ_opt().and_then(start_of).map(|next| next - 1)
    } else {
        start_of(date)
    };
    ms.ok_or_else(bad)
}

pub(super) fn day(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%Y-%m-%d")
                .to_string()
        })
        .unwrap_or_default()
}

pub(super) fn iso(ms: i64) -> Option<String> {
    chrono::DateTime::from_timestamp_millis(ms).map(|t| t.to_rfc3339())
}

fn plural(n: i64, word: &str) -> String {
    if n == 1 {
        word.to_string()
    } else {
        format!("{word}s")
    }
}

/// A call's arguments, read with the errors an assistant can act on.
pub(super) struct Args(pub JsonObject);

impl Args {
    pub(super) fn required_str(&self, key: &str) -> Result<&str, String> {
        self.optional_str(key)?
            .ok_or_else(|| format!("{key} is required."))
    }

    pub(super) fn optional_str(&self, key: &str) -> Result<Option<&str>, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(_) => Err(format!("{key} must be a string.")),
        }
    }

    pub(super) fn required_bool(&self, key: &str) -> Result<bool, String> {
        self.optional_bool(key)?
            .ok_or_else(|| format!("{key} is required."))
    }

    pub(super) fn optional_bool(&self, key: &str) -> Result<Option<bool>, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(format!("{key} must be true or false.")),
        }
    }

    pub(super) fn count(&self, key: &str, default: u64, min: u64, max: u64) -> Result<u64, String> {
        match self.0.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v
                .as_u64()
                .filter(|n| (min..=max).contains(n))
                .ok_or_else(|| format!("{key} must be a whole number from {min} to {max}.")),
        }
    }

    /// A day or time argument, as `day_bound` reads it.
    pub(super) fn day(&self, key: &str, end_of_day: bool) -> Result<Option<i64>, String> {
        self.optional_str(key)?
            .map(|raw| day_bound(raw, end_of_day).map_err(|e| format!("{key}: {e}")))
            .transpose()
    }

    fn kind(&self) -> Result<Option<&str>, String> {
        match self.optional_str("type")? {
            None => Ok(None),
            Some(k @ ("note" | "journal")) => Ok(Some(k)),
            Some(_) => Err("type must be \"note\" or \"journal\".".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_matched_as_the_index_spells_it() {
        assert_eq!(normalize_tag("#House  Move "), "house move");
        assert_eq!(normalize_tag("  ##Travel"), "travel");
        assert_eq!(normalize_tag(&"x".repeat(80)).len(), 50);
    }

    #[test]
    fn a_day_is_both_ends_of_the_users_local_day() {
        let start = day_bound("2026-12-16", false).unwrap();
        let end = day_bound("2026-12-16", true).unwrap();
        assert_eq!(day(start), "2026-12-16");
        assert_eq!(day(end), "2026-12-16");
        assert_eq!(day(start - 1), "2026-12-15");
        assert_eq!(day(end + 1), "2026-12-17");
        assert_eq!(
            day_bound("2026-12-16T09:00:00+07:00", true),
            Ok(1_797_386_400_000)
        );
        let error = day_bound("next week", false).unwrap_err();
        assert!(error.contains("YYYY-MM-DD"), "{error}");
        assert!(day_bound("2026-02-30", false).is_err());
    }

    #[test]
    fn a_task_carries_a_tag_only_by_its_whole_name() {
        assert!(text_has_tag("Book the flight #Travel", "travel"));
        assert!(text_has_tag("pack #house  move now", "house move"));
        assert!(text_has_tag("pack #travel, then go", "travel"));
        assert!(!text_has_tag("pack #travelling", "travel"));
        assert!(!text_has_tag("travel", "travel"));
    }

    #[test]
    fn search_marks_become_bold() {
        assert_eq!(unmark("a \u{2}word\u{3} here"), "a **word** here");
    }

    #[test]
    fn off_lists_nothing_and_read_only_lists_only_tools_that_read() {
        assert!(list(Access::Off).is_empty());
        let tools = list(Access::ReadOnly);
        assert_eq!(tools.len(), 12);
        for tool in tools {
            let hint = tool.annotations.as_ref().and_then(|a| a.read_only_hint);
            assert_eq!(hint, Some(true), "{}", tool.name);
        }
    }

    #[test]
    fn arguments_are_checked_with_messages_an_assistant_can_act_on() {
        let args = Args(
            serde_json::from_value(json!({ "limit": 0, "type": "memo", "pinned": "yes" })).unwrap(),
        );
        assert_eq!(
            args.count("limit", 10, 1, 50),
            Err("limit must be a whole number from 1 to 50.".into())
        );
        assert!(args.kind().is_err());
        assert!(args.optional_bool("pinned").is_err());
        assert_eq!(args.required_str("query"), Err("query is required.".into()));
        assert_eq!(args.count("offset", 0, 0, u64::MAX), Ok(0));
    }
}
