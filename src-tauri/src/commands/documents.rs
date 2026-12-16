use crate::db::AppState;
use crate::indexer;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Document {
    pub id: String,
    pub doc_type: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub title_updated_at: i64,
    pub is_deleted: bool,
    pub deleted_at: Option<i64>,
    pub lifecycle_updated_at: i64,
    /// Whether the user pinned it to the sidebar (ADR 0027).
    pub pinned: bool,
    /// When `pinned` was last set, on this device or another. None for a
    /// document nobody has ever pinned.
    pub pinned_updated_at: Option<i64>,
    /// Where it sits among the pinned notes (ADR 0039). None until it is
    /// placed by hand. Part of the pin, under the same stamp.
    pub pin_position: Option<String>,
}

// Column list backing `row_to_document`; keep the two in lockstep.
//
// Deliberately without `crdt_state` and `content_hash`. Both are blobs, both
// serialise to IPC as a JSON array of numbers at roughly 3.6 bytes per byte,
// and neither has a reader: the editor gets its state from `get_yjs_state`
// (base64, and registered as the open copy in the same step) and the sync
// manifest carries its own base64 hash on `DocSyncEntry`. Sending them here
// meant every click in the sidebar shipped several times the document's size
// for nothing.
const DOCUMENT_COLUMNS: &str = "id, type, title, created_at, updated_at, \
     COALESCE(title_updated_at, updated_at), is_deleted, deleted_at, \
     COALESCE(lifecycle_updated_at, deleted_at, title_updated_at, updated_at, created_at), \
     pinned, pinned_updated_at, pin_position";

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocumentSummary {
    pub id: String,
    pub doc_type: String,
    pub title: String,
    pub todo_count: i32,
    pub completed_todo_count: i32,
    pub created_at: i64,
    pub updated_at: i64,
    pub has_content: bool,
    pub pinned: bool,
    pub pin_position: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IndexData {
    pub documents: Vec<DocumentSummary>,
}

pub fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn format_journal_date(date_str: &str) -> Option<String> {
    let parts: Vec<&str> = date_str.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year: u32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let day: u32 = parts[2].parse().ok()?;

    let month_names = [
        "", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month_name = month_names.get(month as usize)?;

    Some(format!("{} {} {}", day, month_name, year))
}

pub fn get_today_date() -> String {
    let now = chrono::Local::now();
    now.format("%Y-%m-%d").to_string()
}

// Every query read through this selects the same ten columns, ending
// `{HAS_CONTENT} as has_content, d.pinned, d.pin_position`; keep them in
// lockstep.
fn row_to_document_summary(row: &rusqlite::Row) -> rusqlite::Result<DocumentSummary> {
    let has_content_int: i32 = row.get(7)?;
    let pinned_int: i64 = row.get(8)?;
    Ok(DocumentSummary {
        id: row.get(0)?,
        doc_type: row.get(1)?,
        title: row.get(2)?,
        todo_count: row.get(3)?,
        completed_todo_count: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        has_content: has_content_int != 0,
        pinned: pinned_int != 0,
        pin_position: row.get(9)?,
    })
}

fn row_to_document(row: &rusqlite::Row) -> rusqlite::Result<Document> {
    let is_deleted_int: i64 = row.get(6)?;
    let pinned_int: i64 = row.get(9)?;
    Ok(Document {
        id: row.get(0)?,
        doc_type: row.get(1)?,
        title: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        title_updated_at: row.get(5)?,
        is_deleted: is_deleted_int != 0,
        deleted_at: row.get(7)?,
        lifecycle_updated_at: row.get(8)?,
        pinned: pinned_int != 0,
        pinned_updated_at: row.get(10)?,
        pin_position: row.get(11)?,
    })
}

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

// An empty Yjs document still encodes to two bytes, so "has content" is a
// length test rather than a null test. Mirrors EMPTY_UPDATE_LEN on the
// frontend, which is the same constant the save path checks before writing.
const HAS_CONTENT: &str = "CASE WHEN length(d.crdt_state) > 2 THEN 1 ELSE 0 END";

pub(crate) fn query_all_documents(db: &rusqlite::Connection) -> Result<IndexData, String> {
    // No content filter. Requiring content to appear in the list meant a note
    // created with a title but never typed in vanished on the next launch:
    // still in the database, but unreachable, so it could not be opened,
    // renamed or deleted. `has_content` is reported so the calendar can mark
    // which days have an entry; it is not a reason to hide a row.
    let sql = format!(
        "SELECT d.id, d.type, d.title, COALESCE(i.todo_count, 0), COALESCE(i.completed_todo_count, 0), d.created_at, d.updated_at,
                {HAS_CONTENT} as has_content, d.pinned, d.pin_position
         FROM documents d
         LEFT JOIN document_index i ON d.id = i.document_id
         WHERE d.is_deleted = 0
         ORDER BY d.created_at DESC"
    );
    let mut stmt = db.prepare(&sql).map_err(|e| e.to_string())?;
    let documents: Vec<DocumentSummary> = stmt
        .query_map([], row_to_document_summary)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();
    Ok(IndexData { documents })
}

#[tauri::command]
pub fn get_all_documents(state: tauri::State<'_, AppState>) -> Result<IndexData, String> {
    let db = state.db.lock();
    query_all_documents(&db)
}

#[tauri::command]
pub fn get_document(state: tauri::State<'_, AppState>, doc_id: String) -> Result<Document, String> {
    let db = state.db.lock();
    db.query_row(
        &format!("SELECT {DOCUMENT_COLUMNS} FROM documents WHERE id = ? AND is_deleted = 0"),
        params![doc_id],
        row_to_document,
    )
    .map_err(|e| e.to_string())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocSyncEntry {
    pub id: String,
    pub doc_type: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub title_updated_at: i64,
    pub is_deleted: bool,
    pub deleted_at: Option<i64>,
    pub lifecycle_updated_at: i64,
    /// Last-writer-wins on `pinned_updated_at`, like the title (ADR 0027).
    pub pinned: bool,
    pub pinned_updated_at: Option<i64>,
    /// Part of the pin, under the same stamp (ADR 0039).
    pub pin_position: Option<String>,
    /// base64 of the content hash, matching how it crosses IPC elsewhere.
    pub content_hash: Option<String>,
}

// The full document manifest a paired device sends on connect so the peer can
// reconcile its entire document set: every row including tombstones, each with a
// `content_hash` (change detector) and `title_updated_at` (last-writer-wins on
// rename). Unlike get_all_documents this is not scoped to the sidebar and does
// not filter out content-less or deleted rows.
// See docs/decisions/0003-full-document-set-sync.md.
//
// A live document with no content reports the empty document's hash rather
// than none (ADR 0033, decision 4). None means "unknown, exchange", so every
// empty journal used to be exchanged again on every connection.
pub fn query_sync_state(db: &Connection) -> Result<Vec<DocSyncEntry>, String> {
    sync_entries(db, None)
}

/// One document's manifest entry, for telling peers about it.
pub fn sync_entry(db: &Connection, doc_id: &str) -> Result<Option<DocSyncEntry>, String> {
    Ok(sync_entries(db, Some(doc_id))?.into_iter().next())
}

fn sync_entries(db: &Connection, only: Option<&str>) -> Result<Vec<DocSyncEntry>, String> {
    let empty_hash = crate::crdt::encode_hash(&crate::crdt::empty_hash());
    let mut stmt = db
        .prepare(
            "SELECT id, type, title, created_at, updated_at, \
                    COALESCE(title_updated_at, updated_at), is_deleted, deleted_at, \
                    COALESCE(lifecycle_updated_at, deleted_at, title_updated_at, updated_at, created_at), \
                    content_hash, pinned, pinned_updated_at, \
                    crdt_state IS NULL OR length(crdt_state) <= 2, pin_position \
             FROM documents WHERE ?1 IS NULL OR id = ?1",
        )
        .map_err(|e| e.to_string())?;

    let entries: Vec<DocSyncEntry> = stmt
        .query_map(params![only], |row| {
            let is_deleted_int: i64 = row.get(6)?;
            let pinned_int: i64 = row.get(10)?;
            let no_content: bool = row.get(12)?;
            let content_hash = match row.get::<_, Option<Vec<u8>>>(9)? {
                Some(hash) => Some(BASE64.encode(hash)),
                None if no_content && is_deleted_int == 0 => Some(empty_hash.clone()),
                None => None,
            };
            Ok(DocSyncEntry {
                id: row.get(0)?,
                doc_type: row.get(1)?,
                title: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
                title_updated_at: row.get(5)?,
                is_deleted: is_deleted_int != 0,
                deleted_at: row.get(7)?,
                lifecycle_updated_at: row.get(8)?,
                pinned: pinned_int != 0,
                pinned_updated_at: row.get(11)?,
                pin_position: row.get(13)?,
                content_hash,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(entries)
}

#[tauri::command]
pub fn list_document_sync_state(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DocSyncEntry>, String> {
    let db = state.db.lock();
    query_sync_state(&db)
}

/// Tell connected devices about documents made quietly: imported notes,
/// once their content is saved, so a peer that pulls one finds it there
/// (ADR 0029).
#[tauri::command]
pub fn announce_documents(state: tauri::State<'_, AppState>, ids: Vec<String>) {
    let db = state.db.lock();
    for id in &ids {
        crate::sync::announce_created(&state.app_handle, &db, id);
    }
}

// One document as a peer advertised it. Mirrors the frontend `ManifestEntry`;
// grouped into a struct rather than passed as eight positional arguments.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnsureDocumentRequest {
    pub doc_id: String,
    pub doc_type: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub title_updated_at: Option<i64>,
    pub lifecycle_updated_at: Option<i64>,
    /// Only meaningful for a tombstone. Defaulted because `ensure_document`
    /// has no use for it and does not send it.
    #[serde(default)]
    pub deleted_at: Option<i64>,
    /// The peer's pin, taken only when the row is new. Once this device holds
    /// the document, `apply_remote_pin` decides, as `apply_remote_rename`
    /// decides the title. Defaulted, because a peer on a build from before
    /// pins sends neither.
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub pinned_updated_at: Option<i64>,
    #[serde(default)]
    pub pin_position: Option<String>,
}

/// Record a peer's tombstone for a document we have never seen. Returns
/// whether a row was inserted.
///
/// `DO NOTHING` on conflict: a document we already know about is
/// `apply_tombstone_if_newer`'s business, and that has the last-writer-wins
/// check this deliberately does not need.
///
/// No search or index row is written. A tombstone is not a document the user
/// can find; it exists only to be carried in the manifest.
pub fn insert_tombstone(db: &Connection, entry: &EnsureDocumentRequest) -> Result<bool, String> {
    let title_updated_at = entry.title_updated_at.unwrap_or(entry.updated_at);
    let lifecycle_updated_at = entry.lifecycle_updated_at.unwrap_or(entry.created_at);
    let deleted_at = entry.deleted_at.unwrap_or(lifecycle_updated_at);
    let inserted = db
        .execute(
            "INSERT INTO documents
                 (id, type, title, created_at, updated_at, title_updated_at,
                  is_deleted, deleted_at, lifecycle_updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)
             ON CONFLICT(id) DO NOTHING",
            params![
                &entry.doc_id,
                &entry.doc_type,
                &entry.title,
                entry.created_at,
                entry.updated_at,
                title_updated_at,
                deleted_at,
                lifecycle_updated_at
            ],
        )
        .map_err(|e| e.to_string())?;
    Ok(inserted > 0)
}

/// Materialise a peer's tombstone for a document this device has never held.
///
/// Dropping it, which is what used to happen, is what stopped a delete
/// propagating past the first device that never had the document: nothing to
/// mark, so nothing to advertise onward, and a third device that still holds
/// the document hands it straight back on the next exchange. With three
/// devices the deletion flaps until all of them have met since it happened,
/// and if the deleting device is lost it never settles at all.
#[tauri::command]
pub fn ensure_tombstone(
    state: tauri::State<'_, AppState>,
    entry: EnsureDocumentRequest,
) -> Result<(), String> {
    let db = state.db.lock();
    insert_tombstone(&db, &entry)?;
    Ok(())
}

// Idempotently materializes a document row learned about from a peer (via
// list_document_metadata or a live doc-created broadcast) so that a subsequent
// save_yjs_update for this doc_id has a row to attach content to. Never
// overwrites an existing row - if we already know this document, whatever we
// have locally wins over the peer's metadata snapshot.
#[tauri::command]
pub fn ensure_document(
    state: tauri::State<'_, AppState>,
    entry: EnsureDocumentRequest,
) -> Result<Document, String> {
    {
        let db = state.db.lock();
        ensure_row(&db, &entry)?;
        crate::sync::announce_created(&state.app_handle, &db, &entry.doc_id);
    }
    get_document(state, entry.doc_id)
}

/// `ensure_document`'s write, taking `&Connection` so a test runs the real
/// SQL. A live document has no delete stamp, so `deleted_at` is not read;
/// `ensure_tombstone` owns that.
pub fn ensure_row(db: &Connection, entry: &EnsureDocumentRequest) -> Result<(), String> {
    let title_updated_at = entry.title_updated_at.unwrap_or(entry.updated_at);
    let lifecycle_updated_at = entry.lifecycle_updated_at.unwrap_or(entry.created_at);
    // Insert what we do not have, and clear a local tombstone only when the
    // peer's lifecycle stamp is newer than ours. Title, pin and created_at are
    // never overwritten here: apply_remote_rename owns the title,
    // apply_remote_pin the pin, and the local row is authoritative for its
    // own creation time.
    db.execute(
        "INSERT INTO documents
             (id, type, title, created_at, updated_at, title_updated_at,
              is_deleted, deleted_at, lifecycle_updated_at,
              pinned, pinned_updated_at, pin_position)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, NULL, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
             is_deleted           = 0,
             deleted_at           = NULL,
             lifecycle_updated_at = excluded.lifecycle_updated_at
         WHERE documents.is_deleted = 1
           AND (documents.lifecycle_updated_at IS NULL
                OR documents.lifecycle_updated_at < excluded.lifecycle_updated_at)",
        params![
            &entry.doc_id,
            &entry.doc_type,
            &entry.title,
            entry.created_at,
            entry.updated_at,
            title_updated_at,
            lifecycle_updated_at,
            entry.pinned,
            entry.pinned_updated_at,
            entry.pin_position
        ],
    )
    .map_err(|e| e.to_string())?;
    indexer::update_document_title(db, &entry.doc_id, &entry.title)
}

// Applies a peer's rename, last-writer-wins on `title_updated_at`: an older or
// equal stamp is ignored so the two devices converge on the same title without a
// central clock. Returns true if the local row changed.
#[tauri::command]
pub fn apply_remote_rename(
    state: tauri::State<'_, AppState>,
    doc_id: String,
    title: String,
    title_updated_at: i64,
) -> Result<bool, String> {
    let db = state.db.lock();
    let changed = apply_rename_if_newer(&db, &doc_id, &title, title_updated_at)?;
    if changed {
        crate::sync::announce(
            &state.app_handle,
            crate::sync::protocol::Message::DocRenamed {
                id: doc_id,
                title,
                title_updated_at,
            },
        );
    }
    Ok(changed)
}

/// Last-writer-wins on `title_updated_at` (ADR 0003, decision 4). True when
/// the title changed.
pub fn apply_rename_if_newer(
    db: &Connection,
    doc_id: &str,
    title: &str,
    title_updated_at: i64,
) -> Result<bool, String> {
    let changed = db
        .execute(
            "UPDATE documents SET title = ?1, title_updated_at = ?2 \
             WHERE id = ?3 AND (title_updated_at IS NULL OR title_updated_at < ?2)",
            params![title, title_updated_at, doc_id],
        )
        .map_err(|e| e.to_string())?;
    if changed > 0 {
        indexer::update_document_title(db, doc_id, title)?;
    }
    Ok(changed > 0)
}

/// Apply a peer's pin, last-writer-wins on `pinned_updated_at`, the way
/// `apply_remote_rename` applies a title. Returns whether the row changed.
///
/// A tie goes to pinned. Two devices hold different pins at one stamp only by
/// setting them independently, and with no rule for a tie each would keep its
/// own for good. The reconciler breaks it the same way
/// (src/lib/sync/reconcile.ts), so a manifest exchange and a live message
/// cannot settle on different answers.
///
/// Two pins at one stamp then go to the later position, and any position beats
/// none (ADR 0039). A peer on a build from before positions takes the stamp of
/// a move without its position, so it reads as "none" here, and must not undo
/// the move when it comes back.
pub fn apply_pin_if_newer(
    db: &Connection,
    doc_id: &str,
    pinned: bool,
    pin_position: Option<&str>,
    pinned_updated_at: i64,
) -> Result<bool, String> {
    let changed = db
        .execute(
            "UPDATE documents SET pinned = ?1, pinned_updated_at = ?2, pin_position = ?4
              WHERE id = ?3
                AND (COALESCE(pinned_updated_at, 0) < ?2
                     OR (COALESCE(pinned_updated_at, 0) = ?2
                         AND (pinned < ?1
                              OR (pinned = ?1
                                  AND COALESCE(pin_position, '') < COALESCE(?4, '')))))",
            params![pinned, pinned_updated_at, doc_id, pin_position],
        )
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

#[tauri::command]
pub fn apply_remote_pin(
    state: tauri::State<'_, AppState>,
    doc_id: String,
    pinned: bool,
    pin_position: Option<String>,
    pinned_updated_at: i64,
) -> Result<bool, String> {
    let db = state.db.lock();
    let changed = apply_pin_if_newer(
        &db,
        &doc_id,
        pinned,
        pin_position.as_deref(),
        pinned_updated_at,
    )?;
    if changed {
        crate::sync::announce(
            &state.app_handle,
            crate::sync::protocol::Message::DocPinned {
                id: doc_id,
                pinned,
                pinned_updated_at,
                pin_position,
            },
        );
    }
    Ok(changed)
}

// Applies a peer's deletion as a tombstone (the row is kept so the delete keeps
// propagating), dropping the content with it. Idempotent. Returns true if the
// local row changed, i.e. the peer's tombstone was the later observation. A
// losing tombstone leaves the document, and its content, alone.
#[tauri::command]
pub fn apply_remote_delete(
    state: tauri::State<'_, AppState>,
    doc_id: String,
    deleted_at: i64,
) -> Result<bool, String> {
    let db = state.db.lock();
    let applied = apply_tombstone_if_newer(&db, &doc_id, deleted_at)?;
    if applied {
        crate::sync::announce(
            &state.app_handle,
            crate::sync::protocol::Message::DocDeleted {
                id: doc_id,
                deleted_at,
            },
        );
    }
    Ok(applied)
}

/// Write a new document's row, or revive the tombstone holding its id.
/// Takes `&Connection` rather than `State` so a test runs the real SQL.
///
/// A revival leaves the row's pin as it was: whether a document is pinned is
/// `set_pinned`'s business once the row exists, the way the title is
/// `update_document`'s.
pub fn insert_document(
    db: &Connection,
    doc_id: &str,
    doc_type: &str,
    title: &str,
    pinned: bool,
    now: i64,
) -> Result<(), String> {
    db.execute(
        "INSERT INTO documents
             (id, type, title, created_at, updated_at, title_updated_at,
              is_deleted, deleted_at, lifecycle_updated_at,
              pinned, pinned_updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4, ?4, 0, NULL, ?4, ?5, CASE WHEN ?5 THEN ?4 END)
         ON CONFLICT(id) DO UPDATE SET
             is_deleted           = 0,
             deleted_at           = NULL,
             updated_at           = excluded.updated_at,
             lifecycle_updated_at = excluded.lifecycle_updated_at",
        params![doc_id, doc_type, title, now, pinned],
    )
    .map_err(|e| e.to_string())?;
    indexer::update_document_title(db, doc_id, title)
}

/// `pinned` puts a new note straight into the sidebar's pinned list, which is
/// what starting one from that list asks for. Absent means unpinned, so a
/// caller with no opinion, such as the calendar making a journal, need not
/// say so.
///
/// `id` is for a note whose id has to be known before the note exists: an
/// import, where one file links to another and each link is written before
/// the note it points at (ADR 0029). Absent, a new one is made.
#[tauri::command]
pub fn create_document(
    state: tauri::State<'_, AppState>,
    doc_type: String,
    title: String,
    pinned: Option<bool>,
    id: Option<String>,
    // Made without telling peers: an imported note is announced once its
    // content is saved, with the rest of its batch (ADR 0029).
    quiet: Option<bool>,
) -> Result<Document, String> {
    let now = current_timestamp();
    let doc_id = {
        let db = state.db.lock();
        // Journal ids are derived from the date so two devices creating the
        // same day's entry converge on one row. That also means a deleted
        // journal's tombstone still holds the id, so a plain INSERT would fail
        // the primary key. Revive it instead.
        let doc_id = match (doc_type.as_str(), id) {
            ("journal", Some(_)) => return Err("a journal's id comes from its date".to_string()),
            ("journal", None) => format_journal_date(&title).unwrap_or_else(|| title.clone()),
            (_, Some(id)) => unused_note_id(&db, &id)?,
            (_, None) => uuid_v4(),
        };
        insert_document(
            &db,
            &doc_id,
            &doc_type,
            &title,
            pinned.unwrap_or(false),
            now,
        )?;
        if !quiet.unwrap_or(false) {
            crate::sync::announce_created(&state.app_handle, &db, &doc_id);
        }
        doc_id
    };

    get_document(state, doc_id)
}

/// A note id chosen by the caller, in the one spelling ids have, when no row
/// holds it.
///
/// It has to be a UUID, as every note's is, and one no document has ever had,
/// live or deleted: `insert_document` revives a tombstone that holds its id,
/// and a chosen id must never bring back, or write over, a note it did not
/// make. Checked under the same lock as the insert that follows.
pub fn unused_note_id(db: &Connection, id: &str) -> Result<String, String> {
    let id = uuid::Uuid::parse_str(id)
        .map_err(|_| format!("{id:?} is not a note id"))?
        .hyphenated()
        .to_string();
    let taken: bool = db
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM documents WHERE id = ?1)",
            params![&id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if taken {
        return Err(format!("a document already has the id {id}"));
    }
    Ok(id)
}

#[tauri::command]
pub fn update_document(
    state: tauri::State<'_, AppState>,
    doc_id: String,
    title: String,
) -> Result<Document, String> {
    let now = current_timestamp();
    {
        let db = state.db.lock();
        db.execute(
            "UPDATE documents SET title = ?, updated_at = ?, title_updated_at = ? WHERE id = ? AND is_deleted = 0",
            params![&title, now, now, &doc_id],
        )
        .map_err(|e| e.to_string())?;
    }

    {
        let db = state.db.lock();
        indexer::update_document_title(&db, &doc_id, &title)?;
    }
    crate::sync::announce(
        &state.app_handle,
        crate::sync::protocol::Message::DocRenamed {
            id: doc_id.clone(),
            title,
            title_updated_at: now,
        },
    );

    get_document(state, doc_id)
}

// Deleting is a tombstone plus the loss of the content.
//
// Both delete paths used to leave `crdt_state` in place, and it is the only
// column anything reads content from: `delete_document_data` clears the update
// log, which nothing loads. So a revived document came back with everything
// still in it. ADR 0003 decision 5 and ADR 0008 both say the history is
// dropped; the code was what disagreed, and the visible consequence was that
// deleting today's journal did not clear it, since the next launch revives it.
//
// Clearing `content_hash` with it keeps the manifest honest: a tombstone with a
// stale hash would advertise content this device no longer has.
const TOMBSTONE_SET: &str = "is_deleted = 1, deleted_at = ?1, lifecycle_updated_at = ?1, \
     crdt_state = NULL, content_hash = NULL";

/// Tombstone a document locally. Takes `&Connection` rather than `State` so the
/// behaviour can be tested rather than mirrored by a copy of the SQL.
pub fn tombstone_document(db: &Connection, doc_id: &str, now: i64) -> Result<(), String> {
    db.execute(
        &format!("UPDATE documents SET {TOMBSTONE_SET} WHERE id = ?2"),
        params![now, doc_id],
    )
    .map_err(|e| e.to_string())?;
    indexer::clear_document_index(db, doc_id)
}

/// Apply a peer's tombstone, last-writer-wins on the lifecycle stamp. Returns
/// whether it applied: a stale tombstone must not undo a later revival, and
/// must not take the revived content with it.
pub fn apply_tombstone_if_newer(
    db: &Connection,
    doc_id: &str,
    deleted_at: i64,
) -> Result<bool, String> {
    let applied = db
        .execute(
            &format!(
                "UPDATE documents SET {TOMBSTONE_SET}
                  WHERE id = ?2
                    AND (lifecycle_updated_at IS NULL OR lifecycle_updated_at < ?1)"
            ),
            params![deleted_at, doc_id],
        )
        .map_err(|e| e.to_string())?;
    if applied > 0 {
        indexer::clear_document_index(db, doc_id)?;
    }
    Ok(applied > 0)
}

/// Returns the timestamp written, so the broadcast to peers carries the same
/// stamp the row does. Inventing a second one with `Date.now()` on the way out
/// made every peer record a delete marginally later than ours, which the next
/// manifest exchange then applied back to us as if it were news.
#[tauri::command]
pub fn delete_document(state: tauri::State<'_, AppState>, doc_id: String) -> Result<i64, String> {
    let now = current_timestamp();
    {
        let db = state.db.lock();
        tombstone_document(&db, &doc_id, now)?;
    }
    crate::sync::announce(
        &state.app_handle,
        crate::sync::protocol::Message::DocDeleted {
            id: doc_id,
            deleted_at: now,
        },
    );
    Ok(now)
}

/// Pin a live document to the sidebar, or unpin it. Returns the stamp
/// written, so the broadcast to peers carries the same stamp the row does,
/// for the reason `delete_document` returns one.
///
/// The stamp is never earlier than one past the stamp the row already holds.
/// That one may have come from a peer whose clock runs ahead of this device's,
/// and a pin stamped by this clock alone would lose to it: the user's newest
/// choice undone by the next exchange (ADR 0027).
///
/// The position goes either way. A note unpinned has no place in the list, and
/// one pinned again starts at the top like any new pin (ADR 0039).
pub fn set_pinned(db: &Connection, doc_id: &str, pinned: bool, now: i64) -> Result<i64, String> {
    db.query_row(
        "UPDATE documents
            SET pinned            = ?1,
                pin_position      = NULL,
                pinned_updated_at = MAX(?2, COALESCE(pinned_updated_at, 0) + 1)
          WHERE id = ?3 AND is_deleted = 0
      RETURNING pinned_updated_at",
        params![pinned, now, doc_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "this note no longer exists".to_string())
}

#[tauri::command]
pub fn set_document_pinned(
    state: tauri::State<'_, AppState>,
    doc_id: String,
    pinned: bool,
) -> Result<i64, String> {
    let now = current_timestamp();
    let db = state.db.lock();
    let stamp = set_pinned(&db, &doc_id, pinned, now)?;
    crate::sync::announce(
        &state.app_handle,
        crate::sync::protocol::Message::DocPinned {
            id: doc_id,
            pinned,
            pinned_updated_at: stamp,
            pin_position: None,
        },
    );
    Ok(stamp)
}

/// One pinned note's new place in the list.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinMove {
    pub doc_id: String,
    pub position: String,
}

/// Put pinned notes where a move left them, all or none, and say what was
/// written: each note with the stamp its row now holds.
///
/// A position is part of the pin, so it is stamped as `set_pinned` stamps one
/// and travels under the same stamp (ADR 0039). The frontend works positions
/// out, since it holds the list. A note that stopped being pinned while it was
/// being dragged is left out rather than given a position it has no use for.
pub fn write_pin_positions(
    db: &Connection,
    moves: &[PinMove],
    now: i64,
) -> Result<Vec<(PinMove, i64)>, String> {
    let tx = db.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut written = Vec::with_capacity(moves.len());
    for pin_move in moves {
        let stamp: Option<i64> = tx
            .query_row(
                "UPDATE documents
                    SET pin_position      = ?1,
                        pinned_updated_at = MAX(?2, COALESCE(pinned_updated_at, 0) + 1)
                  WHERE id = ?3 AND is_deleted = 0 AND pinned = 1
              RETURNING pinned_updated_at",
                params![pin_move.position, now, pin_move.doc_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(stamp) = stamp {
            written.push((pin_move.clone(), stamp));
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(written)
}

#[tauri::command]
pub fn set_pin_positions(
    state: tauri::State<'_, AppState>,
    moves: Vec<PinMove>,
) -> Result<(), String> {
    let now = current_timestamp();
    let db = state.db.lock();
    for (pin_move, stamp) in write_pin_positions(&db, &moves, now)? {
        crate::sync::announce(
            &state.app_handle,
            crate::sync::protocol::Message::DocPinned {
                id: pin_move.doc_id,
                pinned: true,
                pinned_updated_at: stamp,
                pin_position: Some(pin_move.position),
            },
        );
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SearchHit {
    pub id: String,
    pub doc_type: String,
    pub title: String,
    /// The title again, with the words the query matched wrapped in the same
    /// markers as `snippet`. Exactly `title` when none of its words matched.
    pub marked_title: String,
    /// A fragment of the body around the match, with the matched terms
    /// wrapped in the control characters the frontend splits on. When only
    /// the title matched, the start of the body, with nothing marked; empty
    /// when there is no body.
    pub snippet: String,
    /// When the words were found in an email the document holds rather than
    /// in the document itself: that email's subject, empty for one with
    /// none. `snippet` is then from the email.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_email: Option<String>,
    /// For the MCP server. The page's search does not show it.
    #[serde(skip)]
    pub updated_at: i64,
}

/// How many hits a search returns when the caller does not say.
const DEFAULT_SEARCH_LIMIT: usize = 50;

/// The most hits one search returns, whatever the caller asks for. Every hit
/// carries a snippet across IPC, and nobody reads past a few hundred of them:
/// a query that finds more wants another word, not a longer list.
const MAX_SEARCH_LIMIT: usize = 500;

/// Full-text search over titles and bodies.
///
/// Previously a `LIKE '%q%'` over titles alone, which could not find anything
/// the user had actually written. Bodies are indexed at save time (see
/// `indexer`), because document content lives in the CRDT and is not otherwise
/// queryable.
///
/// `doc_type` narrows it to notes or to journals, and `None` searches both.
/// Narrowed in SQL rather than by the caller, because the caller only sees
/// the best `limit` hits: filtered afterwards, a query whose best hits were
/// all notes would find no journal at all, however many matched.
pub fn run_search(
    db: &Connection,
    query: &str,
    doc_type: Option<&str>,
    limit: usize,
) -> Result<Vec<SearchHit>, String> {
    check_kind(doc_type)?;
    let Some(match_query) = indexer::to_fts_query(query) else {
        return Ok(Vec::new());
    };
    search_index(db, &match_query, doc_type, None, (None, None), limit)
}

fn check_kind(doc_type: Option<&str>) -> Result<(), String> {
    match doc_type {
        Some(kind) if kind != "note" && kind != "journal" => {
            Err(format!("{kind:?} is not a kind of document"))
        }
        _ => Ok(()),
    }
}

/// Which words of a query the hits of `run_agent_search` have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matched {
    All,
    Any,
}

/// The search for an MCP client: words in double quotes are a phrase, and a
/// query of two or more terms that no document answers in full is searched
/// again for any of them. An assistant sends a sentence, and one word the
/// note lacks should not hide it. `tag` is a normalized tag name that a hit,
/// or the note holding a hit's email, must carry. `updated` is the earliest
/// and latest `updated_at` a hit may have, in milliseconds, both inclusive.
/// They narrow every search, the one for any word too, so a fallback never
/// brings in a note outside the dates.
pub fn run_agent_search(
    db: &Connection,
    query: &str,
    doc_type: Option<&str>,
    tag: Option<&str>,
    updated: (Option<i64>, Option<i64>),
    limit: usize,
) -> Result<(Vec<SearchHit>, Matched), String> {
    check_kind(doc_type)?;
    let Some(all) = indexer::to_agent_fts_query(query, false) else {
        return Ok((Vec::new(), Matched::All));
    };
    let hits = search_index(db, &all.match_query, doc_type, tag, updated, limit)?;
    if !hits.is_empty() || all.terms < 2 {
        return Ok((hits, Matched::All));
    }
    let Some(any) = indexer::to_agent_fts_query(query, true) else {
        return Ok((hits, Matched::All));
    };
    let hits = search_index(db, &any.match_query, doc_type, tag, updated, limit)?;
    Ok((hits, Matched::Any))
}

fn search_index(
    db: &Connection,
    match_query: &str,
    doc_type: Option<&str>,
    tag: Option<&str>,
    updated: (Option<i64>, Option<i64>),
    limit: usize,
) -> Result<Vec<SearchHit>, String> {
    // The match markers are ASCII start-of-text and end-of-text. A note cannot
    // contain them by any ordinary means, so they cannot be confused with the
    // text itself, and the frontend splits on them to render the highlight as
    // an element. The previous `[` and `]` were rendered verbatim, so every
    // result showed literal brackets and no highlight.
    // Kept in step with src/lib/search/snippet.ts.
    //
    // The title is marked from the search row's copy of it, which the indexer
    // keeps in step with the document's. Should the two ever disagree, the
    // document's own title is shown unmarked: a hit must never read as a
    // title the document does not have.
    //
    // Ranked by BM25 with a word in the title worth ten in the body: a note
    // named for what was searched is the likelier answer than one that
    // mentions it, and weighted alike a short body outranks a title. The
    // first weight is the unindexed id column's, which has nothing to score.
    let mut stmt = db
        .prepare(
            "SELECT d.id, d.type, d.title,
                    CASE WHEN document_search.title = d.title
                         THEN highlight(document_search, 1, char(2), char(3))
                         ELSE d.title
                    END AS marked_title,
                    snippet(document_search, 2, char(2), char(3), '…', 16) AS snippet,
                    d.updated_at
               FROM document_search
               JOIN documents d ON d.id = document_search.document_id
              WHERE document_search MATCH ?1
                AND d.is_deleted = 0
                AND (?2 IS NULL OR d.type = ?2)
                AND (?4 IS NULL OR EXISTS (
                        SELECT 1 FROM document_tags t
                         WHERE t.document_id = d.id AND t.name = ?4))
                AND (?5 IS NULL OR d.updated_at >= ?5)
                AND (?6 IS NULL OR d.updated_at <= ?6)
              ORDER BY bm25(document_search, 0.0, 10.0, 1.0)
              LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;

    let results: Vec<SearchHit> = stmt
        .query_map(
            params![
                match_query,
                doc_type,
                limit as i64,
                tag,
                updated.0,
                updated.1
            ],
            |row| {
                let title: String = row.get(2)?;
                Ok(SearchHit {
                    id: row.get(0)?,
                    doc_type: row.get(1)?,
                    marked_title: row
                        .get::<_, Option<String>>(3)?
                        .unwrap_or_else(|| title.clone()),
                    title,
                    snippet: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    in_email: None,
                    updated_at: row.get(5)?,
                })
            },
        )
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut results = results;
    if results.len() < limit {
        let more = email_hits(db, match_query, doc_type, tag, updated, limit)?;
        for hit in more {
            if results.len() >= limit {
                break;
            }
            if !results.iter().any(|found| found.id == hit.id) {
                results.push(hit);
            }
        }
    }
    Ok(results)
}

/// Documents found by what an email they hold says, best first.
///
/// After every document found by its own words, whatever their ranks: a note
/// that says what was searched for is the likelier answer than one holding an
/// email that does, and a long newsletter would otherwise crowd notes out.
/// Through `document_attachments`, so a note is found by an email only while
/// it still holds it, and a deleted note not at all.
fn email_hits(
    db: &Connection,
    match_query: &str,
    doc_type: Option<&str>,
    tag: Option<&str>,
    updated: (Option<i64>, Option<i64>),
    limit: usize,
) -> Result<Vec<SearchHit>, String> {
    let mut stmt = db
        .prepare(
            "SELECT d.id, d.type, d.title, email_search.subject,
                    snippet(email_search, 2, char(2), char(3), '…', 16) AS snippet,
                    d.updated_at
               FROM email_search
               JOIN document_attachments r ON r.hash = email_search.hash
               JOIN documents d ON d.id = r.document_id
              WHERE email_search MATCH ?1
                AND d.is_deleted = 0
                AND (?2 IS NULL OR d.type = ?2)
                AND (?4 IS NULL OR EXISTS (
                        SELECT 1 FROM document_tags t
                         WHERE t.document_id = d.id AND t.name = ?4))
                AND (?5 IS NULL OR d.updated_at >= ?5)
                AND (?6 IS NULL OR d.updated_at <= ?6)
              ORDER BY bm25(email_search)
              LIMIT ?3",
        )
        .map_err(|e| e.to_string())?;
    let mut hits: Vec<SearchHit> = Vec::new();
    let rows = stmt
        .query_map(
            params![
                match_query,
                doc_type,
                limit as i64,
                tag,
                updated.0,
                updated.1
            ],
            |row| {
                let title: String = row.get(2)?;
                Ok(SearchHit {
                    id: row.get(0)?,
                    doc_type: row.get(1)?,
                    marked_title: title.clone(),
                    title,
                    snippet: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    in_email: Some(row.get::<_, Option<String>>(3)?.unwrap_or_default()),
                    updated_at: row.get(5)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;
    // A note holding two emails that match is one hit, by the better.
    for hit in rows.filter_map(|r| r.ok()) {
        if !hits.iter().any(|found| found.id == hit.id) {
            hits.push(hit);
        }
    }
    Ok(hits)
}

/// `doc_type` is `"note"` or `"journal"`, or absent for both. `limit` is how
/// many hits to return, best first. A caller that asks for one more than it
/// shows learns whether there are more than it is showing.
#[tauri::command]
pub fn search_documents(
    state: tauri::State<'_, AppState>,
    query: String,
    doc_type: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    let limit = limit
        .unwrap_or(DEFAULT_SEARCH_LIMIT)
        .clamp(1, MAX_SEARCH_LIMIT);
    let db = state.db.lock();
    run_search(&db, &query, doc_type.as_deref(), limit)
}

/// Documents that link to `doc_id`.
///
/// This used to take a `_target_title` it ignored and return every non-deleted
/// document, which made it look implemented while being a stub. It now reads
/// the edge table the editor maintains on save.
///
/// Split from the command the way `query_all_documents` is, so a test can run
/// the real SQL. Inline in the command it was reachable only from a running
/// app, and it shipped with an unsubstituted `{HAS_CONTENT}` in it that
/// SQLite rejected on every call.
pub(crate) fn query_backlinks(
    db: &rusqlite::Connection,
    doc_id: &str,
) -> Result<Vec<DocumentSummary>, String> {
    let sql = format!(
        "SELECT d.id, d.type, d.title, COALESCE(i.todo_count, 0), COALESCE(i.completed_todo_count, 0), d.created_at, d.updated_at,
                {HAS_CONTENT} as has_content, d.pinned, d.pin_position
           FROM document_links l
           JOIN documents d ON d.id = l.source_id
           LEFT JOIN document_index i ON d.id = i.document_id
          WHERE l.target_id = ?1
            AND d.is_deleted = 0
          ORDER BY d.updated_at DESC"
    );
    let mut stmt = db.prepare(&sql).map_err(|e| e.to_string())?;

    let backlinks: Vec<DocumentSummary> = stmt
        .query_map(params![doc_id], row_to_document_summary)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(backlinks)
}

/// How many characters of a document a preview shows.
const PREVIEW_CHARS: usize = 140;
/// The most documents one call asks about: a screenful of rows.
const MAX_PREVIEW_IDS: usize = 500;

/// A document's opening words, for a row that names it: a journal on the Tags
/// page, a note in the quick switcher.
#[derive(Debug, Serialize)]
pub struct DocumentPreview {
    pub id: String,
    pub preview: String,
}

/// The start of `text`, cut at a word near `max` characters with an ellipsis,
/// or all of it when it is shorter.
fn preview_of(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    let at_word = match cut.rfind(char::is_whitespace) {
        Some(i) if i > max / 2 => &cut[..i],
        _ => cut.as_str(),
    };
    format!("{}…", at_word.trim_end())
}

pub(crate) fn query_previews(
    db: &rusqlite::Connection,
    ids: &[String],
) -> Result<Vec<DocumentPreview>, String> {
    if ids.len() > MAX_PREVIEW_IDS {
        return Err(format!("too many documents to preview: {}", ids.len()));
    }
    let mut stmt = db
        .prepare_cached(
            "SELECT s.document_id, substr(s.body, 1, 600)
               FROM document_search s
               JOIN documents d ON d.id = s.document_id
              WHERE s.document_id = ?1 AND d.is_deleted = 0",
        )
        .map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let row = stmt
            .query_row(params![id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some((id, body)) = row {
            let preview = preview_of(&body, PREVIEW_CHARS);
            if !preview.is_empty() {
                out.push(DocumentPreview { id, preview });
            }
        }
    }
    Ok(out)
}

/// The opening words of each document asked about that has any.
#[tauri::command]
pub fn document_previews(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> Result<Vec<DocumentPreview>, String> {
    let db = state.db.lock();
    query_previews(&db, &ids)
}

#[tauri::command]
pub fn get_backlinks(
    state: tauri::State<'_, AppState>,
    doc_id: String,
) -> Result<Vec<DocumentSummary>, String> {
    let db = state.db.lock();
    query_backlinks(&db, &doc_id)
}

/// One task item, with enough of its document to group and open it.
#[derive(Debug, Serialize)]
pub struct TodoHit {
    pub document_id: String,
    pub document_title: String,
    pub doc_type: String,
    /// Which task item this is within its document, counted depth-first. The
    /// address the index page hands back when the user clicks it.
    pub ordinal: i64,
    pub text: String,
    pub checked: bool,
    pub depth: i64,
}

/// Every todo in every live document, notes and journals alike.
///
/// The title comes from `documents` rather than the copy in `document_index`,
/// so a rename shows up without the document having to be re-indexed.
///
/// The ordering is what the page groups on, and the two kinds of document want
/// different keys. A journal is named for its day, so it belongs in date order:
/// editing last month's entry should not lift it above this morning's. A note
/// has no date, so recency is all there is to go on.
///
/// The id is a tiebreaker rather than decoration. The page groups rows by
/// walking them in order, which needs one document's rows to be contiguous,
/// and two notes saved in the same millisecond would otherwise be free to
/// interleave and appear as four half-groups.
pub fn query_all_todos(db: &Connection) -> Result<Vec<TodoHit>, String> {
    let mut stmt = db
        .prepare(
            "SELECT t.document_id, d.title, d.type, t.ordinal, t.text, t.checked, t.depth
               FROM document_todos t
               JOIN documents d ON d.id = t.document_id
              WHERE d.is_deleted = 0
              ORDER BY d.type ASC,
                       CASE WHEN d.type = 'journal' THEN d.title END DESC,
                       CASE WHEN d.type = 'note' THEN d.updated_at END DESC,
                       d.id ASC,
                       t.ordinal ASC",
        )
        .map_err(|e| e.to_string())?;

    let todos: Vec<TodoHit> = stmt
        .query_map([], |row| {
            let checked: i64 = row.get(5)?;
            Ok(TodoHit {
                document_id: row.get(0)?,
                document_title: row.get(1)?,
                doc_type: row.get(2)?,
                ordinal: row.get(3)?,
                text: row.get(4)?,
                checked: checked != 0,
                depth: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(todos)
}

/// How many open todos a peek names; the rest are counted.
const PEEK_TODOS: usize = 3;

/// What a day holds, for the card shown while hovering it in the calendar.
#[derive(Debug, Serialize)]
pub struct DocumentPeek {
    /// The first few todos still open, in the order they are written.
    pub open_todos: Vec<String>,
    /// Every one still open, including those not named.
    pub open_count: usize,
    pub tags: Vec<String>,
    /// Its opening words, for a day with no todo to show.
    pub preview: Option<String>,
}

pub(crate) fn query_peek(db: &Connection, doc_id: &str) -> Result<DocumentPeek, String> {
    let mut stmt = db
        .prepare_cached(
            "SELECT text FROM document_todos
              WHERE document_id = ?1 AND checked = 0 AND trim(text) <> ''
              ORDER BY ordinal",
        )
        .map_err(|e| e.to_string())?;
    let open: Vec<String> = stmt
        .query_map(params![doc_id], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut stmt = db
        .prepare_cached("SELECT name FROM document_tags WHERE document_id = ?1 ORDER BY name")
        .map_err(|e| e.to_string())?;
    let tags: Vec<String> = stmt
        .query_map(params![doc_id], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let preview = query_previews(db, &[doc_id.to_string()])?
        .into_iter()
        .next()
        .map(|p| p.preview);

    Ok(DocumentPeek {
        open_count: open.len(),
        open_todos: open.into_iter().take(PEEK_TODOS).collect(),
        tags,
        preview,
    })
}

/// What a document holds, in brief: see `DocumentPeek`.
#[tauri::command]
pub fn document_peek(
    state: tauri::State<'_, AppState>,
    doc_id: String,
) -> Result<DocumentPeek, String> {
    let db = state.db.lock();
    query_peek(&db, &doc_id)
}

#[tauri::command]
pub fn get_all_todos(state: tauri::State<'_, AppState>) -> Result<Vec<TodoHit>, String> {
    let db = state.db.lock();
    query_all_todos(&db)
}

/// One tag, and how much of the corpus carries it.
#[derive(Debug, Serialize)]
pub struct TagHit {
    /// Normalized: lower case, trimmed, no leading hash. The only spelling.
    pub name: String,
    /// Live documents holding this tag. One row per document per tag, so a
    /// count of rows is a count of documents.
    pub document_count: i64,
}

/// Every tag in the corpus, most used first.
///
/// The order is what the picker offers, and it does not re-rank: a tag on
/// thirty notes is more likely to be the one being reached for than a tag used
/// once, and a name tiebreak keeps the list from reshuffling between two tags
/// that happen to be level.
///
/// Tombstoned documents are excluded rather than relying on their rows having
/// been cleared. `clear_document_index` does remove them, but a tag that only
/// exists in the bin would be offered as if it were in use, and a picker is
/// read far more often than a document is deleted.
pub fn query_all_tags(db: &Connection) -> Result<Vec<TagHit>, String> {
    let mut stmt = db
        .prepare(
            "SELECT t.name, COUNT(*) AS n
               FROM document_tags t
               JOIN documents d ON d.id = t.document_id
              WHERE d.is_deleted = 0
              GROUP BY t.name
              ORDER BY n DESC, t.name ASC",
        )
        .map_err(|e| e.to_string())?;

    let tags: Vec<TagHit> = stmt
        .query_map([], |row| {
            Ok(TagHit {
                name: row.get(0)?,
                document_count: row.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(tags)
}

#[tauri::command]
pub fn get_all_tags(state: tauri::State<'_, AppState>) -> Result<Vec<TagHit>, String> {
    let db = state.db.lock();
    query_all_tags(&db)
}

/// How many distinct tags the corpus holds.
///
/// Its own query rather than a count of `get_all_tags`, because the sidebar
/// badge is the one caller that runs on every save: the list costs a row per
/// tag over IPC to answer a question worth one integer.
pub fn count_tags(db: &rusqlite::Connection) -> Result<i64, String> {
    db.query_row(
        "SELECT COUNT(DISTINCT t.name)
           FROM document_tags t
           JOIN documents d ON d.id = t.document_id
          WHERE d.is_deleted = 0",
        [],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_tag_count(state: tauri::State<'_, AppState>) -> Result<i64, String> {
    let db = state.db.lock();
    count_tags(&db)
}

/// Every live document carrying `name`.
///
/// Ordered the way the todo index orders its groups, and for the same reasons:
/// a journal is read by its day, so it belongs in date order, and a note has no
/// date, so recency is all there is to go on. The id breaks a tie, because two
/// notes saved in the same millisecond would otherwise be free to swap places
/// between two reads of the page.
///
/// The name is matched exactly. Tags are normalized to one spelling before they
/// are ever written (see src/lib/tiptap/tags.ts), so a LIKE here would only
/// find tags that should not exist.
pub(crate) fn query_documents_with_tag(
    db: &rusqlite::Connection,
    name: &str,
) -> Result<Vec<DocumentSummary>, String> {
    let sql = format!(
        "SELECT d.id, d.type, d.title, COALESCE(i.todo_count, 0), COALESCE(i.completed_todo_count, 0), d.created_at, d.updated_at,
                {HAS_CONTENT} as has_content, d.pinned, d.pin_position
           FROM document_tags t
           JOIN documents d ON d.id = t.document_id
           LEFT JOIN document_index i ON d.id = i.document_id
          WHERE t.name = ?1
            AND d.is_deleted = 0
          ORDER BY d.type ASC,
                   CASE WHEN d.type = 'journal' THEN d.title END DESC,
                   CASE WHEN d.type = 'note' THEN d.updated_at END DESC,
                   d.id ASC"
    );
    let mut stmt = db.prepare(&sql).map_err(|e| e.to_string())?;

    let docs: Vec<DocumentSummary> = stmt
        .query_map(params![name], row_to_document_summary)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(docs)
}

#[tauri::command]
pub fn get_documents_by_tag(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<Vec<DocumentSummary>, String> {
    let db = state.db.lock();
    query_documents_with_tag(&db, &name)
}

/// One tag on one document: the pair a list of documents is decorated from.
#[derive(Debug, Serialize)]
pub struct DocumentTagHit {
    pub document_id: String,
    /// Normalized, as every stored tag is.
    pub name: String,
}

/// Every tag on every live document.
///
/// A page that lists documents and wants to show what each one carries has one
/// question, not one per row. The alternative is `get_documents_by_tag` per tag
/// in the corpus, which is a query each and repeats a document in every answer
/// it appears in.
///
/// Ordered by document and then by name, so a caller can gather a document's
/// tags from one run of rows, and so the chips on a row keep the same order
/// between two reads of the page.
pub fn query_document_tags(db: &Connection) -> Result<Vec<DocumentTagHit>, String> {
    let mut stmt = db
        .prepare(
            "SELECT t.document_id, t.name
               FROM document_tags t
               JOIN documents d ON d.id = t.document_id
              WHERE d.is_deleted = 0
              ORDER BY t.document_id ASC, t.name ASC",
        )
        .map_err(|e| e.to_string())?;

    let hits: Vec<DocumentTagHit> = stmt
        .query_map([], |row| {
            Ok(DocumentTagHit {
                document_id: row.get(0)?,
                name: row.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    Ok(hits)
}

#[tauri::command]
pub fn get_document_tags(state: tauri::State<'_, AppState>) -> Result<Vec<DocumentTagHit>, String> {
    let db = state.db.lock();
    query_document_tags(&db)
}

/// Today's journal, and whether opening it was news.
#[derive(Debug, Serialize)]
pub struct TodayJournal {
    pub document: Document,
    /// True when this call created the row or revived a tombstone. False when
    /// today's entry was simply already there, which is every launch after the
    /// first one of the day.
    pub created: bool,
}

/// Create today's journal, or revive it if it was deleted. Returns whether
/// anything changed, i.e. whether peers have something to be told.
///
/// One upsert rather than SELECT-then-INSERT for the write itself: the old
/// form released the mutex between the two, and failed outright once the
/// day's journal had been deleted, because the tombstone still owned the id.
/// Failing here took the whole app down with it, since startup awaits this
/// before it can show a document.
pub fn upsert_today_journal(
    db: &Connection,
    doc_id: &str,
    title: &str,
    now: i64,
) -> Result<bool, String> {
    // Asked under the same lock as the write, because the upsert cannot tell
    // us: SQLite reports one row changed whether it inserted or updated. A row
    // that is already live is one every peer has heard about.
    let already_live = db
        .query_row(
            "SELECT 1 FROM documents WHERE id = ? AND is_deleted = 0",
            params![doc_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .is_some();

    db.execute(
        "INSERT INTO documents
             (id, type, title, created_at, updated_at, title_updated_at,
              is_deleted, deleted_at, lifecycle_updated_at)
         VALUES (?1, 'journal', ?2, ?3, ?3, ?3, 0, NULL, ?3)
         ON CONFLICT(id) DO UPDATE SET
             is_deleted           = 0,
             deleted_at           = NULL,
             lifecycle_updated_at = CASE
                 WHEN documents.is_deleted = 1 THEN excluded.lifecycle_updated_at
                 ELSE documents.lifecycle_updated_at
             END",
        params![doc_id, title, now],
    )
    .map_err(|e| e.to_string())?;

    indexer::update_document_title(db, doc_id, title)?;
    Ok(!already_live)
}

#[tauri::command]
pub fn get_or_create_today_journal(
    state: tauri::State<'_, AppState>,
) -> Result<TodayJournal, String> {
    let today_title = get_today_date();
    let doc_id = format_journal_date(&today_title).unwrap_or_else(|| today_title.clone());
    let now = current_timestamp();

    let created = {
        let db = state.db.lock();
        let created = upsert_today_journal(&db, &doc_id, &today_title, now)?;
        // Only news is announced: every peer already has a journal that was
        // not just made or revived here, and announcing it anyway had each of
        // them pull the whole thing back on every launch.
        if created {
            crate::sync::announce_created(&state.app_handle, &db, &doc_id);
        }
        created
    };

    Ok(TodayJournal {
        document: get_document(state, doc_id)?,
        created,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_names_the_first_open_todos_and_counts_them_all() {
        let db = db();
        for (i, (text, checked)) in [
            ("done already", 1),
            ("Follow up on VPN", 0),
            ("   ", 0),
            ("Second", 0),
            ("Third", 0),
            ("Fourth", 0),
        ]
        .iter()
        .enumerate()
        {
            db.execute(
                "INSERT INTO document_todos (document_id, ordinal, text, checked, depth)
                 VALUES ('d1', ?1, ?2, ?3, 0)",
                params![i as i64, text, checked],
            )
            .unwrap();
        }
        db.execute(
            "INSERT INTO document_tags (document_id, name) VALUES ('d1', 'work'), ('d1', 'ninjaone')",
            [],
        )
        .unwrap();
        let peek = query_peek(&db, "d1").unwrap();
        assert_eq!(peek.open_todos, vec!["Follow up on VPN", "Second", "Third"]);
        assert_eq!(peek.open_count, 4);
        assert_eq!(peek.tags, vec!["ninjaone", "work"]);
        assert_eq!(peek.preview, None);
    }

    #[test]
    fn a_preview_is_the_opening_words_cut_at_a_word() {
        assert_eq!(preview_of("  Short and sweet  ", 140), "Short and sweet");
        assert_eq!(
            preview_of("Follow up on VPN and Database access", 20),
            "Follow up on VPN…"
        );
        // One long word has nowhere better to be cut.
        assert_eq!(preview_of("abcdefghijklmnopqrstuvwxyz", 10), "abcdefghij…");
        // Characters, not bytes.
        assert_eq!(preview_of("éééé ééé", 6), "éééé…");
    }

    #[test]
    fn previews_skip_documents_with_no_words_or_gone() {
        let db = db();
        add_doc(&db, "d2", "journal", "2026-10-26", 2);
        add_doc(&db, "d3", "note", "Empty", 3);
        db.execute(
            "INSERT INTO document_search (document_id, title, body)
             VALUES ('d1', 'One', 'Follow up on VPN'), ('d2', '2026-10-26', 'Release beta'),
                    ('d3', 'Empty', '')",
            [],
        )
        .unwrap();
        db.execute("UPDATE documents SET is_deleted = 1 WHERE id = 'd2'", [])
            .unwrap();
        let ids = vec![
            "d1".to_string(),
            "d2".to_string(),
            "d3".to_string(),
            "nope".to_string(),
        ];
        let got: Vec<(String, String)> = query_previews(&db, &ids)
            .unwrap()
            .into_iter()
            .map(|p| (p.id, p.preview))
            .collect();
        assert_eq!(
            got,
            vec![("d1".to_string(), "Follow up on VPN".to_string())]
        );
    }

    #[test]
    fn previews_refuse_an_unbounded_list() {
        let db = db();
        let ids = vec!["x".to_string(); MAX_PREVIEW_IDS + 1];
        assert!(query_previews(&db, &ids).is_err());
    }

    // Exercises the real functions rather than a copy of their SQL. The
    // migration tests in lib.rs mirror statements by hand, which means they
    // pass whatever the code does.
    fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        crate::db::configure_connection(&db).unwrap();
        crate::setup_database_tables(&db).unwrap();
        db.execute(
            "INSERT INTO documents
                 (id, type, title, crdt_state, content_hash, created_at, updated_at,
                  title_updated_at, is_deleted, lifecycle_updated_at)
             VALUES ('d1', 'note', 'One', x'0102', x'0304', 1, 1, 1, 0, 500)",
            [],
        )
        .unwrap();
        db
    }

    fn add_doc(db: &Connection, id: &str, doc_type: &str, title: &str, updated_at: i64) {
        db.execute(
            "INSERT INTO documents
                 (id, type, title, crdt_state, created_at, updated_at, title_updated_at,
                  is_deleted, lifecycle_updated_at)
             VALUES (?1, ?2, ?3, x'0102', 1, ?4, 1, 0, 1)",
            params![id, doc_type, title, updated_at],
        )
        .unwrap();
    }

    fn add_todo(db: &Connection, doc_id: &str, ordinal: i64, text: &str) {
        db.execute(
            "INSERT INTO document_todos (document_id, ordinal, text, checked, depth)
             VALUES (?1, ?2, ?3, 0, 0)",
            params![doc_id, ordinal, text],
        )
        .unwrap();
    }

    fn add_tag(db: &Connection, doc_id: &str, name: &str) {
        db.execute(
            "INSERT INTO document_tags (document_id, name) VALUES (?1, ?2)",
            params![doc_id, name],
        )
        .unwrap();
    }

    /// The tags as the picker reads them: the name, and how many notes use it.
    fn offered(db: &Connection) -> Vec<(String, i64)> {
        query_all_tags(db)
            .unwrap()
            .into_iter()
            .map(|t| (t.name, t.document_count))
            .collect()
    }

    /// The todos as the index page reads them: which document, which item.
    fn listed(db: &Connection) -> Vec<(String, String)> {
        query_all_todos(db)
            .unwrap()
            .into_iter()
            .map(|t| (t.document_title, t.text))
            .collect()
    }

    fn add_link(db: &Connection, source: &str, target: &str) {
        db.execute(
            "INSERT INTO document_links (source_id, target_id) VALUES (?1, ?2)",
            params![source, target],
        )
        .unwrap();
    }

    // The query shipped with `{HAS_CONTENT}` in it, unsubstituted, because it
    // was written as a plain string where every other query of its shape is
    // built with format!. SQLite rejected it at prepare time, so every call
    // failed and no note ever showed a backlink. Nothing could catch it: the
    // SQL only ran inside a command, and no test could reach a command.
    #[test]
    fn a_chosen_note_id_is_taken_in_its_one_spelling() {
        let db = db();
        assert_eq!(
            unused_note_id(&db, "1B4E28BA-2FA1-11D2-883F-0016D3CCA427").unwrap(),
            "1b4e28ba-2fa1-11d2-883f-0016d3cca427"
        );
    }

    #[test]
    fn a_chosen_note_id_has_to_be_a_uuid() {
        let db = db();
        assert!(unused_note_id(&db, "d2").is_err());
        assert!(unused_note_id(&db, "../../etc/passwd").is_err());
        assert!(unused_note_id(&db, "").is_err());
    }

    // `insert_document` revives a tombstone holding its id, so a chosen id
    // that some document has ever had would bring that one back.
    #[test]
    fn a_chosen_note_id_is_refused_when_any_document_has_had_it() {
        let db = db();
        let live = "9a2f4d7e-8a51-4f0e-9c2b-3d6e1f0a7b21";
        let deleted = "0c1d2e3f-4a5b-4c6d-8e7f-8091a2b3c4d5";
        insert_document(&db, live, "note", "Live", false, 10).unwrap();
        insert_document(&db, deleted, "note", "Gone", false, 10).unwrap();
        tombstone_document(&db, deleted, 20).unwrap();

        assert!(unused_note_id(&db, live).is_err());
        assert!(unused_note_id(&db, deleted).is_err());
        assert!(unused_note_id(&db, "5f0e1d2c-3b4a-4968-8776-655443322110").is_ok());
    }

    #[test]
    fn a_note_lists_the_notes_that_link_to_it() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_doc(&db, "d3", "note", "Three", 30);
        add_link(&db, "d2", "d1");
        add_link(&db, "d3", "d1");

        let titles: Vec<String> = query_backlinks(&db, "d1")
            .expect("the query must be valid SQL")
            .into_iter()
            .map(|d| d.title)
            .collect();

        assert_eq!(titles, vec!["Three".to_string(), "Two".to_string()]);
    }

    #[test]
    fn a_note_nothing_links_to_has_no_backlinks() {
        let db = db();
        assert!(query_backlinks(&db, "d1").unwrap().is_empty());
    }

    #[test]
    fn a_deleted_note_stops_being_listed_as_a_backlink() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_link(&db, "d2", "d1");
        db.execute("UPDATE documents SET is_deleted = 1 WHERE id = 'd2'", [])
            .unwrap();

        assert!(query_backlinks(&db, "d1").unwrap().is_empty());
    }

    // The requirement the page exists for: everything the user wrote down,
    // wherever they wrote it. A journal is where a day's tasks usually land.
    #[test]
    fn every_live_document_contributes_its_todos() {
        let db = db();
        add_doc(&db, "j1", "journal", "2026-09-14", 10);
        add_todo(&db, "d1", 0, "from a note");
        add_todo(&db, "j1", 0, "from a journal");

        let titles: Vec<String> = query_all_todos(&db)
            .unwrap()
            .into_iter()
            .map(|t| t.text)
            .collect();
        assert_eq!(titles.len(), 2);
        assert!(titles.contains(&"from a note".to_string()));
        assert!(titles.contains(&"from a journal".to_string()));
    }

    #[test]
    fn todos_keep_their_order_within_a_document() {
        let db = db();
        add_todo(&db, "d1", 2, "third");
        add_todo(&db, "d1", 0, "first");
        add_todo(&db, "d1", 1, "second");

        assert_eq!(
            listed(&db)
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>(),
            vec!["first", "second", "third"]
        );
    }

    // A journal is named for its day, so it is read in date order. Sorting it
    // by `updated_at` with the notes would put last month's entry above this
    // morning's the moment someone went back and ticked something off.
    #[test]
    fn journals_come_first_in_date_order_and_notes_by_recency() {
        let db = db();
        add_doc(&db, "j_old", "journal", "2026-09-01", 9_000); // edited most recently
        add_doc(&db, "j_new", "journal", "2026-09-14", 10);
        add_doc(&db, "n_stale", "note", "Stale note", 20);
        add_doc(&db, "n_fresh", "note", "Fresh note", 8_000);
        // `d1` from the fixture is a note with the oldest stamp of all.
        for id in ["j_old", "j_new", "n_stale", "n_fresh", "d1"] {
            add_todo(&db, id, 0, "item");
        }

        let order: Vec<String> = query_all_todos(&db)
            .unwrap()
            .into_iter()
            .map(|t| t.document_title)
            .collect();
        assert_eq!(
            order,
            vec![
                "2026-09-14",
                "2026-09-01",
                "Fresh note",
                "Stale note",
                "One"
            ]
        );
    }

    #[test]
    fn a_deleted_document_contributes_nothing() {
        let db = db();
        add_todo(&db, "d1", 0, "buy milk");
        tombstone_document(&db, "d1", 900).unwrap();
        assert!(query_all_todos(&db).unwrap().is_empty());
    }

    // The title is joined live rather than read from the indexed copy, so a
    // rename regroups the page without the document being re-indexed.
    #[test]
    fn a_renamed_document_groups_under_its_new_title() {
        let db = db();
        add_todo(&db, "d1", 0, "buy milk");
        db.execute("UPDATE documents SET title = 'Renamed' WHERE id = 'd1'", [])
            .unwrap();
        assert_eq!(
            listed(&db),
            vec![("Renamed".to_string(), "buy milk".to_string())]
        );
    }

    #[test]
    fn a_ticked_todo_reports_itself_as_done() {
        let db = db();
        db.execute(
            "INSERT INTO document_todos (document_id, ordinal, text, checked, depth)
             VALUES ('d1', 0, 'done', 1, 2)",
            [],
        )
        .unwrap();
        let hit = &query_all_todos(&db).unwrap()[0];
        assert!(hit.checked);
        assert_eq!(hit.depth, 2);
        assert_eq!(hit.doc_type, "note");
    }

    // The order is what the picker offers: a tag on thirty notes is more likely
    // to be the one being reached for than a tag used once.
    #[test]
    fn tags_are_offered_most_used_first() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d1", "work");
        add_tag(&db, "d2", "work");
        add_tag(&db, "d2", "home");

        assert_eq!(
            offered(&db),
            vec![("work".to_string(), 2), ("home".to_string(), 1)]
        );
    }

    // Level tags are broken by name, so the list does not reshuffle between two
    // reads for no reason the user can see.
    #[test]
    fn tags_used_equally_are_ordered_by_name() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d1", "zebra");
        add_tag(&db, "d2", "apple");

        assert_eq!(
            offered(&db),
            vec![("apple".to_string(), 1), ("zebra".to_string(), 1)]
        );
    }

    // A tag that only exists in the bin would be offered as if it were in use.
    #[test]
    fn a_deleted_document_offers_no_tags() {
        let db = db();
        add_tag(&db, "d1", "work");
        db.execute("UPDATE documents SET is_deleted = 1 WHERE id = 'd1'", [])
            .unwrap();
        assert!(offered(&db).is_empty());
    }

    // Journals hold as much of the writing as notes do, and a tag put on one is
    // a tag the user expects to see again.
    #[test]
    fn a_journal_contributes_its_tags() {
        let db = db();
        add_doc(&db, "j1", "journal", "2026-09-21", 20);
        add_tag(&db, "j1", "gym");
        assert_eq!(offered(&db), vec![("gym".to_string(), 1)]);
    }

    #[test]
    fn a_corpus_with_no_tags_offers_none() {
        assert!(offered(&db()).is_empty());
    }

    // The sidebar badge. Distinct tags, not rows: a tag on three notes is one
    // tag, which is what the tag page counts too.
    #[test]
    fn the_badge_counts_each_tag_once() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d1", "work");
        add_tag(&db, "d2", "work");
        add_tag(&db, "d2", "home");

        assert_eq!(count_tags(&db).unwrap(), 2);
    }

    #[test]
    fn the_badge_ignores_a_deleted_documents_tags() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d1", "work");
        add_tag(&db, "d2", "home");
        tombstone_document(&db, "d2", 900).unwrap();

        assert_eq!(count_tags(&db).unwrap(), 1);
    }

    #[test]
    fn the_badge_is_zero_with_no_tags() {
        assert_eq!(count_tags(&db()).unwrap(), 0);
    }

    /// The documents one tag's page lists, in the order it lists them.
    fn tagged(db: &Connection, name: &str) -> Vec<String> {
        query_documents_with_tag(db, name)
            .unwrap()
            .into_iter()
            .map(|d| d.title)
            .collect()
    }

    #[test]
    fn a_tag_lists_the_documents_that_mention_it() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_doc(&db, "d3", "note", "Three", 30);
        add_tag(&db, "d1", "work");
        add_tag(&db, "d3", "work");
        add_tag(&db, "d2", "home");

        assert_eq!(
            tagged(&db, "work"),
            vec!["Three".to_string(), "One".to_string()]
        );
    }

    // Journals first and in date order, notes after and in recency order: the
    // same grouping the todo index uses, because a journal is read by its day
    // and a note by its name.
    #[test]
    fn journals_come_first_and_in_date_order() {
        let db = db();
        add_doc(&db, "j1", "journal", "2026-09-14", 10);
        add_doc(&db, "j2", "journal", "2026-09-21", 10);
        add_tag(&db, "j1", "gym");
        add_tag(&db, "j2", "gym");
        add_tag(&db, "d1", "gym");

        assert_eq!(
            tagged(&db, "gym"),
            vec![
                "2026-09-21".to_string(),
                "2026-09-14".to_string(),
                "One".to_string()
            ]
        );
    }

    #[test]
    fn a_deleted_document_is_not_listed_under_its_tag() {
        let db = db();
        add_tag(&db, "d1", "work");
        tombstone_document(&db, "d1", 900).unwrap();
        assert!(tagged(&db, "work").is_empty());
    }

    /// Every document's tags, as the journal index reads them.
    fn tag_pairs(db: &Connection) -> Vec<(String, String)> {
        query_document_tags(db)
            .unwrap()
            .into_iter()
            .map(|t| (t.document_id, t.name))
            .collect()
    }

    #[test]
    fn every_document_reports_the_tags_it_carries() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d1", "work");
        add_tag(&db, "d1", "admin");
        add_tag(&db, "d2", "home");

        assert_eq!(
            tag_pairs(&db),
            vec![
                ("d1".to_string(), "admin".to_string()),
                ("d1".to_string(), "work".to_string()),
                ("d2".to_string(), "home".to_string()),
            ]
        );
    }

    // The caller gathers a document's tags from one run of rows, which only
    // works while the rows for a document are together.
    #[test]
    fn a_documents_tags_arrive_together() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_tag(&db, "d2", "home");
        add_tag(&db, "d1", "work");
        add_tag(&db, "d2", "admin");

        let ids: Vec<String> = tag_pairs(&db).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec!["d1", "d2", "d2"]);
    }

    #[test]
    fn a_deleted_documents_tags_are_not_reported() {
        let db = db();
        add_tag(&db, "d1", "work");
        tombstone_document(&db, "d1", 900).unwrap();
        assert!(tag_pairs(&db).is_empty());
    }

    // Tags are normalized to one spelling before they are written, so the
    // match is exact. A page asked for a tag nobody uses shows nothing rather
    // than guessing at what was meant.
    #[test]
    fn a_tag_nobody_uses_lists_nothing() {
        let db = db();
        add_tag(&db, "d1", "work");
        assert!(tagged(&db, "wor").is_empty());
        assert!(tagged(&db, "Work").is_empty());
        assert!(tagged(&db, "").is_empty());
    }

    // The counts ride along so the page can show what is outstanding in a note
    // without a second query.
    #[test]
    fn a_listed_document_carries_its_todo_counts() {
        let db = db();
        add_tag(&db, "d1", "work");
        db.execute(
            "INSERT INTO document_index (document_id, title, todo_count, completed_todo_count)
             VALUES ('d1', 'One', 3, 1)",
            [],
        )
        .unwrap();

        let hit = &query_documents_with_tag(&db, "work").unwrap()[0];
        assert_eq!(hit.todo_count, 3);
        assert_eq!(hit.completed_todo_count, 1);
        // The fixture's blob is two bytes, which is what an empty Yjs
        // document encodes to, so this is "no content" rather than a
        // mis-substituted expression: the query would not have prepared at all.
        assert!(!hit.has_content);
    }

    fn content(db: &Connection) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        db.query_row(
            "SELECT crdt_state, content_hash FROM documents WHERE id = 'd1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    // The regression: both delete paths cleared the update log, which nothing
    // reads, and left `crdt_state`, which is the only column content is loaded
    // from. A revived document therefore came back with everything still in
    // it, and deleting today's journal did not clear it because the next
    // launch revives it.
    #[test]
    fn deleting_drops_the_content_not_just_the_flag() {
        let db = db();
        tombstone_document(&db, "d1", 900).unwrap();

        let (state, hash) = content(&db);
        assert_eq!(state, None, "the content must go with the tombstone");
        assert_eq!(hash, None, "a stale hash would advertise content we lost");

        let (deleted, stamp): (i64, i64) = db
            .query_row(
                "SELECT is_deleted, lifecycle_updated_at FROM documents WHERE id = 'd1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(deleted, 1);
        assert_eq!(stamp, 900);
    }

    #[test]
    fn deleting_clears_the_derived_rows() {
        let db = db();
        crate::indexer::update_document_index(
            &db,
            "d1",
            "One",
            &crate::indexer::DocumentIndexInput {
                text: "findable".into(),
                tags: vec!["work".to_string()],
                ..Default::default()
            },
        )
        .unwrap();

        tombstone_document(&db, "d1", 900).unwrap();

        let rows: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM document_search WHERE document_id = 'd1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0, "a deleted document must not stay searchable");

        let tags: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM document_tags WHERE document_id = 'd1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tags, 0, "and its tags must stop being offered");
    }

    #[test]
    fn a_remote_tombstone_older_than_our_revival_changes_nothing() {
        let db = db();
        // Our row was last observed at 500, so a peer that deleted at 400 saw
        // it before we revived it.
        let applied = apply_tombstone_if_newer(&db, "d1", 400).unwrap();

        assert!(!applied);
        let (state, hash) = content(&db);
        assert_eq!(
            state,
            Some(vec![1, 2]),
            "a losing tombstone must not take the content"
        );
        assert_eq!(hash, Some(vec![3, 4]));
    }

    #[test]
    fn a_newer_remote_tombstone_applies_and_clears_the_content() {
        let db = db();
        let applied = apply_tombstone_if_newer(&db, "d1", 600).unwrap();

        assert!(applied);
        assert_eq!(content(&db), (None, None));
    }

    #[test]
    fn applying_a_remote_tombstone_twice_is_idempotent() {
        let db = db();
        assert!(apply_tombstone_if_newer(&db, "d1", 600).unwrap());
        assert!(
            !apply_tombstone_if_newer(&db, "d1", 600).unwrap(),
            "the same stamp is not a later observation"
        );
    }

    #[test]
    fn a_tombstone_for_an_unknown_document_applies_to_nothing() {
        let db = db();
        assert!(!apply_tombstone_if_newer(&db, "never-heard-of-it", 600).unwrap());
    }

    // The regression: the list required a row in the update log, and only a
    // save with content wrote one. A note created with a title but never
    // typed in vanished on the next launch. It was still in the database and
    // still synced, but there was no way to open, rename or delete it.
    #[test]
    fn a_document_with_no_content_still_appears_in_the_list() {
        let db = db();
        db.execute(
            "INSERT INTO documents (id, type, title, created_at, updated_at)
                 VALUES ('empty', 'note', 'Untouched', 2, 2)",
            [],
        )
        .unwrap();

        let listed = query_all_documents(&db).unwrap();
        let ids: Vec<&str> = listed.documents.iter().map(|d| d.id.as_str()).collect();
        assert!(ids.contains(&"empty"), "got {ids:?}");
    }

    #[test]
    fn has_content_reflects_the_column_the_content_lives_in() {
        let db = db();
        db.execute_batch(
            "INSERT INTO documents (id, type, title, created_at, updated_at)
                 VALUES ('null', 'note', 'No state', 2, 2);
             -- An empty Yjs document encodes to two bytes, never zero, so a
             -- null test alone would report it as having content.
             INSERT INTO documents (id, type, title, crdt_state, created_at, updated_at)
                 VALUES ('bare', 'note', 'Empty state', x'0000', 2, 2);
             INSERT INTO documents (id, type, title, crdt_state, created_at, updated_at)
                 VALUES ('full', 'note', 'Written in', x'00010203', 2, 2);",
        )
        .unwrap();

        let listed = query_all_documents(&db).unwrap();
        let has = |id: &str| {
            listed
                .documents
                .iter()
                .find(|d| d.id == id)
                .unwrap()
                .has_content
        };
        assert!(has("full"), "a written-in document has content");
        assert!(!has("null"), "no state at all");
        assert!(!has("bare"), "the bare empty update is not content");
    }

    #[test]
    fn a_deleted_document_stays_out_of_the_list() {
        let db = db();
        tombstone_document(&db, "d1", 900).unwrap();
        assert!(query_all_documents(&db).unwrap().documents.is_empty());
    }

    /// A search of every kind of document, as many hits as a caller gets
    /// without asking for a number.
    fn search(db: &Connection, query: &str) -> Result<Vec<SearchHit>, String> {
        run_search(db, query, None, DEFAULT_SEARCH_LIMIT)
    }

    /// Record `text` as what the document says, as a save would.
    fn index_text(db: &Connection, id: &str, title: &str, text: &str) {
        crate::indexer::update_document_index(
            db,
            id,
            title,
            &crate::indexer::DocumentIndexInput {
                text: text.into(),
                ..Default::default()
            },
        )
        .unwrap();
    }

    /// The ids of the hits, in the order they came back.
    fn hit_ids(hits: &[SearchHit]) -> Vec<&str> {
        hits.iter().map(|hit| hit.id.as_str()).collect()
    }

    // `char(2)` and `char(3)` have to be something SQLite's snippet() accepts
    // as markers, and the result has to come back with them in place, or the
    // frontend has nothing to split on and shows an unhighlighted fragment.
    #[test]
    fn a_search_hit_marks_the_matched_text() {
        let db = db();
        crate::indexer::update_document_index(
            &db,
            "d1",
            "One",
            &crate::indexer::DocumentIndexInput {
                text: "the quarterly meeting notes".into(),
                ..Default::default()
            },
        )
        .unwrap();

        let hits = search(&db, "meeting").unwrap();

        assert_eq!(hits.len(), 1);
        assert!(
            hits[0].snippet.contains('\u{2}') && hits[0].snippet.contains('\u{3}'),
            "expected marked text, got {:?}",
            hits[0].snippet
        );
        // The markers wrap the matched word and nothing else.
        let marked: String = hits[0]
            .snippet
            .split('\u{2}')
            .nth(1)
            .and_then(|rest| rest.split('\u{3}').next())
            .unwrap_or_default()
            .to_string();
        assert_eq!(marked, "meeting");
    }

    #[test]
    fn a_search_hit_marks_the_matched_words_in_its_title() {
        let db = db();
        add_doc(&db, "d2", "note", "Quarterly review", 2);
        index_text(&db, "d2", "Quarterly review", "talked about the budget");
        index_text(&db, "d1", "One", "the quarterly numbers");

        let hits = search(&db, "quarterly").unwrap();
        let marked = |id: &str| {
            hits.iter()
                .find(|hit| hit.id == id)
                .map(|hit| hit.marked_title.clone())
                .unwrap()
        };

        assert_eq!(marked("d2"), "\u{2}Quarterly\u{3} review");
        // Matched in the body only: the title comes back as it is.
        assert_eq!(marked("d1"), "One");
    }

    // The search row keeps its own copy of the title. Were it ever behind
    // the document's, a hit would show a title the document does not have.
    #[test]
    fn a_hit_never_shows_a_title_the_document_does_not_have() {
        let db = db();
        // Indexed under another title than the row's, which is "One".
        index_text(&db, "d1", "Quarterly", "the numbers");

        let hits = search(&db, "quarterly").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "One");
        assert_eq!(hits[0].marked_title, "One");
    }

    // A note called "Pineapple" is what someone searching for pineapple is
    // after, more than a short list that mentions one in passing. Weighted
    // alike, the short list wins: a short body scores a match highly.
    #[test]
    fn a_match_in_the_title_ranks_above_one_in_the_text() {
        let db = db();
        add_doc(&db, "d2", "note", "Pineapple", 2);
        add_doc(&db, "d3", "note", "Groceries", 3);
        index_text(&db, "d1", "One", "nothing to do with it");
        index_text(&db, "d2", "Pineapple", "how to tell when one is ripe");
        index_text(&db, "d3", "Groceries", "milk, pineapple");

        assert_eq!(
            hit_ids(&search(&db, "pineapple").unwrap()),
            vec!["d2", "d3"]
        );
    }

    #[test]
    fn a_search_for_nothing_returns_nothing() {
        let db = db();
        assert!(search(&db, "   ").unwrap().is_empty());
    }

    #[test]
    fn a_deleted_document_is_not_a_search_hit() {
        let db = db();
        crate::indexer::update_document_index(
            &db,
            "d1",
            "One",
            &crate::indexer::DocumentIndexInput {
                text: "findable".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(search(&db, "findable").unwrap().len(), 1);

        tombstone_document(&db, "d1", 900).unwrap();
        assert!(search(&db, "findable").unwrap().is_empty());
    }

    #[test]
    fn a_search_can_ask_for_notes_or_journals_alone() {
        let db = db();
        add_doc(&db, "j1", "journal", "2026-09-30", 2);
        index_text(&db, "d1", "One", "a pineapple for lunch");
        index_text(&db, "j1", "2026-09-30", "bought a pineapple");

        let hits = search(&db, "pineapple").unwrap();
        let mut both = hit_ids(&hits);
        both.sort_unstable();
        assert_eq!(both, vec!["d1", "j1"]);

        let notes = run_search(&db, "pineapple", Some("note"), DEFAULT_SEARCH_LIMIT).unwrap();
        assert_eq!(hit_ids(&notes), vec!["d1"]);

        let journals = run_search(&db, "pineapple", Some("journal"), DEFAULT_SEARCH_LIMIT).unwrap();
        assert_eq!(hit_ids(&journals), vec!["j1"]);
    }

    // The page's search keeps requiring every word and stripping quotes: only
    // the MCP server's falls back to any word and reads a phrase.
    #[test]
    fn the_pages_search_still_wants_every_word() {
        let db = db();
        index_text(&db, "d1", "One", "a pineapple for lunch");
        assert!(search(&db, "pineapple dinner").unwrap().is_empty());
        assert_eq!(search(&db, "\"pineapple lunch\"").unwrap().len(), 1);

        let (hits, matched) =
            run_agent_search(&db, "pineapple dinner", None, None, (None, None), 10).unwrap();
        assert_eq!((hit_ids(&hits), matched), (vec!["d1"], Matched::Any));
        let (hits, _) =
            run_agent_search(&db, "\"pineapple lunch\"", None, None, (None, None), 10).unwrap();
        assert!(hits.is_empty());
    }

    // Narrowed in SQL, not afterwards: a search capped at one hit whose best
    // hit is a note still has a journal to give when asked for journals.
    #[test]
    fn narrowing_happens_before_the_cap() {
        let db = db();
        add_doc(&db, "j1", "journal", "2026-09-30", 2);
        // The note says it twice, so it is the better hit of the two.
        index_text(&db, "d1", "One", "pineapple, pineapple");
        index_text(&db, "j1", "2026-09-30", "one pineapple among other words");

        assert_eq!(hit_ids(&search(&db, "pineapple").unwrap())[0], "d1");
        let journals = run_search(&db, "pineapple", Some("journal"), 1).unwrap();
        assert_eq!(hit_ids(&journals), vec!["j1"]);
    }

    // The column is checked by the schema, so an unknown kind would only ever
    // find nothing. Said out loud instead, since it is the caller's mistake.
    #[test]
    fn a_search_for_an_unknown_kind_of_document_is_refused() {
        let db = db();
        index_text(&db, "d1", "One", "pineapple");
        assert!(run_search(&db, "pineapple", Some("tag"), DEFAULT_SEARCH_LIMIT).is_err());
    }

    #[test]
    fn a_search_returns_no_more_hits_than_it_was_asked_for() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 2);
        add_doc(&db, "d3", "note", "Three", 3);
        for (id, title) in [("d1", "One"), ("d2", "Two"), ("d3", "Three")] {
            index_text(&db, id, title, "pineapple");
        }

        assert_eq!(search(&db, "pineapple").unwrap().len(), 3);
        assert_eq!(run_search(&db, "pineapple", None, 2).unwrap().len(), 2);
    }

    fn tombstone_entry(id: &str) -> EnsureDocumentRequest {
        EnsureDocumentRequest {
            doc_id: id.to_string(),
            doc_type: "note".to_string(),
            title: "Gone".to_string(),
            created_at: 10,
            updated_at: 20,
            title_updated_at: Some(20),
            lifecycle_updated_at: Some(700),
            deleted_at: Some(700),
            pinned: false,
            pinned_updated_at: None,
            pin_position: None,
        }
    }

    // This is what lets a delete reach a device that never held the document,
    // and through it to a third device that still does.
    #[test]
    fn a_peers_tombstone_is_recorded_for_an_unknown_document() {
        let db = db();
        assert!(insert_tombstone(&db, &tombstone_entry("d2")).unwrap());

        let (deleted, stamp): (i64, i64) = db
            .query_row(
                "SELECT is_deleted, lifecycle_updated_at FROM documents WHERE id = 'd2'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(deleted, 1);
        assert_eq!(
            stamp, 700,
            "the stamp has to survive or LWW cannot order it"
        );
    }

    const QUARTERLY: &[u8] = b"From: Ana <ana@example.com>\r\n\
Subject: Quarterly report\r\n\
Content-Type: text/html\r\n\
\r\n\
<p>Revenue grew in the <b>pineapple</b> division.</p>\r\n";

    /// A note that holds an email, as a save and a store would leave it.
    fn note_holding_email(db: &Connection, id: &str, text: &str, email: &[u8]) -> String {
        let hash = crate::commands::attachments::sha256_hex(email);
        crate::commands::email::index_email_text(db, &hash, email).unwrap();
        crate::indexer::update_document_index(
            db,
            id,
            id,
            &crate::indexer::DocumentIndexInput {
                text: text.into(),
                attachment_hashes: vec![hash.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        hash
    }

    #[test]
    fn a_note_is_found_by_what_its_email_says() {
        let db = db();
        note_holding_email(&db, "d1", "See the report", QUARTERLY);

        let hits = search(&db, "pineapple").unwrap();
        assert_eq!(hit_ids(&hits), vec!["d1"]);
        assert_eq!(hits[0].in_email.as_deref(), Some("Quarterly report"));
        assert!(
            hits[0].snippet.contains("\u{2}pineapple\u{3}"),
            "{:?}",
            hits[0].snippet
        );
        assert!(!hits[0].snippet.contains("<b>"), "HTML is reduced to words");
    }

    #[test]
    fn a_note_saying_it_comes_before_one_whose_email_does() {
        let db = db();
        // Said again and again in the email, once in the other note.
        let loud = b"From: a@example.com\r\nSubject: Fruit\r\n\r\n\
pineapple pineapple pineapple pineapple pineapple\r\n";
        add_doc(&db, "d2", "note", "Two", 2);
        note_holding_email(&db, "d1", "nothing here", loud);
        index_text(
            &db,
            "d2",
            "Two",
            "a pineapple, once, in a long sentence about other things",
        );

        let hits = search(&db, "pineapple").unwrap();
        assert_eq!(hit_ids(&hits), vec!["d2", "d1"]);
        assert_eq!(hits[0].in_email, None);
    }

    #[test]
    fn a_note_found_both_ways_is_one_hit_by_its_own_words() {
        let db = db();
        note_holding_email(&db, "d1", "pineapple notes", QUARTERLY);

        let hits = search(&db, "pineapple").unwrap();
        assert_eq!(hit_ids(&hits), vec!["d1"]);
        assert_eq!(hits[0].in_email, None);
    }

    #[test]
    fn a_note_is_not_found_by_an_email_it_no_longer_holds() {
        let db = db();
        note_holding_email(&db, "d1", "See the report", QUARTERLY);
        index_text(&db, "d1", "One", "The report is gone");

        assert!(search(&db, "pineapple").unwrap().is_empty());
    }

    #[test]
    fn a_deleted_note_is_not_found_by_its_email() {
        let db = db();
        note_holding_email(&db, "d1", "See the report", QUARTERLY);
        tombstone_document(&db, "d1", 900).unwrap();

        assert!(search(&db, "pineapple").unwrap().is_empty());
    }

    #[test]
    fn email_hits_respect_the_kind_and_the_limit() {
        let db = db();
        note_holding_email(&db, "d1", "a", QUARTERLY);
        add_doc(&db, "j1", "journal", "2026-11-27", 2);
        note_holding_email(&db, "j1", "b", QUARTERLY);

        let notes = run_search(&db, "pineapple", Some("note"), 10).unwrap();
        assert_eq!(hit_ids(&notes), vec!["d1"]);
        assert_eq!(run_search(&db, "pineapple", None, 1).unwrap().len(), 1);
        assert_eq!(run_search(&db, "pineapple", None, 10).unwrap().len(), 2);
    }

    #[test]
    fn a_recorded_tombstone_is_not_searchable() {
        let db = db();
        insert_tombstone(&db, &tombstone_entry("d2")).unwrap();
        let rows: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM document_search WHERE document_id = 'd2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0);
    }

    // Announcing today's journal on every launch made each peer pull the
    // whole document back, because `onLiveCreated` answers a `doc-created`
    // for a document it has with a `sync-need` carrying an empty state
    // vector. Only an actual change is news.
    #[test]
    fn opening_todays_journal_is_news_only_the_first_time() {
        let db = db();
        assert!(
            upsert_today_journal(&db, "14 Sep 2026", "2026-09-14", 100).unwrap(),
            "the first open creates it"
        );
        assert!(
            !upsert_today_journal(&db, "14 Sep 2026", "2026-09-14", 200).unwrap(),
            "every later open is not"
        );
    }

    #[test]
    fn reviving_a_deleted_journal_is_news_again() {
        let db = db();
        upsert_today_journal(&db, "14 Sep 2026", "2026-09-14", 100).unwrap();
        tombstone_document(&db, "14 Sep 2026", 200).unwrap();

        assert!(
            upsert_today_journal(&db, "14 Sep 2026", "2026-09-14", 300).unwrap(),
            "a revival is exactly what peers need to hear about"
        );

        let (deleted, stamp): (i64, i64) = db
            .query_row(
                "SELECT is_deleted, lifecycle_updated_at FROM documents WHERE id = '14 Sep 2026'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(deleted, 0);
        assert_eq!(stamp, 300, "the revival must outrank the delete");
    }

    // A row we already have belongs to the last-writer-wins path, which this
    // one has no stamp comparison to do correctly.
    #[test]
    fn recording_a_tombstone_never_touches_a_document_we_have() {
        let db = db();
        let mut entry = tombstone_entry("d1");
        entry.title = "Should not appear".to_string();

        assert!(!insert_tombstone(&db, &entry).unwrap());

        let (title, deleted): (String, i64) = db
            .query_row(
                "SELECT title, is_deleted FROM documents WHERE id = 'd1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, "One");
        assert_eq!(deleted, 0);
    }

    /// The pin as `get_document` reads it back, through the shared column list.
    fn pin_of(db: &Connection, id: &str) -> (bool, Option<i64>) {
        let doc = db
            .query_row(
                &format!("SELECT {DOCUMENT_COLUMNS} FROM documents WHERE id = ?1"),
                params![id],
                row_to_document,
            )
            .unwrap();
        (doc.pinned, doc.pinned_updated_at)
    }

    fn position_of(db: &Connection, id: &str) -> Option<String> {
        db.query_row(
            "SELECT pin_position FROM documents WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .unwrap()
    }

    fn pin_move(id: &str, position: &str) -> PinMove {
        PinMove {
            doc_id: id.to_string(),
            position: position.to_string(),
        }
    }

    // What `movePinnedNote` and `ensureDoc` send over IPC, spelled as they spell
    // it. Nothing else crosses from the frontend to these structs in a test,
    // and a name that did not match would fail every move in the real app.
    #[test]
    fn reads_a_position_as_the_frontend_sends_it() {
        let moved: Vec<PinMove> =
            serde_json::from_value(serde_json::json!([{ "docId": "d1", "position": "5" }]))
                .unwrap();
        assert_eq!(moved, vec![pin_move("d1", "5")]);

        let entry: EnsureDocumentRequest = serde_json::from_value(serde_json::json!({
            "docId": "d1",
            "docType": "note",
            "title": "T",
            "createdAt": 1,
            "updatedAt": 1,
            "pinned": true,
            "pinnedUpdatedAt": 2,
            "pinPosition": "5",
        }))
        .unwrap();
        assert_eq!(entry.pin_position.as_deref(), Some("5"));
    }

    #[test]
    fn a_move_stamps_the_pin_and_says_what_it_wrote() {
        let db = db();
        set_pinned(&db, "d1", true, 500).unwrap();

        let written = write_pin_positions(&db, &[pin_move("d1", "5")], 900).unwrap();

        assert_eq!(written, vec![(pin_move("d1", "5"), 900)]);
        assert_eq!(pin_of(&db, "d1"), (true, Some(900)));
        assert_eq!(position_of(&db, "d1"), Some("5".to_string()));
    }

    // The stamp may have come from a peer with a clock ahead of this one, and
    // the move would otherwise be the older word and be undone by the next
    // exchange, as a pin would (ADR 0027, decision 4).
    #[test]
    fn a_move_is_stamped_past_a_stamp_from_a_clock_ahead_of_this_one() {
        let db = db();
        assert!(apply_pin_if_newer(&db, "d1", true, None, 5000).unwrap());

        let written = write_pin_positions(&db, &[pin_move("d1", "5")], 900).unwrap();

        assert_eq!(written[0].1, 5001);
    }

    // Unpinned on another device while it was being dragged here. A position
    // on a note that is not in the list would only come back to confuse it.
    #[test]
    fn a_move_leaves_a_note_that_is_not_pinned_alone() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        set_pinned(&db, "d1", true, 500).unwrap();

        let written =
            write_pin_positions(&db, &[pin_move("d2", "3"), pin_move("d1", "5")], 900).unwrap();

        assert_eq!(written, vec![(pin_move("d1", "5"), 900)]);
        assert_eq!(pin_of(&db, "d2"), (false, None));
        assert_eq!(position_of(&db, "d2"), None);
    }

    #[test]
    fn pinning_again_starts_over_at_the_top() {
        let db = db();
        set_pinned(&db, "d1", true, 500).unwrap();
        write_pin_positions(&db, &[pin_move("d1", "5")], 600).unwrap();

        set_pinned(&db, "d1", false, 700).unwrap();
        assert_eq!(position_of(&db, "d1"), None);

        set_pinned(&db, "d1", true, 800).unwrap();
        assert_eq!(position_of(&db, "d1"), None);
    }

    #[test]
    fn a_peers_position_travels_with_its_pin() {
        let db = db();
        set_pinned(&db, "d1", true, 500).unwrap();

        assert!(apply_pin_if_newer(&db, "d1", true, Some("5"), 600).unwrap());
        assert_eq!(position_of(&db, "d1"), Some("5".to_string()));

        assert!(!apply_pin_if_newer(&db, "d1", true, Some("7"), 550).unwrap());
        assert_eq!(position_of(&db, "d1"), Some("5".to_string()));

        // An unpin says the note has left the list, position and all.
        assert!(apply_pin_if_newer(&db, "d1", false, None, 700).unwrap());
        assert_eq!(position_of(&db, "d1"), None);
    }

    // The reconciler breaks the tie the same way, so two devices that moved a
    // note at one stamp both end up with the later position.
    #[test]
    fn a_tie_on_the_stamp_between_two_positions_goes_to_the_later_one() {
        let db = db();
        assert!(apply_pin_if_newer(&db, "d1", true, Some("5"), 500).unwrap());

        assert!(!apply_pin_if_newer(&db, "d1", true, Some("3"), 500).unwrap());
        assert_eq!(position_of(&db, "d1"), Some("5".to_string()));

        assert!(apply_pin_if_newer(&db, "d1", true, Some("7"), 500).unwrap());
        assert_eq!(position_of(&db, "d1"), Some("7".to_string()));
    }

    // An older build takes a move's stamp and drops its position, so it comes
    // back holding the same stamp and no position. It must not undo the move.
    #[test]
    fn a_pin_with_no_position_does_not_undo_a_move_at_the_same_stamp() {
        let db = db();
        assert!(apply_pin_if_newer(&db, "d1", true, Some("5"), 500).unwrap());

        assert!(!apply_pin_if_newer(&db, "d1", true, None, 500).unwrap());
        assert_eq!(position_of(&db, "d1"), Some("5".to_string()));
    }

    #[test]
    fn pinning_a_note_records_when() {
        let db = db();
        assert_eq!(set_pinned(&db, "d1", true, 900).unwrap(), 900);
        assert_eq!(pin_of(&db, "d1"), (true, Some(900)));

        assert_eq!(set_pinned(&db, "d1", false, 950).unwrap(), 950);
        assert_eq!(
            pin_of(&db, "d1"),
            (false, Some(950)),
            "unpinning is stamped too, or an older pin elsewhere would win"
        );
    }

    // The row's stamp came from a peer whose clock runs an hour ahead. Stamped
    // with this device's clock, the unpin would be older than the pin it
    // undoes, and the next exchange would put the pin back.
    #[test]
    fn a_pin_always_outranks_the_one_it_replaces() {
        let db = db();
        db.execute(
            "UPDATE documents SET pinned = 1, pinned_updated_at = 5000 WHERE id = 'd1'",
            [],
        )
        .unwrap();

        assert_eq!(set_pinned(&db, "d1", false, 900).unwrap(), 5001);
        assert_eq!(pin_of(&db, "d1"), (false, Some(5001)));
    }

    #[test]
    fn a_deleted_note_cannot_be_pinned() {
        let db = db();
        tombstone_document(&db, "d1", 900).unwrap();
        assert!(set_pinned(&db, "d1", true, 950).is_err());
        assert!(set_pinned(&db, "never-heard-of-it", true, 950).is_err());
    }

    #[test]
    fn a_note_can_start_out_pinned() {
        let db = db();
        insert_document(&db, "pinned", "note", "Pinned", true, 100).unwrap();
        insert_document(&db, "plain", "note", "Plain", false, 100).unwrap();

        assert_eq!(pin_of(&db, "pinned"), (true, Some(100)));
        assert_eq!(
            pin_of(&db, "plain"),
            (false, None),
            "a note nobody pinned has no stamp at all"
        );
    }

    // Reviving a journal is `create_document` on an id a tombstone holds. What
    // it revives is the row, pin included; the pin is not creation's to reset.
    #[test]
    fn reviving_a_document_keeps_its_pin() {
        let db = db();
        insert_document(&db, "14 Sep 2026", "journal", "2026-09-14", false, 100).unwrap();
        set_pinned(&db, "14 Sep 2026", true, 150).unwrap();
        tombstone_document(&db, "14 Sep 2026", 200).unwrap();

        insert_document(&db, "14 Sep 2026", "journal", "2026-09-14", false, 300).unwrap();

        assert_eq!(pin_of(&db, "14 Sep 2026"), (true, Some(150)));
    }

    #[test]
    fn the_list_says_which_notes_are_pinned() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        set_pinned(&db, "d2", true, 900).unwrap();

        let listed = query_all_documents(&db).unwrap();
        let pinned = |id: &str| listed.documents.iter().find(|d| d.id == id).unwrap().pinned;
        assert!(pinned("d2"));
        assert!(!pinned("d1"));
    }

    // Backlinks and a tag's page list documents through the same row reader,
    // so their queries have to select the pin too or the reader fails.
    #[test]
    fn every_list_of_documents_carries_the_pin() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        add_link(&db, "d2", "d1");
        add_tag(&db, "d2", "work");
        set_pinned(&db, "d2", true, 900).unwrap();

        write_pin_positions(&db, &[pin_move("d2", "5")], 950).unwrap();

        let position = Some("5".to_string());
        let backlink = &query_backlinks(&db, "d1").unwrap()[0];
        assert!(backlink.pinned);
        assert_eq!(backlink.pin_position, position);
        let tagged = &query_documents_with_tag(&db, "work").unwrap()[0];
        assert!(tagged.pinned);
        assert_eq!(tagged.pin_position, position);
        let listed = query_all_documents(&db).unwrap();
        let row = listed.documents.iter().find(|d| d.id == "d2").unwrap();
        assert_eq!(row.pin_position, position);
    }

    #[test]
    fn a_peers_newer_pin_applies_and_an_older_one_does_not() {
        let db = db();
        set_pinned(&db, "d1", true, 500).unwrap();

        assert!(!apply_pin_if_newer(&db, "d1", false, None, 400).unwrap());
        assert_eq!(pin_of(&db, "d1"), (true, Some(500)));

        assert!(apply_pin_if_newer(&db, "d1", false, None, 600).unwrap());
        assert_eq!(pin_of(&db, "d1"), (false, Some(600)));
    }

    #[test]
    fn a_peers_pin_reaches_a_note_nobody_here_ever_pinned() {
        let db = db();
        assert!(apply_pin_if_newer(&db, "d1", true, None, 1).unwrap());
        assert_eq!(pin_of(&db, "d1"), (true, Some(1)));
    }

    // Two devices that set different pins at one stamp would otherwise each
    // keep their own for good. The reconciler breaks the tie the same way.
    #[test]
    fn a_tie_on_the_stamp_goes_to_pinned() {
        let db = db();
        set_pinned(&db, "d1", false, 500).unwrap();
        assert!(apply_pin_if_newer(&db, "d1", true, None, 500).unwrap());
        assert_eq!(pin_of(&db, "d1"), (true, Some(500)));

        assert!(
            !apply_pin_if_newer(&db, "d1", false, None, 500).unwrap(),
            "and the same tie seen from the other side changes nothing"
        );
        assert!(
            !apply_pin_if_newer(&db, "d1", true, None, 500).unwrap(),
            "nor does hearing the winning pin again"
        );
    }

    #[test]
    fn the_manifest_carries_the_pin() {
        let db = db();
        add_doc(&db, "d2", "note", "Two", 20);
        set_pinned(&db, "d2", true, 900).unwrap();

        let entries = query_sync_state(&db).unwrap();
        let entry = |id: &str| entries.iter().find(|e| e.id == id).unwrap();
        assert!(entry("d2").pinned);
        assert_eq!(entry("d2").pinned_updated_at, Some(900));
        assert!(!entry("d1").pinned);
        assert_eq!(entry("d1").pinned_updated_at, None);
    }

    // An empty note used to report no hash, which reads as "unknown", so every
    // empty journal was exchanged again on every connection (ADR 0033).
    #[test]
    fn an_empty_document_carries_the_empty_hash_and_a_tombstone_none() {
        let db = db();
        add_doc(&db, "empty", "journal", "2026-09-28", 20);
        add_doc(&db, "full", "note", "Full", 30);
        db.execute(
            "UPDATE documents SET crdt_state = x'0102030405', content_hash = x'aabb' WHERE id = 'full'",
            [],
        )
        .unwrap();
        add_doc(&db, "gone", "note", "Gone", 40);
        tombstone_document(&db, "gone", 50).unwrap();

        let entries = query_sync_state(&db).unwrap();
        let entry = |id: &str| entries.iter().find(|e| e.id == id).unwrap();
        let empty = crate::crdt::encode_hash(&crate::crdt::empty_hash());
        assert_eq!(entry("empty").content_hash.as_deref(), Some(empty.as_str()));
        assert_eq!(entry("full").content_hash.as_deref(), Some("qrs="));
        assert_eq!(entry("gone").content_hash, None);
    }

    fn peer_entry(id: &str, pinned: bool, stamp: Option<i64>) -> EnsureDocumentRequest {
        EnsureDocumentRequest {
            doc_id: id.to_string(),
            doc_type: "note".to_string(),
            title: "From a peer".to_string(),
            created_at: 10,
            updated_at: 20,
            title_updated_at: Some(20),
            lifecycle_updated_at: Some(10),
            deleted_at: None,
            pinned,
            pinned_updated_at: stamp,
            pin_position: None,
        }
    }

    // A place in the list arrives with the note, for the same reason.
    #[test]
    fn a_note_first_seen_from_a_peer_arrives_with_its_position() {
        let db = db();
        let entry = EnsureDocumentRequest {
            pin_position: Some("5".to_string()),
            ..peer_entry("d9", true, Some(50))
        };
        ensure_row(&db, &entry).unwrap();

        assert_eq!(position_of(&db, "d9"), Some("5".to_string()));
    }

    // A note pinned on the device that made it must arrive pinned, not turn
    // up unpinned here and wait for a second message to put it right.
    #[test]
    fn a_note_first_seen_from_a_peer_arrives_with_its_pin() {
        let db = db();
        ensure_row(&db, &peer_entry("d2", true, Some(700))).unwrap();
        assert_eq!(pin_of(&db, "d2"), (true, Some(700)));
    }

    #[test]
    fn describing_a_note_this_device_holds_leaves_its_pin_alone() {
        let db = db();
        ensure_row(&db, &peer_entry("d1", true, Some(700))).unwrap();
        assert_eq!(
            pin_of(&db, "d1"),
            (false, None),
            "the pin of a known row is apply_remote_pin's to change"
        );
    }
}
