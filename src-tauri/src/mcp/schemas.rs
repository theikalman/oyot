//! What each tool's answer looks like, and what a client shows for it
//! (ADR 0037, decision 5).
//!
//! These are attached by name in `tools::list`, so the tool definitions stay
//! as they are. The schemas are permissive on purpose: extra properties are
//! allowed, and `required` names only the fields every successful answer has,
//! so a field added to an answer later does not break the match the spec asks
//! for between `structuredContent` and its schema.
//!
//! A tool with no entry gets no title and no schema.
//!
//! `read_note`, `get_journal` and `read_attachment` declare no schema. They
//! are the tools that can send images, and it could not be found out whether
//! Claude Code shows an image next to `structuredContent`, so they keep the
//! answer they have until it is known.

use serde_json::{json, Value};

/// The name a client shows for a tool.
pub fn title(name: &str) -> Option<&'static str> {
    Some(match name {
        "search_notes" => "Search notes",
        "list_notes" => "List notes",
        "read_note" => "Read a note",
        "get_journal" => "Read a journal",
        "list_todos" => "List tasks",
        "list_tags" => "List tags",
        "notes_with_tag" => "Notes with a tag",
        "get_backlinks" => "Find backlinks",
        "read_attachment" => "Look at an image or email",
        "create_note" => "Create a note",
        "create_note_from_html" => "Save an HTML page as a note",
        "edit_note" => "Rewrite a note",
        "append_to_note" => "Add to a note",
        "append_to_journal" => "Add to a journal",
        "rename_note" => "Rename a note",
        "toggle_todo" => "Tick or untick a task",
        _ => return None,
    })
}

/// The JSON Schema of a tool's `structuredContent`, if it has one.
pub fn output(name: &str) -> Option<Value> {
    let changed = || json!({ "type": "string", "enum": ["changed", "unchanged"] });
    Some(match name {
        "search_notes" => object(
            json!({
                "results": array_of(
                    object(
                        json!({
                            "id": string(),
                            "title": string(),
                            "type": kind(),
                            "snippet": string(),
                            "in_email": string(),
                        }),
                        &["id", "title", "type", "snippet"],
                    ),
                    "Best match first.",
                )
            }),
            &["results"],
        ),
        "list_notes" => object(
            json!({
                "notes": array_of(summary(), "The page of notes."),
                "total": integer(),
                "next_offset": {
                    "type": ["integer", "null"],
                    "description": "Pass as offset for the next page. Null on the last."
                },
            }),
            &["notes", "total", "next_offset"],
        ),
        "list_todos" => object(
            json!({
                "todos": array_of(
                    object(
                        json!({
                            "note_id": string(),
                            "note_title": string(),
                            "note_type": kind(),
                            "ordinal": integer(),
                            "text": string(),
                            "checked": boolean(),
                            "depth": integer(),
                        }),
                        &["note_id", "note_title", "note_type", "ordinal", "text", "checked", "depth"],
                    ),
                    "The tasks shown.",
                ),
                "total": integer(),
            }),
            &["todos", "total"],
        ),
        "list_tags" => object(
            json!({
                "tags": array_of(
                    object(
                        json!({ "name": string(), "notes": integer() }),
                        &["name", "notes"],
                    ),
                    "Most used first.",
                )
            }),
            &["tags"],
        ),
        "notes_with_tag" | "get_backlinks" => object(
            json!({ "notes": array_of(summary(), "The notes found.") }),
            &["notes"],
        ),
        "create_note" => object(
            json!({ "id": string(), "title": string(), "revision": string() }),
            &["id", "title", "revision"],
        ),
        "create_note_from_html" => object(
            json!({
                "id": string(),
                "title": string(),
                "revision": string(),
                "mode": { "type": "string", "enum": ["page", "editable"] },
                "warnings": array_of(string(), "What did not carry over."),
            }),
            &["id", "title", "revision", "mode", "warnings"],
        ),
        "edit_note" => object(
            json!({
                "id": string(),
                "status": changed(),
                "revision": string(),
                "blocks": integer(),
            }),
            &["id", "status", "revision", "blocks"],
        ),
        "append_to_note" => object(
            json!({ "id": string(), "status": changed(), "revision": string() }),
            &["id", "status", "revision"],
        ),
        "append_to_journal" => object(
            json!({
                "id": string(),
                "status": changed(),
                "revision": string(),
                "created": boolean(),
            }),
            &["id", "status", "revision"],
        ),
        "rename_note" => object(
            json!({ "id": string(), "title": string(), "previous_title": string() }),
            &["id", "title", "previous_title"],
        ),
        "toggle_todo" => object(
            json!({
                "status": changed(),
                "note_id": string(),
                "ordinal": integer(),
                "text": string(),
                "checked": boolean(),
            }),
            &["status", "note_id", "ordinal", "text", "checked"],
        ),
        _ => return None,
    })
}

fn summary() -> Value {
    object(
        json!({
            "id": string(),
            "title": string(),
            "type": kind(),
            "created_at": string(),
            "updated_at": string(),
            "pinned": boolean(),
            "todos": integer(),
            "todos_done": integer(),
        }),
        &[
            "id",
            "title",
            "type",
            "created_at",
            "updated_at",
            "pinned",
            "todos",
            "todos_done",
        ],
    )
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

fn array_of(items: Value, description: &str) -> Value {
    json!({ "type": "array", "items": items, "description": description })
}

fn kind() -> Value {
    json!({ "type": "string", "enum": ["note", "journal"] })
}

fn string() -> Value {
    json!({ "type": "string" })
}

fn integer() -> Value {
    json!({ "type": "integer" })
}

fn boolean() -> Value {
    json!({ "type": "boolean" })
}
