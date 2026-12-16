//! The tools that read a note, an image or an email, which need the page
//! (ADR 0037, decisions 6 and 10).
//!
//! What can be checked in SQL is checked here first, so the page is only
//! asked about notes that exist and images a live note holds. An image goes
//! straight from Rust when it is already fit to send; the page is asked to
//! redraw one that is too big, or that the header says is turned.

use super::imagesize;
use super::tools::{day, iso, tool, Answer, Args, Context, ImageBlock};
use crate::attachment_types;
use crate::commands::attachments::{has_attachment, read_attachment_bytes};
use crate::commands::documents::format_journal_date;
use crate::commands::email;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use rmcp::model::Tool;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// Kept in step with src/lib/mcp/images.ts, where the reasons are given.
const MAX_EDGE: u32 = 1568;
const RESULT_IMAGE_BUDGET: usize = 700_000;
const MAX_IMAGES_PER_NOTE: usize = 5;
const READABLE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// Past this, a note is cut short with a notice: an assistant's context is
/// not the place for a book.
const MAX_MARKDOWN: usize = 200_000;

/// Below this much of the budget left, no more images are added.
const MIN_IMAGE_BUDGET: usize = 30_000;

const ATTACHMENT_SCHEME: &str = "oyot-attachment://";
const INLINE_SCHEME: &str = "oyot-inline-image://";

/// The most notes `read_notes` takes in one call.
const MAX_READ_NOTES: usize = 10;

const NAMES: [&str; 6] = [
    "read_note",
    "read_notes",
    "get_journal",
    "get_journals",
    "get_outline",
    "read_attachment",
];

pub fn handles(name: &str) -> bool {
    NAMES.contains(&name)
}

/// This module's tools, `read_attachment` last.
pub fn tools() -> Vec<Tool> {
    let include_images = json!({
        "type": "boolean",
        "default": false,
        "description": "Also return the note's images, as many as fit, after its text."
    });
    vec![
        tool(
            "read_note",
            "Read a note or journal as Markdown. Links to other notes are oyot://note/<id>, \
             images are oyot-attachment://<hash> or oyot-inline-image://<n>, tags are #name, \
             and tasks are - [ ] and - [x] items.",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The note's id." },
                    "heading": {
                        "type": "string",
                        "description": "Read only the section under this heading, as get_outline lists it."
                    },
                    "occurrence": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Which one, counted from 1, when several headings have the same words."
                    },
                    "include_images": include_images
                },
                "required": ["id"]
            }),
        ),
        tool(
            "read_notes",
            "Read several notes or journals in one call, each as read_note gives it, without \
             images (use read_note with include_images for those). Ids with no note are listed \
             as missing, and notes that do not fit in the answer's size are listed as left out.",
            json!({
                "type": "object",
                "properties": {
                    "ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "minItems": 1,
                        "maxItems": MAX_READ_NOTES,
                        "description": "The notes' ids, in the order to read them."
                    }
                },
                "required": ["ids"]
            }),
        ),
        tool(
            "get_journal",
            "Read the journal for a day, if there is one. Today's when no day is given.",
            json!({
                "type": "object",
                "properties": {
                    "date": { "type": "string", "description": "The day, as YYYY-MM-DD. Defaults to today." },
                    "include_images": include_images
                }
            }),
        ),
        tool(
            "get_journals",
            "Read the journals from one day to another, oldest first, without images \
             (use get_journal with include_images for those). At most 31 days.",
            json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string", "description": "The first day, as YYYY-MM-DD." },
                    "to": { "type": "string", "description": "The last day, as YYYY-MM-DD. Defaults to today." }
                },
                "required": ["from"]
            }),
        ),
        tool(
            "get_outline",
            "List a note's headings in order, each with its level, how many open tasks and how \
             many bytes of Markdown its section holds, so a long note can be read one section at \
             a time.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string", "description": "The note's id." } },
                "required": ["id"]
            }),
        ),
        tool(
            "read_attachment",
            "Look at one image, or read one email, in a note: an \
             oyot-attachment://<hash> (an email is a link to one, named by its \
             subject), or an oyot-inline-image://<n> with the id of the note it is in.",
            json!({
                "type": "object",
                "properties": {
                    "ref": { "type": "string", "description": "The image's or the email's address, or its hash." },
                    "note_id": { "type": "string", "description": "The note an inline image is in." }
                },
                "required": ["ref"]
            }),
        ),
    ]
}

pub async fn answer(ctx: &Arc<Context>, name: &str, args: &Args) -> Result<Answer, String> {
    match name {
        "read_note" => {
            let id = args.required_str("id")?.to_string();
            let include = args.optional_bool("include_images")?.unwrap_or(false);
            match args.optional_str("heading")? {
                Some(heading) => {
                    let occurrence = occurrence(args)?;
                    read_section(ctx, id, heading.to_string(), occurrence, include).await
                }
                None => read_note(ctx, id, include).await,
            }
        }
        "read_notes" => read_notes(ctx, args).await,
        "get_outline" => get_outline(ctx, args).await,
        "get_journal" => get_journal(ctx, args).await,
        "get_journals" => get_journals(ctx, args).await,
        "read_attachment" => read_attachment(ctx, args).await,
        _ => Err(format!("There is no tool called {name:?}.")),
    }
}

pub(super) struct NoteRow {
    pub kind: String,
    pub title: String,
    created_at: i64,
    updated_at: i64,
}

pub(super) fn note_row(db: &Connection, id: &str) -> Result<Option<NoteRow>, String> {
    db.query_row(
        "SELECT type, title, created_at, updated_at FROM documents WHERE id = ?1 AND is_deleted = 0",
        params![id],
        |row| {
            Ok(NoteRow {
                kind: row.get(0)?,
                title: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())
}

/// What a note is connected to. Only live notes count on the other end.
struct Connections {
    tags: Vec<String>,
    pinned: bool,
    links: Vec<(String, String)>,
    backlinks: i64,
}

fn connections(db: &Connection, id: &str) -> Result<Connections, String> {
    let e = |e: rusqlite::Error| e.to_string();
    let tags = db
        .prepare("SELECT name FROM document_tags WHERE document_id = ?1 ORDER BY name")
        .map_err(e)?
        .query_map(params![id], |r| r.get(0))
        .map_err(e)?
        .collect::<Result<_, _>>()
        .map_err(e)?;
    let links = db
        .prepare(
            "SELECT d.id, d.title FROM document_links l JOIN documents d ON d.id = l.target_id
              WHERE l.source_id = ?1 AND d.is_deleted = 0 ORDER BY d.title, d.id",
        )
        .map_err(e)?
        .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(e)?
        .collect::<Result<_, _>>()
        .map_err(e)?;
    let backlinks = db
        .query_row(
            "SELECT COUNT(*) FROM document_links l JOIN documents d ON d.id = l.source_id
              WHERE l.target_id = ?1 AND d.is_deleted = 0",
            params![id],
            |r| r.get(0),
        )
        .map_err(e)?;
    let pinned = db
        .query_row(
            "SELECT pinned FROM documents WHERE id = ?1",
            params![id],
            |r| r.get::<_, i64>(0),
        )
        .map_err(e)?
        != 0;
    Ok(Connections {
        tags,
        pinned,
        links,
        backlinks,
    })
}

/// What the page renders a note to (`readNote` in src/lib/mcp/relay.ts).
#[derive(Deserialize)]
struct Rendered {
    markdown: String,
    revision: String,
    images: Vec<RenderedImage>,
}

#[derive(Deserialize)]
struct RenderedImage {
    #[serde(rename = "ref")]
    reference: String,
    kind: String,
    alt: Option<String>,
}

pub(super) async fn read_note(
    ctx: &Arc<Context>,
    id: String,
    include_images: bool,
) -> Result<Answer, String> {
    let (row, linked) = {
        let id = id.clone();
        ctx.sql(move |db| match note_row(db, &id)? {
            Some(row) => Ok((Some(row), Some(connections(db, &id)?))),
            None => Ok((None, None)),
        })
        .await?
    };
    let (Some(row), Some(linked)) = (row, linked) else {
        return Err(format!("There is no note with id {id:?}."));
    };

    let rendered: Rendered =
        serde_json::from_value(ctx.page.ask("readNote", json!({ "docId": id })).await?)
            .map_err(|e| format!("Oyot's window answered with something else: {e}"))?;

    let hashes: Vec<String> = rendered
        .images
        .iter()
        .filter(|i| i.kind == "attachment")
        .map(|i| i.reference.clone())
        .collect();
    let stored = ctx.sql(move |db| stored_attachments(db, &hashes)).await?;

    let mut text = format!(
        "Title: {}\nId: {} ({})\nCreated {}, updated {}\nRevision: {}\n",
        row.title,
        id,
        row.kind,
        day(row.created_at),
        day(row.updated_at),
        rendered.revision
    );
    if !linked.tags.is_empty() {
        text.push_str(&format!("Tags: {}\n", linked.tags.join(", ")));
    }
    if linked.pinned {
        text.push_str("Pinned\n");
    }
    if !linked.links.is_empty() {
        let named: Vec<String> = linked
            .links
            .iter()
            .map(|(i, t)| format!("{t} ({i})"))
            .collect();
        text.push_str(&format!("Links to: {}\n", named.join(", ")));
    }
    if linked.backlinks > 0 {
        text.push_str(&format!(
            "Linked from {} (see get_backlinks)\n",
            linked.backlinks
        ));
    }
    let mut images = Vec::new();
    if !rendered.images.is_empty() {
        text.push_str("Images (see read_attachment):\n");
    }
    for image in &rendered.images {
        let (address, detail, available) = if image.kind == "inline" {
            (
                format!("{INLINE_SCHEME}{}", image.reference),
                "inline; give read_attachment this note's id".to_string(),
                true,
            )
        } else {
            let found = stored.get(&image.reference);
            let detail = match found {
                Some((mime, true)) => mime.clone(),
                Some((mime, false)) => format!("{mime}, not on this device yet"),
                None => "not on this device yet".to_string(),
            };
            (
                format!("{ATTACHMENT_SCHEME}{}", image.reference),
                detail,
                matches!(found, Some((_, true))),
            )
        };
        let alt = image
            .alt
            .as_deref()
            .map(|a| format!(" \"{a}\""))
            .unwrap_or_default();
        text.push_str(&format!("- {address}{alt} ({detail})\n"));
        images.push(json!({
            "ref": address,
            "kind": image.kind,
            "alt": image.alt,
            "mime": found_mime(&stored, image),
            "available": available,
        }));
    }

    let truncated = rendered.markdown.len() > MAX_MARKDOWN;
    let markdown = if truncated {
        let mut cut = MAX_MARKDOWN;
        while !rendered.markdown.is_char_boundary(cut) {
            cut -= 1;
        }
        format!(
            "{}\n\n[Cut short: the note is {} KB, and only the first {} KB is shown.]\n",
            &rendered.markdown[..cut],
            rendered.markdown.len() / 1000,
            MAX_MARKDOWN / 1000
        )
    } else {
        rendered.markdown.clone()
    };
    text.push_str("\n---\n\n");
    text.push_str(&markdown);

    let mut answer = Answer::new(
        text,
        json!({
            "id": id,
            "title": row.title,
            "type": row.kind,
            "created_at": iso(row.created_at),
            "updated_at": iso(row.updated_at),
            "revision": rendered.revision,
            "tags": linked.tags,
            "pinned": linked.pinned,
            "links": linked.links.iter().map(|(i, t)| json!({ "id": i, "title": t })).collect::<Vec<_>>(),
            "backlinks": linked.backlinks,
            "markdown": markdown,
            "truncated": truncated,
            "images": images,
        }),
    );

    if include_images {
        let mut budget = RESULT_IMAGE_BUDGET;
        let mut skipped = Vec::new();
        for (n, image) in rendered.images.iter().enumerate() {
            if answer.images.len() >= MAX_IMAGES_PER_NOTE || budget < MIN_IMAGE_BUDGET {
                skipped.push(format!("image {} (no room left in this answer)", n + 1));
                continue;
            }
            let target = if image.kind == "inline" {
                Target::Inline {
                    note_id: id.clone(),
                    id: image.reference.clone(),
                }
            } else {
                Target::Attachment(image.reference.clone())
            };
            match fetch_image(ctx, &target, budget).await {
                Ok(fitted) => {
                    budget = budget.saturating_sub(fitted.bytes.len());
                    answer.images.push(fitted.block(&target.address(), n + 1));
                }
                Err(reason) => skipped.push(format!("image {}: {reason}", n + 1)),
            }
        }
        if !skipped.is_empty() {
            answer.data["images_not_included"] = json!(skipped);
            answer.text.push_str(&format!(
                "\n[Images not included: {}]\n",
                skipped.join("; ")
            ));
        }
    }
    Ok(answer)
}

/// The ids `read_notes` was given, each once and in the order asked, and
/// the ones asked for again.
fn note_ids(args: &Args) -> Result<(Vec<String>, Vec<String>), String> {
    let list = match args.0.get("ids") {
        None | Some(serde_json::Value::Null) => return Err("ids is required.".to_string()),
        Some(serde_json::Value::Array(list)) => list,
        Some(_) => return Err("ids must be a list of note ids.".to_string()),
    };
    if list.is_empty() || list.len() > MAX_READ_NOTES {
        return Err(format!(
            "ids must hold 1 to {MAX_READ_NOTES} note ids, not {}. Read the rest in another call.",
            list.len()
        ));
    }
    let mut ids: Vec<String> = Vec::new();
    let mut repeated: Vec<String> = Vec::new();
    for id in list {
        let id = id
            .as_str()
            .ok_or_else(|| "ids must be a list of strings, one note id each.".to_string())?;
        if ids.iter().any(|seen| seen == id) {
            if !repeated.iter().any(|seen| seen == id) {
                repeated.push(id.to_string());
            }
        } else {
            ids.push(id.to_string());
        }
    }
    Ok((ids, repeated))
}

/// Several notes, one after another, sharing one budget of Markdown. The
/// first is always read, cut short if it is long; the first one that no
/// longer fits, and every one after it, is left out for `read_note`.
async fn read_notes(ctx: &Arc<Context>, args: &Args) -> Result<Answer, String> {
    let (ids, repeated) = note_ids(args)?;
    let mut text = String::new();
    let mut notes: Vec<serde_json::Value> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut left_out: Vec<String> = Vec::new();
    let mut used = 0;
    for id in ids {
        if !left_out.is_empty() {
            left_out.push(id);
            continue;
        }
        let exists = {
            let id = id.clone();
            ctx.sql(move |db| note_row(db, &id)).await?.is_some()
        };
        if !exists {
            missing.push(id);
            continue;
        }
        let read = read_note(ctx, id.clone(), false).await?;
        let size = read.data["markdown"].as_str().map_or(0, str::len);
        if !notes.is_empty() && used + size > MAX_MARKDOWN {
            left_out.push(id);
            continue;
        }
        used += size;
        text.push_str(&format!(
            "===== Note {} of the answer =====\n{}\n\n",
            notes.len() + 1,
            read.text
        ));
        notes.push(read.data);
    }
    if !missing.is_empty() {
        text.push_str(&format!(
            "No note has the id {}. Search for the right id.\n",
            quoted(&missing)
        ));
    }
    if !left_out.is_empty() {
        text.push_str(&format!(
            "Left out, because this answer is full: {}. Read each with read_note.\n",
            quoted(&left_out)
        ));
    }
    if !repeated.is_empty() {
        text.push_str(&format!(
            "Asked for more than once and read once: {}.\n",
            quoted(&repeated)
        ));
    }
    if notes.is_empty() {
        text.push_str("No note was read.\n");
    }
    Ok(Answer::new(
        text,
        json!({
            "notes": notes,
            "missing": missing,
            "left_out": left_out,
            "repeated": repeated,
        }),
    ))
}

fn quoted(ids: &[String]) -> String {
    ids.iter()
        .map(|id| format!("{id:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn found_mime(stored: &HashMap<String, (String, bool)>, image: &RenderedImage) -> Option<String> {
    if image.kind == "inline" {
        return None;
    }
    stored.get(&image.reference).map(|(mime, _)| mime.clone())
}

/// Each hash's stored type, and whether this device holds its bytes.
fn stored_attachments(
    db: &Connection,
    hashes: &[String],
) -> Result<HashMap<String, (String, bool)>, String> {
    let mut out = HashMap::new();
    let mut stmt = db
        .prepare("SELECT mime_type, is_fully_downloaded FROM attachments WHERE hash = ?1")
        .map_err(|e| e.to_string())?;
    for hash in hashes {
        let row: Option<(String, i64)> = stmt
            .query_row(params![hash], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some((mime, held)) = row {
            out.insert(hash.clone(), (mime, held == 1));
        }
    }
    Ok(out)
}

/// The id of the day's journal, if there is one.
async fn find_journal(ctx: &Arc<Context>, date: &str) -> Result<Option<String>, String> {
    let id = journal_id(date)?;
    ctx.sql(move |db| {
        db.query_row(
            "SELECT id FROM documents WHERE type = 'journal' AND id = ?1 AND is_deleted = 0",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    })
    .await
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

async fn get_journal(ctx: &Arc<Context>, args: &Args) -> Result<Answer, String> {
    let given = args.optional_str("date")?;
    let date = given.map_or_else(today, str::to_string);
    let include = args.optional_bool("include_images")?.unwrap_or(false);
    match find_journal(ctx, &date).await? {
        Some(id) => {
            let mut answer = read_note(ctx, id, include).await?;
            answer.data["date"] = json!(date);
            Ok(answer)
        }
        None => {
            let which = if given.is_none() { " (today)" } else { "" };
            Ok(Answer::new(
                format!("There is no journal for {date}{which}.\n"),
                json!({ "date": date, "found": false }),
            ))
        }
    }
}

/// Most days one `get_journals` call reads.
const MAX_JOURNAL_DAYS: usize = 31;

async fn get_journals(ctx: &Arc<Context>, args: &Args) -> Result<Answer, String> {
    let day_of = |key: &str, raw: &str| {
        chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
            .map_err(|_| format!("{key} must be a day, as YYYY-MM-DD."))
    };
    let from = day_of("from", args.required_str("from")?)?;
    let to = match args.optional_str("to")? {
        Some(to) => day_of("to", to)?,
        None => day_of("to", &today())?,
    };
    if from > to {
        return Err(format!(
            "from ({from}) is after to ({to}). Give the earlier day as from."
        ));
    }
    let count = (to - from).num_days() as usize + 1;
    if count > MAX_JOURNAL_DAYS {
        return Err(format!(
            "That is {count} days; at most {MAX_JOURNAL_DAYS} can be read at once. \
             Ask for a shorter range, and then the rest."
        ));
    }

    let mut text = String::new();
    let (mut journals, mut missing, mut left_out) = (Vec::new(), Vec::new(), Vec::new());
    let mut room = MAX_MARKDOWN;
    for date in from.iter_days().take(count).map(|d| d.to_string()) {
        let Some(id) = find_journal(ctx, &date).await? else {
            missing.push(date);
            continue;
        };
        if room == 0 {
            left_out.push(date);
            continue;
        }
        let read = read_note(ctx, id.clone(), false).await?;
        let revision = read.data["revision"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut markdown = read.data["markdown"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut truncated = read.data["truncated"] == true;
        if markdown.len() > room {
            let mut cut = room;
            while !markdown.is_char_boundary(cut) {
                cut -= 1;
            }
            markdown.truncate(cut);
            markdown.push_str("\n\n[Cut short: this answer is out of room.]\n");
            truncated = true;
            room = 0;
        } else {
            room -= markdown.len();
        }
        text.push_str(&format!(
            "=== {date} (id: {id}, revision: {revision}) ===\n\n{markdown}\n\n"
        ));
        journals.push(json!({
            "date": date,
            "id": id,
            "revision": revision,
            "markdown": markdown,
            "truncated": truncated,
        }));
    }
    if !missing.is_empty() {
        text.push_str(&format!("No journal for: {}.\n", missing.join(", ")));
    }
    if !left_out.is_empty() {
        text.push_str(&format!(
            "Left out, as this answer is full: {}. Read them with get_journal.\n",
            left_out.join(", ")
        ));
    }
    if journals.is_empty() && left_out.is_empty() {
        text = format!("There are no journals from {from} to {to}.\n");
    }
    Ok(Answer::new(
        text,
        json!({
            "from": from.to_string(),
            "to": to.to_string(),
            "journals": journals,
            "missing": missing,
            "left_out": left_out,
        }),
    ))
}

/// A note's headings, as the page counts them (`outline` in src/lib/mcp/relay.ts).
#[derive(Deserialize)]
struct Outline {
    revision: String,
    bytes: u64,
    opening: Option<Weight>,
    headings: Vec<OutlineHeading>,
}

#[derive(Deserialize)]
struct Weight {
    bytes: u64,
    open_tasks: u64,
}

#[derive(Deserialize)]
struct OutlineHeading {
    level: u64,
    text: String,
    occurrence: u64,
    open_tasks: u64,
    bytes: u64,
}

async fn get_outline(ctx: &Arc<Context>, args: &Args) -> Result<Answer, String> {
    let id = args.required_str("id")?.to_string();
    let row = {
        let id = id.clone();
        ctx.sql(move |db| note_row(db, &id)).await?
    }
    .ok_or_else(|| format!("There is no note with id {id:?}."))?;
    let outline: Outline =
        serde_json::from_value(ctx.page.ask("outline", json!({ "docId": id })).await?)
            .map_err(|e| format!("Oyot's window answered with something else: {e}"))?;

    let weight = |bytes: u64, open: u64| format!("{bytes} bytes, {open} open {}", count_word(open));
    let mut text = format!(
        "Outline of {} (id {id}, {}). Revision: {}. {} bytes of Markdown.\n",
        row.title, row.kind, outline.revision, outline.bytes
    );
    if let Some(opening) = &outline.opening {
        text.push_str(&format!(
            "Before the first heading: {}\n",
            weight(opening.bytes, opening.open_tasks)
        ));
    }
    if outline.headings.is_empty() {
        text.push_str("No headings.\n");
    }
    let repeated = repeated_headings(outline.headings.iter().map(|h| h.text.as_str()));
    for heading in &outline.headings {
        let again = if repeated.contains(&heading_key(&heading.text)) {
            format!(" (occurrence {})", heading.occurrence)
        } else {
            String::new()
        };
        text.push_str(&format!(
            "{} {}{again} - {}\n",
            "#".repeat(heading.level as usize),
            heading.text,
            weight(heading.bytes, heading.open_tasks)
        ));
    }
    if !outline.headings.is_empty() {
        text.push_str("\nread_note with a heading reads just that section.\n");
    }

    let headings: Vec<Value> = outline
        .headings
        .iter()
        .map(|h| {
            json!({
                "level": h.level,
                "text": h.text,
                "occurrence": h.occurrence,
                "open_tasks": h.open_tasks,
                "bytes": h.bytes,
            })
        })
        .collect();
    Ok(Answer::new(
        text,
        json!({
            "id": id,
            "title": row.title,
            "type": row.kind,
            "revision": outline.revision,
            "bytes": outline.bytes,
            "opening": outline.opening.map(|o| json!({ "bytes": o.bytes, "open_tasks": o.open_tasks })),
            "headings": headings,
        }),
    ))
}

fn count_word(open: u64) -> &'static str {
    if open == 1 {
        "task"
    } else {
        "tasks"
    }
}

/// A heading as an assistant names it, the way the page matches it.
fn heading_key(text: &str) -> String {
    text.trim()
        .trim_start_matches('#')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The headings whose words appear more than once.
fn repeated_headings<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    for text in texts {
        *seen.entry(heading_key(text)).or_default() += 1;
    }
    seen.into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(key, _)| key)
        .collect()
}

/// What an assistant is told when the heading it named cannot be found: what
/// went wrong, and the note's headings to choose from. `answer` is the page's.
pub(super) fn heading_refusal(heading: &str, occurrence: Option<u64>, answer: &Value) -> String {
    let count = answer["count"].as_u64().unwrap_or(0);
    let mut text = match (answer["status"].as_str(), occurrence) {
        (Some("ambiguous"), _) => format!(
            "{heading:?} is the heading of {count} sections. Say which with occurrence, from 1 \
             to {count}."
        ),
        (Some("occurrence"), Some(n)) => format!(
            "There {} only {count} {heading:?} {}, so there is no occurrence {n}.",
            if count == 1 { "is" } else { "are" },
            if count == 1 { "heading" } else { "headings" }
        ),
        _ => format!("There is no heading {heading:?} in this note."),
    };
    let headings = answer["headings"].as_array().cloned().unwrap_or_default();
    if headings.is_empty() {
        text.push_str(" The note has no headings.");
        return text;
    }
    let repeated = repeated_headings(headings.iter().filter_map(|h| h["text"].as_str()));
    text.push_str(" Its headings are:\n");
    for h in &headings {
        let words = h["text"].as_str().unwrap_or_default();
        let again = if repeated.contains(&heading_key(words)) {
            format!(" (occurrence {})", h["occurrence"].as_u64().unwrap_or(1))
        } else {
            String::new()
        };
        text.push_str(&format!(
            "{} {words}{again}\n",
            "#".repeat(h["level"].as_u64().unwrap_or(1) as usize)
        ));
    }
    text
}

/// What the page answers to `readSection`: one section, under the whole
/// note's revision.
#[derive(Deserialize)]
struct RenderedSection {
    markdown: String,
    revision: String,
    images: Vec<RenderedImage>,
    heading: SectionHeading,
}

#[derive(Deserialize)]
struct SectionHeading {
    level: u64,
    text: String,
    occurrence: u64,
}

/// `read_note` with a heading: only that section's Markdown, under the same
/// header, and the revision of the whole note.
async fn read_section(
    ctx: &Arc<Context>,
    id: String,
    heading: String,
    occurrence: Option<u64>,
    include_images: bool,
) -> Result<Answer, String> {
    let row = {
        let id = id.clone();
        ctx.sql(move |db| note_row(db, &id)).await?
    }
    .ok_or_else(|| format!("There is no note with id {id:?}."))?;

    let found = ctx
        .page
        .ask(
            "readSection",
            json!({ "docId": id, "heading": heading, "occurrence": occurrence }),
        )
        .await?;
    if found["status"] != "found" {
        return Err(heading_refusal(&heading, occurrence, &found));
    }
    let section: RenderedSection = serde_json::from_value(found)
        .map_err(|e| format!("Oyot's window answered with something else: {e}"))?;

    let hashes: Vec<String> = section
        .images
        .iter()
        .filter(|i| i.kind == "attachment")
        .map(|i| i.reference.clone())
        .collect();
    let stored = ctx.sql(move |db| stored_attachments(db, &hashes)).await?;

    let words = &section.heading.text;
    let mut text = format!(
        "Title: {}\nId: {} ({})\nCreated {}, updated {}\nRevision: {}\n\
         Section: {} {words} (occurrence {}), not the whole note. The revision is the whole note's.\n",
        row.title,
        id,
        row.kind,
        day(row.created_at),
        day(row.updated_at),
        section.revision,
        "#".repeat(section.heading.level as usize),
        section.heading.occurrence
    );
    let mut images = Vec::new();
    if !section.images.is_empty() {
        text.push_str("Images (see read_attachment):\n");
    }
    for image in &section.images {
        let (address, detail, available) = if image.kind == "inline" {
            (
                format!("{INLINE_SCHEME}{}", image.reference),
                "inline; give read_attachment this note's id".to_string(),
                true,
            )
        } else {
            let found = stored.get(&image.reference);
            let detail = match found {
                Some((mime, true)) => mime.clone(),
                Some((mime, false)) => format!("{mime}, not on this device yet"),
                None => "not on this device yet".to_string(),
            };
            (
                format!("{ATTACHMENT_SCHEME}{}", image.reference),
                detail,
                matches!(found, Some((_, true))),
            )
        };
        let alt = image
            .alt
            .as_deref()
            .map(|a| format!(" \"{a}\""))
            .unwrap_or_default();
        text.push_str(&format!("- {address}{alt} ({detail})\n"));
        images.push(json!({
            "ref": address,
            "kind": image.kind,
            "alt": image.alt,
            "mime": found_mime(&stored, image),
            "available": available,
        }));
    }

    let truncated = section.markdown.len() > MAX_MARKDOWN;
    let markdown = if truncated {
        let mut cut = MAX_MARKDOWN;
        while !section.markdown.is_char_boundary(cut) {
            cut -= 1;
        }
        format!(
            "{}\n\n[Cut short: the section is {} KB, and only the first {} KB is shown.]\n",
            &section.markdown[..cut],
            section.markdown.len() / 1000,
            MAX_MARKDOWN / 1000
        )
    } else {
        section.markdown.clone()
    };
    text.push_str("\n---\n\n");
    text.push_str(&markdown);

    let mut answer = Answer::new(
        text,
        json!({
            "id": id,
            "title": row.title,
            "type": row.kind,
            "created_at": iso(row.created_at),
            "updated_at": iso(row.updated_at),
            "revision": section.revision,
            "section": {
                "level": section.heading.level,
                "text": section.heading.text,
                "occurrence": section.heading.occurrence,
            },
            "markdown": markdown,
            "truncated": truncated,
            "images": images,
        }),
    );

    if include_images {
        let mut budget = RESULT_IMAGE_BUDGET;
        let mut skipped = Vec::new();
        for (n, image) in section.images.iter().enumerate() {
            if answer.images.len() >= MAX_IMAGES_PER_NOTE || budget < MIN_IMAGE_BUDGET {
                skipped.push(format!("image {} (no room left in this answer)", n + 1));
                continue;
            }
            let target = if image.kind == "inline" {
                Target::Inline {
                    note_id: id.clone(),
                    id: image.reference.clone(),
                }
            } else {
                Target::Attachment(image.reference.clone())
            };
            match fetch_image(ctx, &target, budget).await {
                Ok(fitted) => {
                    budget = budget.saturating_sub(fitted.bytes.len());
                    answer.images.push(fitted.block(&target.address(), n + 1));
                }
                Err(reason) => skipped.push(format!("image {}: {reason}", n + 1)),
            }
        }
        if !skipped.is_empty() {
            answer.text.push_str(&format!(
                "\n[Images not included: {}]\n",
                skipped.join("; ")
            ));
        }
    }
    Ok(answer)
}

/// The `occurrence` argument, counted from 1, when one was given.
pub(super) fn occurrence(args: &Args) -> Result<Option<u64>, String> {
    // 0 is the default and not a valid answer, so it can only mean "not given".
    let n = args.count("occurrence", 0, 1, 10_000)?;
    Ok((n > 0).then_some(n))
}

/// A journal's id, from its day: the title is the day as `YYYY-MM-DD`, and
/// the id is the day written out (`20 Oct 2026`), which is what lets two
/// devices that both make the day's journal end up with one.
pub(super) fn journal_id(date: &str) -> Result<String, String> {
    const BAD: &str = "date must be a day, as YYYY-MM-DD.";
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| BAD.to_string())?;
    format_journal_date(date).ok_or_else(|| BAD.to_string())
}

/// An image, by where it is kept.
enum Target {
    Attachment(String),
    Inline { note_id: String, id: String },
}

impl Target {
    fn address(&self) -> String {
        match self {
            Target::Attachment(hash) => format!("{ATTACHMENT_SCHEME}{hash}"),
            Target::Inline { id, .. } => format!("{INLINE_SCHEME}{id}"),
        }
    }

    /// What an assistant wrote, as an image: an address or a bare hash, and
    /// for an inline image the note it is in.
    fn parse(raw: &str, note_id: Option<&str>) -> Result<Target, String> {
        let raw = raw.trim();
        let hash = raw
            .strip_prefix(ATTACHMENT_SCHEME)
            .unwrap_or(raw)
            .to_lowercase();
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(Target::Attachment(hash));
        }
        let id = raw.strip_prefix(INLINE_SCHEME).unwrap_or(raw);
        if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
            let note_id = note_id.ok_or("An inline image needs note_id, the note it is in.")?;
            return Ok(Target::Inline {
                note_id: note_id.to_string(),
                id: id.to_string(),
            });
        }
        Err(format!(
            "{raw:?} is not an image or an email. Use an {ATTACHMENT_SCHEME}<hash> or {INLINE_SCHEME}<n> from read_note."
        ))
    }
}

async fn read_attachment(ctx: &Arc<Context>, args: &Args) -> Result<Answer, String> {
    let target = Target::parse(args.required_str("ref")?, args.optional_str("note_id")?)?;
    if let Target::Attachment(hash) = &target {
        if let Some(answer) = read_email(ctx, hash).await? {
            return Ok(answer);
        }
    }
    let fitted = fetch_image(ctx, &target, RESULT_IMAGE_BUDGET).await?;
    let address = target.address();
    let mut answer = Answer::new(
        format!("{}\n", fitted.describe(&address)),
        json!({
            "ref": address,
            "mime": fitted.mime,
            "width": fitted.width,
            "height": fitted.height,
            "scaled": fitted.scaled,
            "first_frame_only": fitted.first_frame_only,
        }),
    );
    answer.images.push(fitted.block(&address, 1));
    Ok(answer)
}

/// An email, as text, when the attachment is one. `None` for anything else,
/// which is read as an image.
///
/// Parsed in Rust, like the preview's, and given as plain text: the
/// headers, the body as words (HTML reduced to its text), and the files it
/// carries. Held to the same rules as an image: only one a live note holds,
/// and only once this device has it.
async fn read_email(ctx: &Arc<Context>, hash: &str) -> Result<Option<Answer>, String> {
    let address = address_of(hash);
    let (mime, held) = {
        let hash = hash.to_string();
        ctx.sql(move |db| {
            let mime: Option<String> = db
                .query_row(
                    "SELECT mime_type FROM attachments WHERE hash = ?1",
                    params![&hash],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            Ok((mime, attachment_held(db, &hash)?))
        })
        .await?
    };
    if !mime.as_deref().is_some_and(attachment_types::is_email) {
        return Ok(None);
    }
    match held {
        Held::NotInANote => return Err(format!("No note holds the email {address}.")),
        Held::NotHere => {
            (ctx.fetch_attachment)(hash);
            return Err(format!(
                "{address} is not on this device yet. Oyot has asked the user's other devices \
                 for it; try again in a minute."
            ));
        }
        Held::Here => {}
    }
    let read = {
        let ctx = ctx.clone();
        let hash = hash.to_string();
        tauri::async_runtime::spawn_blocking(move || {
            read_attachment_bytes(&ctx.db, &ctx.data_dir, &hash)
                .and_then(|read| read.ok_or_else(|| "not on this device".to_string()))
                .and_then(|(_, bytes)| email_answer(&address_of(&hash), &bytes))
        })
        .await
        .map_err(|e| e.to_string())??
    };
    Ok(Some(read))
}

fn address_of(hash: &str) -> String {
    format!("{ATTACHMENT_SCHEME}{hash}")
}

/// An email as an assistant reads it.
fn email_answer(address: &str, bytes: &[u8]) -> Result<Answer, String> {
    let view = email::view_of(bytes)?;
    let (_, body) = email::search_text(bytes);

    let mut text = format!("Email {address}\n");
    let subject = view.subject.as_deref().unwrap_or("(no subject)");
    text.push_str(&format!("Subject: {subject}\n"));
    if let Some(from) = &view.from {
        text.push_str(&format!("From: {from}\n"));
    }
    if !view.to.is_empty() {
        text.push_str(&format!("To: {}\n", view.to.join(", ")));
    }
    if !view.cc.is_empty() {
        text.push_str(&format!("Cc: {}\n", view.cc.join(", ")));
    }
    if let Some(date) = &view.date {
        text.push_str(&format!("Date: {date}\n"));
    }

    let body = body.trim();
    let truncated = body.len() > MAX_MARKDOWN;
    let shown = if truncated {
        let mut cut = MAX_MARKDOWN;
        while !body.is_char_boundary(cut) {
            cut -= 1;
        }
        &body[..cut]
    } else {
        body
    };
    text.push('\n');
    text.push_str(if shown.is_empty() {
        "(no message)"
    } else {
        shown
    });
    text.push('\n');
    if truncated {
        text.push_str(&format!(
            "\n[Cut short: the message is {} KB, and only the first {} KB is shown.]\n",
            body.len() / 1000,
            MAX_MARKDOWN / 1000
        ));
    }
    if !view.parts.is_empty() {
        text.push_str("\nFiles in it (the user can save them from the email in Oyot):\n");
        for part in &view.parts {
            text.push_str(&format!(
                "- {} ({}, {} bytes)\n",
                part.name, part.mime, part.size
            ));
        }
    }

    Ok(Answer::new(
        text,
        json!({
            "ref": address,
            "kind": "email",
            "subject": view.subject,
            "from": view.from,
            "to": view.to,
            "cc": view.cc,
            "date": view.date,
            "body": shown,
            "truncated": truncated,
            "files": view.parts.iter().map(|part| json!({
                "name": part.name,
                "mime": part.mime,
                "size": part.size,
            })).collect::<Vec<_>>(),
        }),
    ))
}

/// An image ready to send.
struct Fitted {
    bytes: Vec<u8>,
    mime: String,
    width: Option<u32>,
    height: Option<u32>,
    scaled: bool,
    first_frame_only: bool,
}

impl Fitted {
    fn describe(&self, address: &str) -> String {
        let mut parts = vec![self.mime.clone()];
        if let (Some(w), Some(h)) = (self.width, self.height) {
            parts.push(format!("{w}x{h}"));
        }
        if self.scaled {
            parts.push("scaled down to fit".to_string());
        }
        if self.first_frame_only {
            parts.push("first frame only".to_string());
        }
        format!("{address} ({})", parts.join(", "))
    }

    fn block(&self, address: &str, n: usize) -> ImageBlock {
        ImageBlock {
            label: format!("Image {n}: {}", self.describe(address)),
            mime: self.mime.clone(),
            base64: BASE64.encode(&self.bytes),
        }
    }
}

/// What the database says of an attachment.
enum Held {
    /// No live note embeds it, so it is not the assistant's to see.
    NotInANote,
    /// A note embeds it, but this device does not have it yet.
    NotHere,
    Here,
}

fn attachment_held(db: &Connection, hash: &str) -> Result<Held, String> {
    let in_note: bool = db
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM document_attachments a
                              JOIN documents d ON d.id = a.document_id
                             WHERE a.hash = ?1 AND d.is_deleted = 0)",
            params![hash],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !in_note {
        return Ok(Held::NotInANote);
    }
    Ok(if has_attachment(db, hash)? {
        Held::Here
    } else {
        Held::NotHere
    })
}

async fn fetch_image(ctx: &Arc<Context>, target: &Target, budget: usize) -> Result<Fitted, String> {
    let (mime, bytes) = match target {
        Target::Attachment(hash) => {
            let held = {
                let hash = hash.clone();
                ctx.sql(move |db| attachment_held(db, &hash)).await?
            };
            match held {
                Held::NotInANote => {
                    return Err(format!("No note holds the image {}.", target.address()));
                }
                Held::NotHere => {
                    (ctx.fetch_attachment)(hash);
                    return Err(format!(
                        "{} is not on this device yet. Oyot has asked the user's other devices \
                         for it; try again in a minute.",
                        target.address()
                    ));
                }
                Held::Here => {}
            }
            let read = {
                let ctx = ctx.clone();
                let hash = hash.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    read_attachment_bytes(&ctx.db, &ctx.data_dir, &hash)
                })
                .await
                .map_err(|e| e.to_string())??
            };
            read.ok_or_else(|| format!("{} is not on this device yet.", target.address()))?
        }
        Target::Inline { note_id, id } => {
            let exists = {
                let note_id = note_id.clone();
                ctx.sql(move |db| note_row(db, &note_id)).await?.is_some()
            };
            if !exists {
                return Err(format!("There is no note with id {note_id:?}."));
            }
            let answer = ctx
                .page
                .ask("inlineImage", json!({ "docId": note_id, "id": id }))
                .await?;
            let image: PageImage = serde_json::from_value(answer)
                .map_err(|e| format!("Oyot's window answered with something else: {e}"))?;
            let bytes = BASE64
                .decode(image.base64)
                .map_err(|e| format!("Oyot's window sent an image that is not base64: {e}"))?;
            (image.mime, bytes)
        }
    };
    fit(ctx, mime, bytes, budget).await
}

#[derive(Deserialize)]
struct PageImage {
    mime: String,
    base64: String,
}

/// What the page made of an image it was asked to redraw
/// (`prepareImage` in src/lib/mcp/relay.ts).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prepared {
    ok: bool,
    reason: Option<String>,
    mime: Option<String>,
    base64: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    #[serde(default)]
    scaled: bool,
    #[serde(default)]
    first_frame_only: bool,
}

/// The image as it is when it is already fit to send, and otherwise as the
/// page redraws it.
async fn fit(
    ctx: &Arc<Context>,
    mime: String,
    bytes: Vec<u8>,
    budget: usize,
) -> Result<Fitted, String> {
    let readable = READABLE_TYPES.contains(&mime.as_str());
    let size = imagesize::dimensions(&bytes, &mime);
    let small = size.is_some_and(|(w, h)| w.max(h) <= MAX_EDGE);
    let upright = mime != "image/jpeg" || !imagesize::jpeg_is_turned(&bytes);
    if readable && small && upright && bytes.len() <= budget {
        return Ok(Fitted {
            bytes,
            mime,
            width: size.map(|s| s.0),
            height: size.map(|s| s.1),
            scaled: false,
            first_frame_only: false,
        });
    }

    let answer = ctx
        .page
        .ask(
            "prepareImage",
            json!({ "mime": mime, "base64": BASE64.encode(&bytes), "maxBytes": budget }),
        )
        .await?;
    let prepared: Prepared = serde_json::from_value(answer)
        .map_err(|e| format!("Oyot's window answered with something else: {e}"))?;
    if !prepared.ok {
        return Err(match prepared.reason.as_deref() {
            Some("unsupported_type") => format!("Oyot cannot read an image of type {mime}."),
            Some("too_large") => "The image is too large to send, even scaled down.".to_string(),
            other => format!(
                "The image could not be prepared: {}",
                other.unwrap_or("unknown")
            ),
        });
    }
    let (Some(mime), Some(base64)) = (prepared.mime, prepared.base64) else {
        return Err("Oyot's window sent an image with nothing in it.".to_string());
    };
    Ok(Fitted {
        bytes: BASE64
            .decode(base64)
            .map_err(|e| format!("Oyot's window sent an image that is not base64: {e}"))?,
        mime,
        width: prepared.width,
        height: prepared.height,
        scaled: prepared.scaled,
        first_frame_only: prepared.first_frame_only,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_named_by_its_address_or_its_hash() {
        let hash = "A".repeat(64);
        assert!(matches!(
            Target::parse(&format!("oyot-attachment://{hash}"), None),
            Ok(Target::Attachment(h)) if h == "a".repeat(64)
        ));
        assert!(matches!(
            Target::parse(&hash, None),
            Ok(Target::Attachment(_))
        ));
        assert!(matches!(
            Target::parse("oyot-inline-image://2", Some("n1")),
            Ok(Target::Inline { note_id, id }) if note_id == "n1" && id == "2"
        ));
        assert!(Target::parse("oyot-inline-image://2", None).is_err());
        assert!(Target::parse("cat.png", None).is_err());
    }
}
