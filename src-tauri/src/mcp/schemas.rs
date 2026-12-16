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
        "get_journals" => "Read several days of journals",
        "get_outline" => "Outline a note",
        "read_notes" => "Read several notes",
        "read_attachment" => "Look at an image or email",
        "create_note" => "Create a note",
        "create_note_from_html" => "Save an HTML page as a note",
        "edit_note" => "Rewrite a note",
        "append_to_note" => "Add to a note",
        "replace_in_note" => "Change a passage in a note",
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
                            "updated_at": string(),
                            "snippet": string(),
                            "in_email": string(),
                        }),
                        &["id", "title", "type", "updated_at", "snippet"],
                    ),
                    "Best match first.",
                ),
                "matched": {
                    "type": "string",
                    "enum": ["all", "any"],
                    "description": "Whether the notes hold all the words, or only some."
                },
            }),
            &["results", "matched"],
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
                "next_offset": {
                    "type": ["integer", "null"],
                    "description": "Pass as offset for the next page. Null on the last."
                },
            }),
            &["todos", "total", "next_offset"],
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
        "get_journals" => object(
            json!({
                "from": string(),
                "to": string(),
                "journals": array_of(
                    object(
                        json!({
                            "date": string(),
                            "id": string(),
                            "revision": string(),
                            "markdown": string(),
                            "truncated": boolean(),
                        }),
                        &["date", "id", "revision", "markdown", "truncated"],
                    ),
                    "The days that have a journal, earliest first.",
                ),
                "missing": array_of(string(), "Days in the range with no journal."),
                "left_out": array_of(string(), "Days not read, as the answer is full."),
            }),
            &["from", "to", "journals", "missing", "left_out"],
        ),
        "get_outline" => object(
            json!({
                "id": string(),
                "title": string(),
                "type": kind(),
                "revision": string(),
                "bytes": integer(),
                "opening": {
                    "type": ["object", "null"],
                    "description": "What comes before the first heading. Null if nothing does.",
                    "properties": { "bytes": integer(), "open_tasks": integer() },
                },
                "headings": array_of(
                    object(
                        json!({
                            "level": integer(),
                            "text": string(),
                            "occurrence": integer(),
                            "open_tasks": integer(),
                            "bytes": integer(),
                        }),
                        &["level", "text", "occurrence", "open_tasks", "bytes"],
                    ),
                    "In the order of the note.",
                ),
            }),
            &[
                "id", "title", "type", "revision", "bytes", "opening", "headings",
            ],
        ),
        "read_notes" => object(
            json!({
                "notes": array_of(
                    object(
                        json!({
                            "id": string(),
                            "title": string(),
                            "type": kind(),
                            "created_at": string(),
                            "updated_at": string(),
                            "revision": string(),
                            "tags": array_of(string(), "The note's tags."),
                            "pinned": boolean(),
                            "markdown": string(),
                            "truncated": boolean(),
                        }),
                        &[
                            "id",
                            "title",
                            "type",
                            "created_at",
                            "updated_at",
                            "revision",
                            "markdown",
                            "truncated",
                        ],
                    ),
                    "The notes read, in the order asked.",
                ),
                "missing": array_of(string(), "Ids that no note has."),
                "left_out": array_of(string(), "Ids not read, as the answer is full."),
                "repeated": array_of(string(), "Ids asked for more than once."),
            }),
            &["notes", "missing", "left_out", "repeated"],
        ),
        "replace_in_note" => object(
            json!({
                "id": string(),
                "status": changed(),
                "revision": string(),
                "replaced": integer(),
                "blocks": integer(),
            }),
            &["id", "status", "revision", "replaced"],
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
