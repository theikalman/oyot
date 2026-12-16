//! Notes and journals as MCP resources, which a client lets the user attach
//! to a conversation (the `@` menu in Claude Code, the attachment menu in
//! Claude Desktop).
//!
//! A note's address is `oyot://note/<id>`, the one `read_note`'s links use.
//! Ids are percent-encoded: a journal's id is its day written out, so it holds
//! spaces. A journal can also be named by its day, `oyot://journal/<date>`.
//! Reading goes through `notes::read_note`, so a resource says what the tool
//! says. Access is the tools' setting: off lists nothing and refuses reads.

use super::access::Access;
use super::notes;
use super::tools::{iso, Context};
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use rmcp::model::{
    Annotations, ListResourceTemplatesResult, ListResourcesResult, ReadResourceResult, Resource,
    ResourceContents, ResourceTemplate,
};
use rmcp::ErrorData;
use rusqlite::params;
use std::sync::Arc;

const NOTE: &str = "oyot://note/";
const JOURNAL: &str = "oyot://journal/";
const MIME: &str = "text/markdown";
const PAGE: usize = 100;

/// One page of notes and journals, most recently changed first. `cursor` is
/// what the last page returned, which is how many rows it skipped.
pub async fn list(
    ctx: &Arc<Context>,
    cursor: Option<String>,
) -> Result<ListResourcesResult, ErrorData> {
    if ctx.access.get() == Access::Off {
        return Ok(ListResourcesResult::default());
    }
    let skip = match cursor {
        None => 0,
        Some(c) => c
            .parse::<usize>()
            .map_err(|_| ErrorData::invalid_params(format!("{c:?} is not a cursor."), None))?,
    };
    let mut rows = ctx
        .sql(move |db| {
            let mut stmt = db
                .prepare(
                    "SELECT id, title, updated_at FROM documents WHERE is_deleted = 0
                     ORDER BY updated_at DESC, id LIMIT ?1 OFFSET ?2",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![PAGE as i64 + 1, skip as i64], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            Ok(rows)
        })
        .await
        .map_err(|e| ErrorData::internal_error(e, None))?;

    // One row past the page says there is another.
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let resources = rows
        .into_iter()
        .map(|(id, title, updated_at)| {
            let mut annotations = Annotations::default();
            annotations.last_modified = iso(updated_at);
            Resource::new(address(&id), &title)
                .with_title(title)
                .with_mime_type(MIME)
                .with_annotations(annotations)
        })
        .collect();
    Ok(ListResourcesResult {
        resources,
        next_cursor: more.then(|| (skip + PAGE).to_string()),
        ..Default::default()
    })
}

pub fn templates(ctx: &Context) -> ListResourceTemplatesResult {
    if ctx.access.get() == Access::Off {
        return ListResourceTemplatesResult::default();
    }
    ListResourceTemplatesResult {
        resource_templates: vec![
            ResourceTemplate::new(format!("{NOTE}{{id}}"), "note")
                .with_title("Note")
                .with_description("A note or journal, by its id.")
                .with_mime_type(MIME),
            ResourceTemplate::new(format!("{JOURNAL}{{date}}"), "journal")
                .with_title("Journal")
                .with_description("The journal of a day, as YYYY-MM-DD.")
                .with_mime_type(MIME),
        ],
        ..Default::default()
    }
}

pub async fn read(ctx: &Arc<Context>, uri: &str) -> Result<ReadResourceResult, ErrorData> {
    if ctx.access.get() == Access::Off {
        return Err(ErrorData::invalid_request(
            "Access for AI assistants is off in Oyot's settings.",
            None,
        ));
    }
    let id = if let Some(encoded) = uri.strip_prefix(NOTE) {
        percent_decode_str(encoded)
            .decode_utf8()
            .map_err(|_| unknown(uri, "its id is not valid text"))?
            .into_owned()
    } else if let Some(date) = uri.strip_prefix(JOURNAL) {
        notes::journal_id(date).map_err(|e| unknown(uri, &e))?
    } else {
        return Err(unknown(
            uri,
            "Oyot offers oyot://note/<id> and oyot://journal/<date>",
        ));
    };

    let lookup = id.clone();
    let found = ctx
        .sql(move |db| notes::note_row(db, &lookup))
        .await
        .map_err(|e| ErrorData::internal_error(e, None))?;
    if found.is_none() {
        let what = if uri.starts_with(JOURNAL) {
            "there is no journal for that day"
        } else {
            "there is no note with that id"
        };
        return Err(unknown(uri, what));
    }

    let answer = notes::read_note(ctx, id, false)
        .await
        .map_err(|e| ErrorData::internal_error(e, None))?;
    Ok(ReadResourceResult::new(vec![ResourceContents::text(
        answer.text,
        uri,
    )
    .with_mime_type(MIME)]))
}

fn address(id: &str) -> String {
    format!("{NOTE}{}", utf8_percent_encode(id, NON_ALPHANUMERIC))
}

fn unknown(uri: &str, why: &str) -> ErrorData {
    ErrorData::resource_not_found(format!("Oyot has no resource {uri:?}: {why}."), None)
}
