//! The server end to end: the protocol as a client speaks it, over a stream,
//! against a real database.

use super::access::{Access, Current};
use super::endpoint::Endpoint;
use super::listener::Listener;
use super::page::Page;
use super::server::OyotServer;
use super::tools::Context;
use parking_lot::Mutex;
use rmcp::ServiceExt;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

fn database() -> Arc<Mutex<Connection>> {
    let db = Connection::open_in_memory().unwrap();
    crate::setup_database_tables(&db).unwrap();
    let note = |id: &str, kind: &str, title: &str, body: &str, at: i64| {
        db.execute(
            "INSERT INTO documents (id, type, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, kind, title, at],
        )
        .unwrap();
        db.execute(
            "INSERT INTO document_search (document_id, title, body) VALUES (?1, ?2, ?3)",
            params![id, title, body],
        )
        .unwrap();
    };
    note(
        "n1",
        "note",
        "Kyoto trip",
        "two nights near the river",
        1_000,
    );
    note("n2", "note", "Packing", "see the trip note", 2_000);
    // A journal's title is its day; its id is the day written out.
    note(
        "20 Oct 2026",
        "journal",
        "2026-10-20",
        "wrote the plan",
        3_000,
    );
    db.execute_batch(
        "INSERT INTO document_todos (document_id, ordinal, text, checked, depth) VALUES
             ('n2', 0, 'passport', 1, 0), ('n2', 1, 'charger', 0, 0), ('n2', 2, 'adapter', 0, 1);
         INSERT INTO document_tags (document_id, name) VALUES ('n1', 'travel'), ('n2', 'travel');
         INSERT INTO document_links (source_id, target_id) VALUES ('n2', 'n1');",
    )
    .unwrap();
    Arc::new(Mutex::new(db))
}

/// A page that answers from a table, and remembers what it was asked.
#[derive(Default)]
struct FakePage {
    answers: Mutex<std::collections::HashMap<String, Value>>,
    asked: Mutex<Vec<(String, Value)>>,
}

#[async_trait::async_trait]
impl Page for FakePage {
    async fn ask(&self, method: &str, params: Value) -> Result<Value, String> {
        self.asked.lock().push((method.to_string(), params));
        self.answers
            .lock()
            .get(method)
            .cloned()
            .ok_or_else(|| format!("the page was not expecting {method}"))
    }
}

impl FakePage {
    fn answer(&self, method: &str, value: Value) {
        self.answers.lock().insert(method.to_string(), value);
    }

    fn methods(&self) -> Vec<String> {
        self.asked.lock().iter().map(|(m, _)| m.clone()).collect()
    }
}

struct Setup {
    ctx: Arc<Context>,
    page: Arc<FakePage>,
    fetched: Arc<Mutex<Vec<String>>>,
    data_dir: std::path::PathBuf,
}

fn setup(access: Access) -> Setup {
    let page = Arc::new(FakePage::default());
    let fetched = Arc::new(Mutex::new(Vec::new()));
    let data_dir = std::env::temp_dir().join(format!("oyot-mcp-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(data_dir.join("attachments")).unwrap();
    let ctx = Arc::new(Context {
        db: database(),
        access: Arc::new(Current::new(access)),
        data_dir: data_dir.clone(),
        page: page.clone(),
        fetch_attachment: {
            let fetched = fetched.clone();
            Arc::new(move |hash| fetched.lock().push(hash.to_string()))
        },
    });
    Setup {
        ctx,
        page,
        fetched,
        data_dir,
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

/// A context whose stand-ins nothing looks at. Its data directory is gone
/// as soon as it is made, and none of the tools it serves read one.
fn context(access: Access) -> Arc<Context> {
    setup(access).ctx.clone()
}

/// A client: writes requests as lines, reads responses as lines.
struct Client<S: AsyncRead + AsyncWrite + Unpin> {
    stream: BufReader<S>,
    next_id: u64,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    async fn start(stream: S) -> (Self, Value) {
        let mut client = Client {
            stream: BufReader::new(stream),
            next_id: 0,
        };
        let info = client
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" }
                }),
            )
            .await;
        client
            .send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        (client, info)
    }

    async fn send(&mut self, message: Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.stream
            .get_mut()
            .write_all(line.as_bytes())
            .await
            .unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        loop {
            let mut line = String::new();
            assert!(
                self.stream.read_line(&mut line).await.unwrap() > 0,
                "the server hung up"
            );
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == id {
                return message;
            }
        }
    }

    async fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let response = self
            .request(
                "tools/call",
                json!({ "name": tool, "arguments": arguments }),
            )
            .await;
        response["result"].clone()
    }

    async fn tools(&mut self) -> Vec<String> {
        let response = self.request("tools/list", json!({})).await;
        response["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    }
}

async fn connected(access: Access) -> (Client<tokio::io::DuplexStream>, Value) {
    connected_to(context(access)).await
}

async fn connected_to(ctx: Arc<Context>) -> (Client<tokio::io::DuplexStream>, Value) {
    let (ours, theirs) = tokio::io::duplex(1 << 20);
    tokio::spawn(async move {
        if let Ok(running) = OyotServer::new(ctx).serve(theirs).await {
            let _ = running.waiting().await;
        }
    });
    Client::start(ours).await
}

fn text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn a_client_is_told_who_it_is_talking_to() {
    let (_client, info) = connected(Access::ReadOnly).await;
    assert_eq!(info["result"]["serverInfo"]["name"], "oyot");
    assert!(info["result"]["capabilities"]["tools"].is_object());
    assert!(info["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains("Oyot"));
}

#[tokio::test]
async fn read_only_lists_the_tools_that_read() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    assert_eq!(
        client.tools().await,
        [
            "search_notes",
            "list_notes",
            "read_note",
            "read_notes",
            "get_journal",
            "get_journals",
            "get_outline",
            "list_todos",
            "list_tags",
            "notes_with_tag",
            "get_backlinks",
            "read_attachment"
        ]
    );
}

#[tokio::test]
async fn off_lists_nothing_and_refuses_every_call() {
    let (mut client, _) = connected(Access::Off).await;
    assert!(client.tools().await.is_empty());
    let result = client.call("list_tags", json!({})).await;
    assert_eq!(result["isError"], true);
    assert!(text(&result).contains("off in Oyot's settings"));
}

#[tokio::test]
async fn search_finds_words_in_the_text_and_marks_them() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let result = client
        .call("search_notes", json!({ "query": "river" }))
        .await;
    assert_eq!(result["isError"], false);
    assert!(text(&result).contains("Kyoto trip (note, id n1, updated 1970-01-01)"));
    assert_eq!(result["structuredContent"]["matched"], "all");
    assert_eq!(
        result["structuredContent"]["results"][0]["updated_at"],
        "1970-01-01T00:00:01+00:00"
    );
    assert!(text(&result).contains("**river**"));
    assert_eq!(result["structuredContent"]["results"][0]["id"], "n1");

    let journals = client
        .call(
            "search_notes",
            json!({ "query": "plan", "type": "journal" }),
        )
        .await;
    assert_eq!(
        journals["structuredContent"]["results"][0]["id"],
        "20 Oct 2026"
    );
}

/// A note about courses, to search with a sentence that says more than the
/// note does.
fn with_courses_note(access: Access) -> Arc<Context> {
    let ctx = context(access);
    {
        let db = ctx.db.lock();
        db.execute_batch(
            "INSERT INTO documents (id, type, title, created_at, updated_at)
                 VALUES ('c1', 'note', 'Comparison of Online Courses', 4000, 4000);
             INSERT INTO document_search (document_id, title, body)
                 VALUES ('c1', 'Comparison of Online Courses',
                         'Prices and lengths of the online courses on offer.');
             INSERT INTO document_tags (document_id, name) VALUES ('c1', 'study');",
        )
        .unwrap();
    }
    ctx
}

#[tokio::test]
async fn a_sentence_falls_back_to_any_of_its_words_and_says_so() {
    let (mut client, _) = connected_to(with_courses_note(Access::ReadOnly)).await;
    let result = client
        .call(
            "search_notes",
            json!({ "query": "online courses I want to take" }),
        )
        .await;
    assert_eq!(result["isError"], false);
    assert_eq!(result["structuredContent"]["matched"], "any");
    assert_eq!(result["structuredContent"]["results"][0]["id"], "c1");
    assert!(text(&result).contains("No note has all of these words. These have some of them."));
    assert!(text(&result).contains("Comparison of Online Courses (note, id c1"));
}

#[tokio::test]
async fn a_query_every_word_of_which_matches_does_not_fall_back() {
    let (mut client, _) = connected_to(with_courses_note(Access::ReadOnly)).await;
    let result = client
        .call("search_notes", json!({ "query": "online courses" }))
        .await;
    assert_eq!(result["structuredContent"]["matched"], "all");
    assert!(!text(&result).contains("some of them"));

    // One word is not a sentence: there is nothing to fall back to.
    let none = client
        .call("search_notes", json!({ "query": "zebra" }))
        .await;
    assert_eq!(none["structuredContent"]["results"], json!([]));
    assert_eq!(none["structuredContent"]["matched"], "all");
}

#[tokio::test]
async fn words_in_double_quotes_are_a_phrase() {
    let (mut client, _) = connected_to(with_courses_note(Access::ReadOnly)).await;
    let together = client
        .call("search_notes", json!({ "query": "\"two nights\"" }))
        .await;
    assert_eq!(together["structuredContent"]["results"][0]["id"], "n1");
    let apart = client
        .call("search_notes", json!({ "query": "\"nights two\"" }))
        .await;
    assert_eq!(apart["structuredContent"]["results"], json!([]));
    // A quote left open is not an error.
    let open = client
        .call("search_notes", json!({ "query": "river \"two nights" }))
        .await;
    assert_eq!(open["isError"], false);
    assert_eq!(open["structuredContent"]["results"][0]["id"], "n1");
}

#[tokio::test]
async fn search_can_be_narrowed_to_a_tag() {
    let (mut client, _) = connected_to(with_courses_note(Access::ReadOnly)).await;
    let tagged = client
        .call("search_notes", json!({ "query": "trip", "tag": "#Travel" }))
        .await;
    let ids: Vec<&Value> = tagged["structuredContent"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["id"])
        .collect();
    assert_eq!(ids, ["n1", "n2"]);

    let other = client
        .call("search_notes", json!({ "query": "trip", "tag": "study" }))
        .await;
    assert_eq!(other["structuredContent"]["results"], json!([]));

    let blank = client
        .call("search_notes", json!({ "query": "trip", "tag": "#" }))
        .await;
    assert_eq!(blank["isError"], true);
}

fn hit_ids(result: &Value) -> Vec<String> {
    result["structuredContent"]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn a_search_can_be_limited_to_the_days_notes_changed() {
    let setup = setup(Access::ReadOnly);
    let local = |day: &str, end: bool| super::tools::day_bound(day, end).unwrap();
    {
        let db = setup.ctx.db.lock();
        for (id, ms) in [
            ("n1", local("2026-12-14", false)),
            ("n2", local("2026-12-16", true)),
        ] {
            db.execute(
                "UPDATE documents SET updated_at = ?1 WHERE id = ?2",
                params![ms, id],
            )
            .unwrap();
        }
    }
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let search = |extra: Value| {
        let mut args = json!({ "query": "trip", "type": "note" });
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        args
    };
    let all = client.call("search_notes", search(json!({}))).await;
    assert_eq!(hit_ids(&all), ["n1", "n2"]);
    let after = client
        .call(
            "search_notes",
            search(json!({ "updated_after": "2026-12-15" })),
        )
        .await;
    assert_eq!(hit_ids(&after), ["n2"]);
    let before = client
        .call(
            "search_notes",
            search(json!({ "updated_before": "2026-12-14" })),
        )
        .await;
    assert_eq!(hit_ids(&before), ["n1"]);
    let day = client
        .call(
            "search_notes",
            search(json!({ "updated_after": "2026-12-16", "updated_before": "2026-12-16" })),
        )
        .await;
    assert_eq!(hit_ids(&day), ["n2"]);

    let bad = client
        .call(
            "search_notes",
            search(json!({ "updated_before": "last week" })),
        )
        .await;
    assert_eq!(bad["isError"], true);
    assert!(text(&bad).contains("updated_before"));

    let backwards = client
        .call(
            "search_notes",
            search(json!({ "updated_after": "2026-12-16", "updated_before": "2026-12-14" })),
        )
        .await;
    assert_eq!(backwards["isError"], true);
    assert!(text(&backwards).contains(
        "updated_after (2026-12-16) is after updated_before (2026-12-14). \
         Give the earlier day as updated_after."
    ));
}

#[tokio::test]
async fn the_dates_hold_for_the_fallback_to_any_word() {
    let ctx = with_courses_note(Access::ReadOnly);
    {
        let db = ctx.db.lock();
        db.execute(
            "UPDATE documents SET updated_at = ?1 WHERE id = 'c1'",
            params![super::tools::day_bound("2026-12-10", false).unwrap()],
        )
        .unwrap();
    }
    let (mut client, _) = connected_to(ctx).await;
    let query = "online courses I want to take";
    let outside = client
        .call(
            "search_notes",
            json!({ "query": query, "updated_after": "2026-12-15" }),
        )
        .await;
    assert_eq!(outside["structuredContent"]["results"], json!([]));
    let inside = client
        .call(
            "search_notes",
            json!({ "query": query, "updated_before": "2026-12-10" }),
        )
        .await;
    assert_eq!(hit_ids(&inside), ["c1"]);
    assert_eq!(inside["structuredContent"]["matched"], "any");
}

#[tokio::test]
async fn the_dates_hold_for_a_note_found_by_its_email() {
    let s = setup(Access::ReadOnly);
    with_emails(&s);
    crate::commands::email::index_email_text(&s.ctx.db.lock(), MAIL, EMAIL).unwrap();
    s.ctx
        .db
        .lock()
        .execute(
            "UPDATE documents SET updated_at = ?1 WHERE id = 'n1'",
            params![super::tools::day_bound("2026-12-10", false).unwrap()],
        )
        .unwrap();
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let outside = client
        .call(
            "search_notes",
            json!({ "query": "Revenue", "updated_after": "2026-12-11" }),
        )
        .await;
    assert!(hit_ids(&outside).is_empty(), "{outside}");
    let inside = client
        .call(
            "search_notes",
            json!({ "query": "Revenue", "updated_after": "2026-12-10" }),
        )
        .await;
    assert_eq!(hit_ids(&inside), ["n1"], "{inside}");
    assert_eq!(
        inside["structuredContent"]["results"][0]["in_email"],
        "Quarterly report"
    );
}

#[tokio::test]
async fn notes_are_listed_by_last_change_a_page_at_a_time() {
    let setup = setup(Access::ReadOnly);
    // The older note was changed last, so it leads by default.
    setup
        .ctx
        .db
        .lock()
        .execute("UPDATE documents SET updated_at = 5000 WHERE id = 'n1'", [])
        .unwrap();
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let first = client
        .call("list_notes", json!({ "type": "note", "limit": 1 }))
        .await;
    assert_eq!(first["structuredContent"]["notes"][0]["id"], "n1");
    assert_eq!(first["structuredContent"]["total"], 2);
    assert_eq!(first["structuredContent"]["next_offset"], 1);
    assert!(text(&first).contains("Pass offset 1 for more."));

    let second = client
        .call(
            "list_notes",
            json!({ "type": "note", "limit": 1, "offset": 1 }),
        )
        .await;
    assert_eq!(second["structuredContent"]["notes"][0]["id"], "n2");
    assert_eq!(second["structuredContent"]["next_offset"], Value::Null);

    let created = client
        .call("list_notes", json!({ "type": "note", "sort": "created" }))
        .await;
    assert_eq!(created["structuredContent"]["notes"][0]["id"], "n2");

    let bad = client.call("list_notes", json!({ "sort": "name" })).await;
    assert_eq!(bad["isError"], true);
}

fn ids(result: &Value) -> Vec<String> {
    result["structuredContent"]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn notes_are_filtered_by_the_day_they_changed() {
    let setup = setup(Access::ReadOnly);
    // Local days, built with the parser the tool uses.
    let local = |day: &str, end: bool| super::tools::day_bound(day, end).unwrap();
    {
        let db = setup.ctx.db.lock();
        for (id, ms) in [
            ("n1", local("2026-12-14", false)),
            ("n2", local("2026-12-16", true)),
        ] {
            db.execute(
                "UPDATE documents SET updated_at = ?1 WHERE id = ?2",
                params![ms, id],
            )
            .unwrap();
        }
    }
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let after = client
        .call(
            "list_notes",
            json!({ "type": "note", "updated_after": "2026-12-15" }),
        )
        .await;
    assert_eq!(ids(&after), ["n2"]);
    let before = client
        .call(
            "list_notes",
            json!({ "type": "note", "updated_before": "2026-12-14" }),
        )
        .await;
    assert_eq!(ids(&before), ["n1"]);
    let both = client
        .call(
            "list_notes",
            json!({ "type": "note", "updated_after": "2026-12-14", "updated_before": "2026-12-16" }),
        )
        .await;
    assert_eq!(ids(&both), ["n2", "n1"]);
    let time = client
        .call(
            "list_notes",
            json!({ "type": "note", "updated_after": "2030-01-01T00:00:00Z" }),
        )
        .await;
    assert!(ids(&time).is_empty());

    let bad = client
        .call("list_notes", json!({ "updated_after": "last week" }))
        .await;
    assert_eq!(bad["isError"], true);
    assert!(text(&bad).contains("updated_after"));
    assert!(text(&bad).contains("YYYY-MM-DD"));
}

#[tokio::test]
async fn todos_carry_what_toggle_todo_will_need() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let open = client.call("list_todos", json!({ "checked": false })).await;
    assert_eq!(
        open["structuredContent"]["todos"],
        json!([
            { "note_id": "n2", "note_title": "Packing", "note_type": "note", "ordinal": 1, "text": "charger", "checked": false, "depth": 0 },
            { "note_id": "n2", "note_title": "Packing", "note_type": "note", "ordinal": 2, "text": "adapter", "checked": false, "depth": 1 }
        ])
    );
    assert!(text(&open)
        .contains("## Packing (id n2)\n- [ ] charger (ordinal 1)\n  - [ ] adapter (ordinal 2)\n"));
}

/// Journals on three days, with tags in a task's text and on a journal.
fn with_planned_tasks(setup: &Setup) {
    let db = setup.ctx.db.lock();
    for day in ["2026-12-14", "2026-12-16", "2026-12-18"] {
        db.execute(
            "INSERT INTO documents (id, type, title, created_at, updated_at) VALUES (?1, 'journal', ?1, 1, 1)",
            params![day],
        )
        .unwrap();
    }
    db.execute_batch(
        "INSERT INTO document_todos (document_id, ordinal, text, checked, depth) VALUES
             ('2026-12-14', 0, 'old chore #travel', 0, 0), ('2026-12-14', 1, 'old done', 1, 0),
             ('2026-12-16', 0, 'today chore', 0, 0),
             ('2026-12-18', 0, 'later chore', 0, 0),
             ('n1', 0, 'book trains', 0, 0);
         INSERT INTO document_tags (document_id, name) VALUES ('2026-12-16', 'travel');",
    )
    .unwrap();
}

fn todo_texts(result: &Value) -> Vec<String> {
    result["structuredContent"]["todos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["text"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn open_tasks_up_to_a_day_are_one_call() {
    let setup = setup(Access::ReadOnly);
    with_planned_tasks(&setup);
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let due = client
        .call(
            "list_todos",
            json!({ "checked": false, "to": "2026-12-16" }),
        )
        .await;
    assert_eq!(todo_texts(&due), ["today chore", "old chore #travel"]);

    let range = client
        .call(
            "list_todos",
            json!({ "from": "2026-12-15", "to": "2026-12-18" }),
        )
        .await;
    assert_eq!(todo_texts(&range), ["later chore", "today chore"]);

    let from = client
        .call("list_todos", json!({ "from": "2026-12-18" }))
        .await;
    assert_eq!(todo_texts(&from), ["later chore"]);

    let bad = client.call("list_todos", json!({ "to": "today" })).await;
    assert_eq!(bad["isError"], true);
    assert!(text(&bad).contains("YYYY-MM-DD"));
}

#[tokio::test]
async fn tasks_are_picked_by_type() {
    let setup = setup(Access::ReadOnly);
    with_planned_tasks(&setup);
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let notes = client
        .call("list_todos", json!({ "type": "note", "checked": false }))
        .await;
    assert_eq!(todo_texts(&notes), ["charger", "adapter", "book trains"]);
    let journals = client
        .call("list_todos", json!({ "type": "journal", "checked": true }))
        .await;
    assert_eq!(todo_texts(&journals), ["old done"]);
}

#[tokio::test]
async fn a_tag_picks_tasks_that_name_it_and_tasks_in_notes_that_carry_it() {
    let setup = setup(Access::ReadOnly);
    with_planned_tasks(&setup);
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    // n1 and n2 carry travel, so all their tasks match. The journal on the
    // 16th carries it too, but that says nothing of its tasks: only the
    // task on the 14th names it.
    let tagged = client.call("list_todos", json!({ "tag": "#Travel" })).await;
    let texts = todo_texts(&tagged);
    assert_eq!(texts.len(), 5, "{texts:?}");
    assert!(texts.contains(&"old chore #travel".to_string()));
    assert!(texts.contains(&"book trains".to_string()));
    assert!(texts.contains(&"passport".to_string()));
    assert!(!texts.contains(&"today chore".to_string()));

    let empty = client.call("list_todos", json!({ "tag": " # " })).await;
    assert_eq!(empty["isError"], true);
}

#[tokio::test]
async fn tasks_are_listed_a_page_at_a_time() {
    let setup = setup(Access::ReadOnly);
    with_planned_tasks(&setup);
    let (mut client, _) = connected_to(setup.ctx.clone()).await;
    let first = client
        .call("list_todos", json!({ "type": "journal", "limit": 2 }))
        .await;
    assert_eq!(first["structuredContent"]["total"], 4);
    assert_eq!(first["structuredContent"]["next_offset"], 2);
    assert!(text(&first).contains("2 of 4 shown. Pass offset 2 for more."));
    let rest = client
        .call(
            "list_todos",
            json!({ "type": "journal", "limit": 2, "offset": 2 }),
        )
        .await;
    assert_eq!(todo_texts(&rest).len(), 2);
    assert_eq!(rest["structuredContent"]["next_offset"], Value::Null);
}

#[tokio::test]
async fn tags_and_links_are_answered_from_the_index() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let tags = client.call("list_tags", json!({})).await;
    assert_eq!(text(&tags), "- #travel (2 notes)\n");

    let tagged = client
        .call("notes_with_tag", json!({ "tag": "#Travel" }))
        .await;
    assert_eq!(
        tagged["structuredContent"]["notes"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let links = client.call("get_backlinks", json!({ "id": "n1" })).await;
    assert_eq!(links["structuredContent"]["notes"][0]["id"], "n2");

    let missing = client.call("get_backlinks", json!({ "id": "nope" })).await;
    assert_eq!(missing["isError"], true);
    assert!(text(&missing).contains("no note with id"));
}

#[tokio::test]
async fn a_bad_call_is_an_error_the_assistant_can_read() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let unknown = client.call("delete_everything", json!({})).await;
    assert_eq!(unknown["isError"], true);
    let bad = client.call("search_notes", json!({ "query": 3 })).await;
    assert_eq!(text(&bad), "query must be a string.");
}

#[cfg(unix)]
#[tokio::test]
async fn the_socket_serves_clients_and_changing_the_setting_ends_their_sessions() {
    let id = uuid::Uuid::new_v4().simple().to_string();
    let dir = std::path::Path::new("/tmp").join(format!("oyot-mcp-{}", &id[..12]));
    std::fs::create_dir_all(&dir).unwrap();
    let endpoint = Endpoint::in_dir(&dir);
    let Endpoint::Socket(path) = &endpoint;
    let path = path.clone();

    let listener = Listener::start(endpoint, context(Access::ReadOnly)).unwrap();
    let stream = tokio::net::UnixStream::connect(&path).await.unwrap();
    let (mut client, info) = Client::start(stream).await;
    assert_eq!(info["result"]["serverInfo"]["name"], "oyot");
    assert_eq!(client.tools().await.len(), 12);
    assert_eq!(listener.connected(), 1);

    listener.drop_sessions();
    let mut line = String::new();
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        client.stream.read_line(&mut line),
    )
    .await
    .expect("the session ends");
    assert_eq!(read.unwrap(), 0, "the server hung up");

    // The count follows, a moment after the client sees the hang-up.
    for _ in 0..100 {
        if listener.connected() == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(listener.connected(), 0);

    // A new client is still welcome.
    let stream = tokio::net::UnixStream::connect(&path).await.unwrap();
    let (_client, info) = Client::start(stream).await;
    assert_eq!(info["result"]["serverInfo"]["name"], "oyot");

    listener.stop();
    assert!(!path.exists(), "stopping removes the socket");
    let _ = std::fs::remove_dir_all(dir);
}

// --- the tools that need the page -------------------------------------------

const HASH: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MISSING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ORPHAN: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

/// The start of a PNG of `w` by `h`: all the header reader looks at.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.extend([8, 6, 0, 0, 0]);
    b
}

/// An image stored for note n1, as `bytes`, and one n1 embeds that this
/// device does not have, and one held that no note embeds.
fn with_images(setup: &Setup, bytes: &[u8]) {
    std::fs::write(setup.data_dir.join("attachments/a.png"), bytes).unwrap();
    std::fs::write(setup.data_dir.join("attachments/c.png"), bytes).unwrap();
    let db = setup.ctx.db.lock();
    db.execute(
        "INSERT INTO attachments (hash, mime_type, local_path, is_fully_downloaded, created_at)
         VALUES (?1, 'image/png', 'attachments/a.png', 1, 0),
                (?2, 'image/png', NULL, 0, 0),
                (?3, 'image/png', 'attachments/c.png', 1, 0)",
        params![HASH, MISSING, ORPHAN],
    )
    .unwrap();
    db.execute(
        "INSERT INTO document_attachments (document_id, hash) VALUES ('n1', ?1), ('n1', ?2)",
        params![HASH, MISSING],
    )
    .unwrap();
}

fn rendered(markdown: &str) -> Value {
    json!({
        "markdown": markdown,
        "revision": "rev-1",
        "images": [
            { "ref": HASH, "kind": "attachment", "alt": "A cat" },
            { "ref": MISSING, "kind": "attachment", "alt": null },
            { "ref": "1", "kind": "inline", "alt": null }
        ]
    })
}

#[tokio::test]
async fn a_note_is_read_as_markdown_with_its_revision_and_images() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(10, 10));
    s.page
        .answer("readNote", rendered("# Trip\n\ntwo nights\n"));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client.call("read_note", json!({ "id": "n1" })).await;
    assert_eq!(result["isError"], false, "{result}");
    let shown = text(&result);
    assert!(
        shown.starts_with("Title: Kyoto trip\nId: n1 (note)\n"),
        "{shown}"
    );
    assert!(shown.contains("Revision: rev-1\n"));
    assert!(shown.contains(&format!(
        "- oyot-attachment://{HASH} \"A cat\" (image/png)\n"
    )));
    assert!(shown.contains(&format!(
        "- oyot-attachment://{MISSING} (image/png, not on this device yet)\n"
    )));
    assert!(
        shown.contains("- oyot-inline-image://1 (inline; give read_attachment this note's id)\n")
    );
    assert!(shown.ends_with("---\n\n# Trip\n\ntwo nights\n"));
    assert_eq!(result["structuredContent"]["revision"], "rev-1");
    assert_eq!(result["structuredContent"]["images"][1]["available"], false);
    assert_eq!(s.page.asked.lock()[0].1, json!({ "docId": "n1" }));
}

#[tokio::test]
async fn a_note_says_its_tags_pin_links_and_backlinks() {
    let s = setup(Access::ReadOnly);
    {
        let db = s.ctx.db.lock();
        db.execute_batch(
            "INSERT INTO documents (id, type, title, created_at, updated_at, is_deleted)
                 VALUES ('gone', 'note', 'Old plan', 1, 1, 1);
             UPDATE documents SET pinned = 1 WHERE id = 'n2';
             INSERT INTO document_tags (document_id, name) VALUES ('n2', 'asia');
             INSERT INTO document_links (source_id, target_id) VALUES ('n2', 'gone'), ('gone', 'n2');",
        )
        .unwrap();
    }
    s.page.answer("readNote", rendered("x\n"));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client.call("read_note", json!({ "id": "n2" })).await;
    let shown = text(&result);
    assert!(shown.contains("Tags: asia, travel\nPinned\nLinks to: Kyoto trip (n1)\n"));
    assert!(!shown.contains("Linked from"), "{shown}");
    let data = &result["structuredContent"];
    assert_eq!(data["tags"], json!(["asia", "travel"]));
    assert_eq!(data["pinned"], true);
    assert_eq!(
        data["links"],
        json!([{ "id": "n1", "title": "Kyoto trip" }])
    );
    assert_eq!(data["backlinks"], 0);

    let result = client.call("read_note", json!({ "id": "n1" })).await;
    assert!(text(&result).contains("Linked from 1 (see get_backlinks)\n"));
    assert_eq!(result["structuredContent"]["backlinks"], 1);
}

#[tokio::test]
async fn a_note_with_no_connections_leaves_them_out_of_the_text() {
    let s = setup(Access::ReadOnly);
    s.page.answer("readNote", rendered("x\n"));
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call("read_note", json!({ "id": "20 Oct 2026" }))
        .await;
    let shown = text(&result);
    for word in ["Tags:", "Pinned", "Links to:", "Linked from"] {
        assert!(!shown.contains(word), "{shown}");
    }
    let data = &result["structuredContent"];
    assert_eq!(data["tags"], json!([]));
    assert_eq!(data["pinned"], false);
    assert_eq!(data["links"], json!([]));
    assert_eq!(data["backlinks"], 0);
}

#[tokio::test]
async fn a_note_that_does_not_exist_is_not_asked_of_the_page() {
    let s = setup(Access::ReadOnly);
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client.call("read_note", json!({ "id": "nope" })).await;
    assert_eq!(result["isError"], true);
    assert!(s.page.methods().is_empty());
}

#[tokio::test]
async fn several_notes_are_read_in_the_order_asked_and_a_missing_one_is_listed() {
    let s = setup(Access::ReadOnly);
    s.page.answer("readNote", rendered("# Trip\n"));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_notes", json!({ "ids": ["n2", "nope", "n1"] }))
        .await;
    assert_eq!(result["isError"], false, "{result}");
    let data = &result["structuredContent"];
    assert_eq!(data["notes"][0]["id"], "n2");
    assert_eq!(data["notes"][1]["id"], "n1");
    assert_eq!(data["notes"][1]["revision"], "rev-1");
    assert_eq!(data["missing"], json!(["nope"]));
    assert_eq!(data["left_out"], json!([]));
    let shown = text(&result);
    assert!(shown.contains("Title: Packing\nId: n2 (note)\n"), "{shown}");
    assert!(shown.contains("Title: Kyoto trip\nId: n1 (note)\n"));
    assert!(shown.contains("No note has the id \"nope\""));
    // The missing one was never asked of the page.
    assert_eq!(s.page.methods().len(), 2);
}

#[tokio::test]
async fn a_note_asked_for_twice_is_read_once_and_the_answer_says_so() {
    let s = setup(Access::ReadOnly);
    s.page.answer("readNote", rendered("# Trip\n"));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_notes", json!({ "ids": ["n1", "n2", "n1", "n1"] }))
        .await;
    let data = &result["structuredContent"];
    assert_eq!(data["notes"].as_array().unwrap().len(), 2);
    assert_eq!(data["repeated"], json!(["n1"]));
    assert!(text(&result).contains("Asked for more than once and read once: \"n1\"."));
    assert_eq!(s.page.methods().len(), 2);
}

#[tokio::test]
async fn read_notes_refuses_no_ids_too_many_and_the_wrong_kind() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let eleven: Vec<String> = (0..11).map(|n| format!("n{n}")).collect();
    for ids in [
        json!([]),
        json!(eleven),
        json!("n1"),
        json!(["n1", 2]),
        Value::Null,
    ] {
        let result = client.call("read_notes", json!({ "ids": ids })).await;
        assert_eq!(result["isError"], true, "{ids}");
    }
    let result = client.call("read_notes", json!({})).await;
    assert_eq!(result["isError"], true);
    let result = client.call("read_notes", json!({ "ids": [] })).await;
    assert!(text(&result).contains("1 to 10"), "{}", text(&result));
}

#[tokio::test]
async fn notes_share_one_budget_and_the_ones_that_do_not_fit_are_left_out() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readNote",
        json!({ "markdown": "x".repeat(120_000), "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_notes", json!({ "ids": ["n1", "n2", "20 Oct 2026"] }))
        .await;
    let data = &result["structuredContent"];
    assert_eq!(data["notes"].as_array().unwrap().len(), 1);
    assert_eq!(data["left_out"], json!(["n2", "20 Oct 2026"]));
    assert!(text(&result).contains("Left out, because this answer is full: \"n2\""));
}

#[tokio::test]
async fn a_very_long_note_is_cut_short_and_says_so() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readNote",
        json!({ "markdown": "é".repeat(150_000), "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client.call("read_note", json!({ "id": "n1" })).await;
    assert_eq!(result["structuredContent"]["truncated"], true);
    assert!(text(&result).contains("[Cut short: the note is 300 KB"));
}

fn headings() -> Value {
    json!([
        { "level": 1, "text": "Trip", "occurrence": 1 },
        { "level": 2, "text": "Ideas", "occurrence": 1 },
        { "level": 2, "text": "Ideas", "occurrence": 2 }
    ])
}

#[tokio::test]
async fn an_outline_lists_the_headings_with_what_each_section_holds() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "outline",
        json!({
            "revision": "rev-1",
            "bytes": 900,
            "opening": { "bytes": 40, "open_tasks": 1 },
            "headings": [
                { "level": 1, "text": "Trip", "occurrence": 1, "open_tasks": 2, "bytes": 800 },
                { "level": 2, "text": "Ideas", "occurrence": 1, "open_tasks": 0, "bytes": 300 },
                { "level": 2, "text": "Ideas", "occurrence": 2, "open_tasks": 1, "bytes": 90 }
            ]
        }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client.call("get_outline", json!({ "id": "n1" })).await;
    assert_eq!(result["isError"], false, "{result}");
    let shown = text(&result);
    assert!(shown.starts_with("Outline of Kyoto trip (id n1, note). Revision: rev-1. 900 bytes"));
    assert!(shown.contains("Before the first heading: 40 bytes, 1 open task\n"));
    assert!(shown.contains("# Trip - 800 bytes, 2 open tasks\n"));
    assert!(shown.contains("## Ideas (occurrence 1) - 300 bytes, 0 open tasks\n"));
    assert!(shown.contains("## Ideas (occurrence 2) - 90 bytes, 1 open task\n"));
    let data = &result["structuredContent"];
    assert_eq!(data["revision"], "rev-1");
    assert_eq!(data["opening"], json!({ "bytes": 40, "open_tasks": 1 }));
    assert_eq!(data["headings"][2]["occurrence"], 2);
    assert_eq!(data["headings"][1]["bytes"], 300);
    assert_eq!(s.page.asked.lock()[0].1, json!({ "docId": "n1" }));

    let missing = client.call("get_outline", json!({ "id": "nope" })).await;
    assert_eq!(missing["isError"], true);
    assert_eq!(s.page.methods(), ["outline"]);
}

#[tokio::test]
async fn one_section_is_read_under_the_notes_header_and_revision() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readSection",
        json!({
            "status": "found",
            "markdown": "## Ideas\n\nramen\n",
            "revision": "rev-9",
            "images": [{ "ref": "1", "kind": "inline", "alt": null }],
            "heading": { "level": 2, "text": "Ideas", "occurrence": 2 }
        }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call(
            "read_note",
            json!({ "id": "n1", "heading": "## ideas", "occurrence": 2 }),
        )
        .await;
    assert_eq!(result["isError"], false, "{result}");
    let shown = text(&result);
    assert!(
        shown.starts_with("Title: Kyoto trip\nId: n1 (note)\n"),
        "{shown}"
    );
    assert!(shown.contains("Revision: rev-9\n"));
    assert!(shown.contains("Section: ## Ideas (occurrence 2), not the whole note."));
    assert!(
        shown.contains("- oyot-inline-image://1 (inline; give read_attachment this note's id)\n")
    );
    assert!(shown.ends_with("---\n\n## Ideas\n\nramen\n"));
    let data = &result["structuredContent"];
    assert_eq!(data["revision"], "rev-9");
    assert_eq!(data["markdown"], "## Ideas\n\nramen\n");
    assert_eq!(data["section"]["occurrence"], 2);
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "docId": "n1", "heading": "## ideas", "occurrence": 2 })
    );
}

#[tokio::test]
async fn a_heading_that_is_unknown_or_unclear_is_refused_with_the_headings() {
    let s = setup(Access::ReadOnly);
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    s.page.answer(
        "readSection",
        json!({ "status": "unknown", "headings": headings() }),
    );
    let unknown = client
        .call("read_note", json!({ "id": "n1", "heading": "Plans" }))
        .await;
    assert_eq!(unknown["isError"], true);
    let shown = text(&unknown);
    assert!(shown.starts_with("There is no heading \"Plans\" in this note. Its headings are:\n"));
    assert!(shown.contains("# Trip\n## Ideas (occurrence 1)\n## Ideas (occurrence 2)\n"));

    s.page.answer(
        "readSection",
        json!({ "status": "ambiguous", "count": 2, "headings": headings() }),
    );
    let ambiguous = client
        .call("read_note", json!({ "id": "n1", "heading": "Ideas" }))
        .await;
    assert!(text(&ambiguous).starts_with(
        "\"Ideas\" is the heading of 2 sections. Say which with occurrence, from 1 to 2."
    ));

    s.page.answer(
        "readSection",
        json!({ "status": "occurrence", "count": 1, "headings": [] }),
    );
    let beyond = client
        .call(
            "read_note",
            json!({ "id": "n1", "heading": "Trip", "occurrence": 3 }),
        )
        .await;
    assert_eq!(
        text(&beyond),
        "There is only 1 \"Trip\" heading, so there is no occurrence 3. The note has no headings."
    );

    let zero = client
        .call(
            "read_note",
            json!({ "id": "n1", "heading": "Trip", "occurrence": 0 }),
        )
        .await;
    assert_eq!(zero["isError"], true);
    assert!(text(&zero).contains("occurrence must be a whole number from 1"));
}

#[tokio::test]
async fn a_journal_is_found_by_its_day() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readNote",
        json!({ "markdown": "wrote the plan\n", "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let found = client
        .call("get_journal", json!({ "date": "2026-10-20" }))
        .await;
    assert!(
        text(&found).contains("Id: 20 Oct 2026 (journal)"),
        "{found}"
    );

    let none = client
        .call("get_journal", json!({ "date": "2026-10-21" }))
        .await;
    assert_eq!(none["isError"], false);
    assert_eq!(none["structuredContent"]["found"], false);

    let bad = client
        .call("get_journal", json!({ "date": "yesterday" }))
        .await;
    assert_eq!(text(&bad), "date must be a day, as YYYY-MM-DD.");
}

fn add_journal(s: &Setup, day: &str) {
    let id = super::notes::journal_id(day).unwrap();
    s.ctx
        .db
        .lock()
        .execute(
            "INSERT INTO documents (id, type, title, created_at, updated_at) VALUES (?1, 'journal', ?2, 1, 1)",
            params![id, day],
        )
        .unwrap();
}

#[tokio::test]
async fn a_journal_is_today_s_when_no_day_is_given() {
    let s = setup(Access::ReadOnly);
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();

    let none = client.call("get_journal", json!({})).await;
    assert_eq!(none["isError"], false);
    assert_eq!(
        text(&none),
        format!("There is no journal for {today} (today).\n")
    );
    assert_eq!(none["structuredContent"]["date"], today);

    add_journal(&s, &today);
    s.page.answer(
        "readNote",
        json!({ "markdown": "today\n", "revision": "r", "images": [] }),
    );
    let found = client.call("get_journal", json!({})).await;
    assert_eq!(found["structuredContent"]["date"], today);
    assert_eq!(found["structuredContent"]["markdown"], "today\n");
}

#[tokio::test]
async fn a_range_of_journals_is_read_with_its_gaps_named() {
    let s = setup(Access::ReadOnly);
    add_journal(&s, "2026-10-21");
    s.page.answer(
        "readNote",
        json!({ "markdown": "wrote the plan\n", "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call(
            "get_journals",
            json!({ "from": "2026-10-19", "to": "2026-10-22" }),
        )
        .await;
    assert_eq!(result["isError"], false);
    let data = &result["structuredContent"];
    assert_eq!(data["journals"][0]["date"], "2026-10-20");
    assert_eq!(data["journals"][0]["id"], "20 Oct 2026");
    assert_eq!(data["journals"][1]["date"], "2026-10-21");
    assert_eq!(data["missing"], json!(["2026-10-19", "2026-10-22"]));
    let shown = text(&result);
    assert!(shown.contains("=== 2026-10-20 (id: 20 Oct 2026, revision: r) ==="));
    assert!(shown.contains("No journal for: 2026-10-19, 2026-10-22."));
}

#[tokio::test]
async fn a_range_of_journals_has_limits() {
    let s = setup(Access::ReadOnly);
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let long = client
        .call(
            "get_journals",
            json!({ "from": "2026-01-01", "to": "2026-02-01" }),
        )
        .await;
    assert_eq!(long["isError"], true);
    assert!(text(&long).contains("32 days; at most 31"));

    let backwards = client
        .call(
            "get_journals",
            json!({ "from": "2026-10-22", "to": "2026-10-20" }),
        )
        .await;
    assert_eq!(backwards["isError"], true);
    assert!(text(&backwards).contains("is after to"));
    assert!(s.page.methods().is_empty());
}

#[tokio::test]
async fn a_day_range_given_backwards_is_refused_by_the_list_tools() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let todos = client
        .call(
            "list_todos",
            json!({ "from": "2026-12-18", "to": "2026-12-15" }),
        )
        .await;
    assert_eq!(todos["isError"], true);
    assert_eq!(
        text(&todos),
        "from (2026-12-18) is after to (2026-12-15). Give the earlier day as from."
    );
    let notes = client
        .call(
            "list_notes",
            json!({ "updated_after": "2026-12-18", "updated_before": "2026-12-15" }),
        )
        .await;
    assert_eq!(notes["isError"], true);
    assert!(text(&notes).contains(
        "updated_after (2026-12-18) is after updated_before (2026-12-15). \
         Give the earlier day as updated_after."
    ));
    let same_day = client
        .call(
            "list_notes",
            json!({ "updated_after": "2026-12-15", "updated_before": "2026-12-15" }),
        )
        .await;
    assert_eq!(same_day["isError"], false);
}

#[tokio::test]
async fn journals_share_one_budget_and_the_rest_are_left_out() {
    let s = setup(Access::ReadOnly);
    add_journal(&s, "2026-10-21");
    add_journal(&s, "2026-10-22");
    s.page.answer(
        "readNote",
        json!({ "markdown": "a".repeat(150_000), "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call(
            "get_journals",
            json!({ "from": "2026-10-20", "to": "2026-10-22" }),
        )
        .await;
    let data = &result["structuredContent"];
    assert_eq!(data["journals"].as_array().unwrap().len(), 2);
    assert_eq!(data["journals"][0]["truncated"], false);
    assert_eq!(data["journals"][1]["truncated"], true);
    assert_eq!(data["left_out"], json!(["2026-10-22"]));
    assert!(text(&result).contains("Read them with get_journal."));
}

#[tokio::test]
async fn a_small_image_goes_straight_from_rust() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(800, 600));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call(
            "read_attachment",
            json!({ "ref": format!("oyot-attachment://{HASH}") }),
        )
        .await;
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(result["content"][2]["type"], "image");
    assert_eq!(result["content"][2]["mimeType"], "image/png");
    assert_eq!(result["structuredContent"]["width"], 800);
    assert!(s.page.methods().is_empty(), "the page was not needed");
}

#[tokio::test]
async fn a_large_image_is_redrawn_by_the_page() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(4032, 3024));
    s.page.answer(
        "prepareImage",
        json!({ "ok": true, "mime": "image/jpeg", "base64": "AAAA", "width": 1568, "height": 1176, "scaled": true, "firstFrameOnly": false }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client.call("read_attachment", json!({ "ref": HASH })).await;
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(result["content"][2]["mimeType"], "image/jpeg");
    assert!(text(&result).contains("1568x1176, scaled down to fit"));
    let asked = s.page.asked.lock();
    assert_eq!(asked[0].0, "prepareImage");
    assert_eq!(asked[0].1["mime"], "image/png");
    assert_eq!(asked[0].1["maxBytes"], 700_000);
}

#[tokio::test]
async fn an_image_not_here_yet_is_asked_for_from_other_devices() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(10, 10));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_attachment", json!({ "ref": MISSING }))
        .await;
    assert_eq!(result["isError"], true);
    assert!(text(&result).contains("not on this device yet"));
    assert_eq!(*s.fetched.lock(), vec![MISSING.to_string()]);
}

#[tokio::test]
async fn an_image_no_note_holds_is_not_served() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(10, 10));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_attachment", json!({ "ref": ORPHAN }))
        .await;
    assert_eq!(result["isError"], true);
    assert!(text(&result).contains("No note holds"));
    assert!(s.fetched.lock().is_empty());
}

#[tokio::test]
async fn an_inline_image_is_read_out_of_its_note_by_the_page() {
    let s = setup(Access::ReadOnly);
    use base64::Engine;
    let small = base64::engine::general_purpose::STANDARD.encode(png(16, 16));
    s.page.answer(
        "inlineImage",
        json!({ "mime": "image/png", "base64": small }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let without = client
        .call("read_attachment", json!({ "ref": "oyot-inline-image://1" }))
        .await;
    assert_eq!(
        text(&without),
        "An inline image needs note_id, the note it is in."
    );

    let result = client
        .call(
            "read_attachment",
            json!({ "ref": "oyot-inline-image://1", "note_id": "n1" }),
        )
        .await;
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "docId": "n1", "id": "1" })
    );
}

#[tokio::test]
async fn a_note_can_bring_its_images_with_it() {
    let s = setup(Access::ReadOnly);
    with_images(&s, &png(10, 10));
    use base64::Engine;
    let small = base64::engine::general_purpose::STANDARD.encode(png(16, 16));
    s.page.answer("readNote", rendered("![A cat](x)\n"));
    s.page.answer(
        "inlineImage",
        json!({ "mime": "image/png", "base64": small }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_note", json!({ "id": "n1", "include_images": true }))
        .await;
    let content = result["content"].as_array().unwrap();
    let images: Vec<&Value> = content.iter().filter(|c| c["type"] == "image").collect();
    assert_eq!(images.len(), 2, "the held one and the inline one");
    assert!(text(&result).contains("[Images not included: image 2: "));
    assert!(content[1]["text"]
        .as_str()
        .unwrap()
        .starts_with("Image 1: oyot-attachment://"));
}

// --- the tools that write ---------------------------------------------------

#[tokio::test]
async fn read_only_offers_no_tool_that_writes_and_refuses_one() {
    let s = setup(Access::ReadOnly);
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    assert!(!client.tools().await.contains(&"edit_note".to_string()));
    let refused = client
        .call("append_to_note", json!({ "id": "n1", "markdown": "x" }))
        .await;
    assert_eq!(refused["isError"], true);
    assert!(s.page.methods().is_empty());
}

#[tokio::test]
async fn read_write_offers_the_tools_that_write_and_none_that_delete() {
    let (mut client, _) = connected(Access::ReadWrite).await;
    let tools = client.tools().await;
    assert_eq!(tools.len(), 20);
    for name in [
        "create_note",
        "create_note_from_html",
        "edit_note",
        "replace_in_note",
        "append_to_note",
        "append_to_journal",
        "rename_note",
        "toggle_todo",
    ] {
        assert!(tools.contains(&name.to_string()), "{name}");
    }
    assert!(!tools.iter().any(|t| t.contains("delete")));
}

#[tokio::test]
async fn an_edit_is_passed_on_and_its_new_revision_returned() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "editNote",
        json!({ "status": "changed", "revision": "rev-2", "blocks": 1 }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "edit_note",
            json!({ "id": "n1", "markdown": "new\n", "revision": "rev-1" }),
        )
        .await;
    assert_eq!(text(&result), "Saved, 1 block changed. Revision: rev-2\n");
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "docId": "n1", "markdown": "new\n", "revision": "rev-1", "acceptFormattingLoss": false })
    );
}

#[tokio::test]
async fn an_edit_from_a_stale_revision_comes_back_with_the_note_as_it_is() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "editNote",
        json!({ "status": "conflict", "revision": "rev-3", "markdown": "typed meanwhile\n" }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "edit_note",
            json!({ "id": "n1", "markdown": "new\n", "revision": "rev-1" }),
        )
        .await;
    assert_eq!(result["isError"], true);
    assert!(text(&result).contains("at revision rev-3"));
    assert!(text(&result).ends_with("typed meanwhile\n"));
}

#[tokio::test]
async fn an_edit_that_would_lose_formatting_says_what_and_where() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "editNote",
        json!({ "status": "lossy", "lossy": [{ "index": 2, "markdown": "| a |\n| --- |", "losses": ["a table's column widths"] }] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "edit_note",
            json!({ "id": "n1", "markdown": "x\n", "revision": "r" }),
        )
        .await;
    assert_eq!(result["isError"], true);
    let shown = text(&result);
    assert!(shown
        .contains("- block 3, which would lose a table's column widths:\n    | a |\n    | --- |"));
    assert!(shown.contains("accept_formatting_loss: true"));
}

#[tokio::test]
async fn a_replacement_is_passed_on_and_says_how_much_changed() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "replaceInNote",
        json!({ "status": "changed", "revision": "rev-2", "blocks": 1, "replaced": 2 }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "replace_in_note",
            json!({ "id": "n1", "old_text": "a", "new_text": "", "replace_all": true }),
        )
        .await;
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(
        text(&result),
        "Saved, 2 passages replaced, 1 block changed. Revision: rev-2\n"
    );
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({
            "docId": "n1", "oldText": "a", "newText": "",
            "replaceAll": true, "acceptFormattingLoss": false
        })
    );
}

#[tokio::test]
async fn a_replacement_that_cannot_be_made_says_what_to_do() {
    let s = setup(Access::ReadWrite);
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let args = json!({ "id": "n1", "old_text": "a", "new_text": "b" });

    s.page
        .answer("replaceInNote", json!({ "status": "not_found" }));
    let missing = client.call("replace_in_note", args.clone()).await;
    assert_eq!(missing["isError"], true);
    assert!(text(&missing).contains("not in the note"));

    s.page.answer(
        "replaceInNote",
        json!({ "status": "ambiguous", "count": 3 }),
    );
    let many = client.call("replace_in_note", args.clone()).await;
    assert_eq!(many["isError"], true);
    assert!(text(&many).contains("appears 3 times"));
    assert!(text(&many).contains("replace_all: true"));

    s.page.answer(
        "replaceInNote",
        json!({ "status": "lossy", "lossy": [{ "index": 0, "markdown": "| a |", "losses": ["a table's column widths"] }] }),
    );
    let lossy = client.call("replace_in_note", args).await;
    assert_eq!(lossy["isError"], true);
    assert!(text(&lossy).contains("- block 1, which would lose a table's column widths"));
    assert!(text(&lossy).contains("accept_formatting_loss: true"));

    let empty = client
        .call(
            "replace_in_note",
            json!({ "id": "n1", "old_text": "", "new_text": "b" }),
        )
        .await;
    assert_eq!(empty["isError"], true);
    assert_eq!(s.page.asked.lock().len(), 3);
}

#[tokio::test]
async fn a_journal_is_made_for_a_day_that_has_none_before_it_is_added_to() {
    let s = setup(Access::ReadWrite);
    s.page
        .answer("createJournal", json!({ "id": "21 Oct 2026" }));
    s.page.answer(
        "appendNote",
        json!({ "status": "changed", "revision": "r" }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let existing = client
        .call(
            "append_to_journal",
            json!({ "date": "2026-10-20", "markdown": "- a" }),
        )
        .await;
    assert_eq!(existing["isError"], false, "{existing}");
    let missing = client
        .call(
            "append_to_journal",
            json!({ "date": "2026-10-21", "markdown": "- b" }),
        )
        .await;
    assert_eq!(missing["isError"], false, "{missing}");
    assert_eq!(existing["structuredContent"]["created"], false);
    assert_eq!(missing["structuredContent"]["created"], true);
    assert!(text(&missing).starts_with("Made the journal for 2026-10-21 and added to it."));
    assert!(!text(&existing).contains("Made the journal"));

    let asked = s.page.asked.lock();
    assert_eq!(
        asked[0].1,
        json!({ "docId": "20 Oct 2026", "markdown": "- a" })
    );
    assert_eq!(asked[1].0, "createJournal");
    assert_eq!(asked[1].1, json!({ "date": "2026-10-21" }));
    assert_eq!(
        asked[2].1,
        json!({ "docId": "21 Oct 2026", "markdown": "- b" })
    );
}

#[tokio::test]
async fn an_append_can_go_under_a_heading_and_a_heading_not_found_writes_nothing() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "appendNote",
        json!({ "status": "changed", "revision": "rev-3" }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let added = client
        .call(
            "append_to_note",
            json!({ "id": "n1", "markdown": "- x", "under_heading": "Ideas", "occurrence": 2 }),
        )
        .await;
    assert_eq!(added["isError"], false, "{added}");
    assert_eq!(text(&added), "Added to n1, under Ideas. Revision: rev-3\n");
    assert_eq!(added["structuredContent"]["revision"], "rev-3");
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "docId": "n1", "markdown": "- x", "underHeading": "Ideas", "occurrence": 2 })
    );

    s.page.answer(
        "appendNote",
        json!({ "status": "ambiguous", "count": 2, "headings": headings() }),
    );
    let refused = client
        .call(
            "append_to_note",
            json!({ "id": "n1", "markdown": "- x", "under_heading": "Ideas" }),
        )
        .await;
    assert_eq!(refused["isError"], true);
    assert!(text(&refused).contains("\"Ideas\" is the heading of 2 sections"));
    assert!(text(&refused).contains("## Ideas (occurrence 2)\n"));

    // Without a heading the request is what it was before.
    s.page.answer(
        "appendNote",
        json!({ "status": "changed", "revision": "rev-4" }),
    );
    client
        .call("append_to_note", json!({ "id": "n1", "markdown": "- y" }))
        .await;
    assert_eq!(
        s.page.asked.lock()[2].1,
        json!({ "docId": "n1", "markdown": "- y" })
    );
}

#[tokio::test]
async fn a_journal_cannot_be_renamed_and_a_note_needs_a_title() {
    let s = setup(Access::ReadWrite);
    s.page
        .answer("renameNote", json!({ "title": "Kyoto, again" }));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let journal = client
        .call(
            "rename_note",
            json!({ "id": "20 Oct 2026", "title": "Mine" }),
        )
        .await;
    assert_eq!(journal["isError"], true);
    let blank = client
        .call("rename_note", json!({ "id": "n1", "title": "   " }))
        .await;
    assert_eq!(text(&blank), "A title cannot be empty.");
    let renamed = client
        .call(
            "rename_note",
            json!({ "id": "n1", "title": "Kyoto, again" }),
        )
        .await;
    assert_eq!(text(&renamed), "Renamed Kyoto trip to Kyoto, again.\n");
    assert_eq!(s.page.methods(), ["renameNote"]);
}

#[tokio::test]
async fn a_task_that_moved_is_not_ticked_and_the_tasks_are_shown() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "toggleTodo",
        json!({ "status": "moved", "todos": [{ "ordinal": 0, "text": "charger", "checked": false, "depth": 0 }] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "toggle_todo",
            json!({ "note_id": "n2", "ordinal": 1, "text": "charger", "checked": true }),
        )
        .await;
    assert_eq!(result["isError"], true);
    assert!(text(&result).ends_with("- [ ] charger (ordinal 0)\n"));

    let missing = client
        .call(
            "toggle_todo",
            json!({ "note_id": "n2", "text": "x", "checked": true }),
        )
        .await;
    assert_eq!(text(&missing), "ordinal is required.");
}

#[tokio::test]
async fn a_new_note_is_made_by_the_page() {
    let s = setup(Access::ReadWrite);
    s.page
        .answer("createNote", json!({ "id": "new-1", "revision": "r1" }));
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "create_note",
            json!({ "title": " Ideas ", "markdown": "one\n" }),
        )
        .await;
    assert_eq!(text(&result), "Created Ideas (id new-1). Revision: r1\n");
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "title": "Ideas", "markdown": "one\n" })
    );
}

#[tokio::test]
async fn a_page_becomes_a_note_and_what_will_not_show_is_said() {
    let s = setup(Access::ReadWrite);
    s.page.answer(
        "createNoteFromHtml",
        json!({
            "id": "new-1", "revision": "r1", "tooLong": true,
            "losses": { "scripts": true, "outside": true, "imagesKeptAsText": 1, "leftOut": 2 }
        }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call(
            "create_note_from_html",
            json!({ "title": " Report ", "html": "<p>hi</p>" }),
        )
        .await;
    let said = text(&result);
    assert!(said.starts_with("Created Report (id new-1). Revision: r1\n"));
    assert!(said.contains("scripts, which do not run"), "{said}");
    assert!(said.contains("1 image is outside the page"), "{said}");
    assert_eq!(
        result["structuredContent"]["warnings"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        s.page.asked.lock()[0].1,
        json!({ "title": "Report", "html": "<p>hi</p>", "mode": "page" })
    );
}

#[tokio::test]
async fn a_page_that_cannot_be_a_note_is_refused_before_the_page_is_asked() {
    let s = setup(Access::ReadWrite);
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    for (args, why) in [
        (json!({ "title": "x", "html": "  " }), "empty"),
        (
            json!({ "title": "x", "html": "x".repeat(1_000_001) }),
            "at most 1000 KB",
        ),
        (json!({ "title": "x", "html": "a\0b" }), "NUL"),
        (
            json!({ "title": "x", "html": "a", "mode": "app" }),
            "editable",
        ),
        (json!({ "title": " ", "html": "a" }), "title"),
    ] {
        let refused = client.call("create_note_from_html", args).await;
        assert_eq!(refused["isError"], true);
        assert!(text(&refused).contains(why), "{}", text(&refused));
    }
    assert!(s.page.methods().is_empty());
}

// --- emails ----------------------------------------------------------------

const MAIL: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
const MAIL_MISSING: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
const MAIL_ORPHAN: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";

const EMAIL: &[u8] = b"From: Ana <ana@example.com>\r\n\
To: Bo <bo@example.com>\r\n\
Subject: Quarterly report\r\n\
Date: Tue, 3 Nov 2026 09:12:00 +0000\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"m\"\r\n\
\r\n\
--m\r\n\
Content-Type: text/html\r\n\
\r\n\
<p>Revenue <b>grew</b>.</p><script>steal()</script>\r\n\
--m\r\n\
Content-Type: application/pdf; name=\"report.pdf\"\r\n\
Content-Disposition: attachment; filename=\"report.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
JVBERi0xLjQ=\r\n\
--m--\r\n";

/// An email stored for note n1, one n1 holds that this device does not have,
/// and one held that no note holds.
fn with_emails(setup: &Setup) {
    std::fs::write(setup.data_dir.join("attachments/d.eml"), EMAIL).unwrap();
    std::fs::write(setup.data_dir.join("attachments/f.eml"), EMAIL).unwrap();
    let db = setup.ctx.db.lock();
    db.execute(
        "INSERT INTO attachments (hash, mime_type, local_path, is_fully_downloaded, created_at)
         VALUES (?1, 'message/rfc822', 'attachments/d.eml', 1, 0),
                (?2, 'message/rfc822', NULL, 0, 0),
                (?3, 'message/rfc822', 'attachments/f.eml', 1, 0)",
        params![MAIL, MAIL_MISSING, MAIL_ORPHAN],
    )
    .unwrap();
    db.execute(
        "INSERT INTO document_attachments (document_id, hash) VALUES ('n1', ?1), ('n1', ?2)",
        params![MAIL, MAIL_MISSING],
    )
    .unwrap();
}

#[tokio::test]
async fn an_email_is_read_as_text() {
    let s = setup(Access::ReadOnly);
    with_emails(&s);
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call(
            "read_attachment",
            json!({ "ref": format!("oyot-attachment://{MAIL}") }),
        )
        .await;
    assert_eq!(result["isError"], false, "{result}");
    let shown = text(&result);
    assert!(shown.starts_with(&format!("Email oyot-attachment://{MAIL}\nSubject: Quarterly report\nFrom: Ana <ana@example.com>\nTo: Bo <bo@example.com>\n")), "{shown}");
    assert!(shown.contains("Revenue grew."), "{shown}");
    assert!(
        !shown.contains("<p>") && !shown.contains("<b>"),
        "markup is reduced to words: {shown}"
    );
    assert!(
        shown.contains("- report.pdf (application/pdf, 8 bytes)"),
        "{shown}"
    );
    assert_eq!(result["structuredContent"]["kind"], "email");
    assert_eq!(
        result["structuredContent"]["files"][0]["name"],
        "report.pdf"
    );
    assert!(
        result["content"]
            .as_array()
            .unwrap()
            .iter()
            .all(|block| block["type"] == "text"),
        "an email is not sent as an image"
    );
    assert!(s.page.methods().is_empty(), "the page was not needed");
}

#[tokio::test]
async fn an_email_not_here_yet_is_asked_for_and_one_no_note_holds_is_not_read() {
    let s = setup(Access::ReadOnly);
    with_emails(&s);
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let missing = client
        .call("read_attachment", json!({ "ref": MAIL_MISSING }))
        .await;
    assert_eq!(missing["isError"], true);
    assert!(text(&missing).contains("not on this device yet"));
    assert_eq!(*s.fetched.lock(), vec![MAIL_MISSING.to_string()]);

    let orphan = client
        .call("read_attachment", json!({ "ref": MAIL_ORPHAN }))
        .await;
    assert_eq!(orphan["isError"], true);
    assert!(text(&orphan).contains("No note holds the email"));
}

// --- what the tool list says about each tool -------------------------------

/// Whether `data` fits `schema`, for the keywords `schemas` uses: type (one
/// or several), properties, required, items and enum. Extra properties are
/// fine, as the schemas allow them.
fn fits(schema: &Value, data: &Value, at: &str) -> Result<(), String> {
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
        if !allowed.contains(data) {
            return Err(format!("{at}: {data} is not one of {allowed:?}"));
        }
    }
    if let Some(types) = schema.get("type") {
        let names: Vec<&str> = match types {
            Value::String(one) => vec![one.as_str()],
            other => other
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap())
                .collect(),
        };
        let matches = |name: &str| match name {
            "object" => data.is_object(),
            "array" => data.is_array(),
            "string" => data.is_string(),
            "boolean" => data.is_boolean(),
            "integer" => data.is_i64() || data.is_u64(),
            "null" => data.is_null(),
            other => panic!("the checker does not know the type {other}"),
        };
        if !names.iter().any(|name| matches(name)) {
            return Err(format!("{at}: {data} is not {names:?}"));
        }
    }
    if let (Some(fields), Some(object)) = (schema.get("properties"), data.as_object()) {
        for name in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = name.as_str().unwrap();
            if !object.contains_key(name) {
                return Err(format!("{at}: {name} is missing"));
            }
        }
        for (name, value) in object {
            if let Some(field) = fields.get(name) {
                fits(field, value, &format!("{at}.{name}"))?;
            }
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), data.as_array()) {
        for (n, item) in list.iter().enumerate() {
            fits(items, item, &format!("{at}[{n}]"))?;
        }
    }
    Ok(())
}

#[test]
fn the_checker_catches_what_it_is_for() {
    let schema = json!({
        "type": "object",
        "properties": { "n": { "type": ["integer", "null"] }, "k": { "enum": ["a"] } },
        "required": ["n"]
    });
    assert!(fits(&schema, &json!({ "n": null, "extra": 1 }), "x").is_ok());
    assert!(fits(&schema, &json!({}), "x").is_err());
    assert!(fits(&schema, &json!({ "n": "1" }), "x").is_err());
    assert!(fits(&schema, &json!({ "n": 1, "k": "b" }), "x").is_err());
}

/// The tool definitions a client was given, by name.
async fn defined<S: AsyncRead + AsyncWrite + Unpin>(client: &mut Client<S>) -> Vec<Value> {
    let response = client.request("tools/list", json!({})).await;
    response["result"]["tools"].as_array().unwrap().clone()
}

fn schema_of(tools: &[Value], name: &str) -> Value {
    let tool = tools.iter().find(|t| t["name"] == name).unwrap();
    tool["outputSchema"].clone()
}

#[tokio::test]
async fn every_tool_has_a_title_and_reaches_only_the_users_notes() {
    let (mut client, _) = connected(Access::ReadWrite).await;
    let tools = defined(&mut client).await;
    // Every tool, whenever it was added, is built to reach only the notes.
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(tool["annotations"]["openWorldHint"], false, "{name}");
    }
    // Each tool has a title and, unless it can send an image, a schema. A
    // tool added later fails here until it has both.
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        assert!(
            tool["title"].as_str().is_some_and(|t| !t.is_empty()),
            "{name}"
        );
        // The tools that can send an image declare no schema.
        let images = ["read_note", "get_journal", "read_attachment"].contains(&name);
        assert_eq!(tool.get("outputSchema").is_some(), !images, "{name}");
    }
}

#[tokio::test]
async fn what_a_read_tool_returns_fits_its_schema() {
    let s = setup(Access::ReadOnly);
    with_planned_tasks(&s);
    s.page.answer(
        "readNote",
        json!({ "markdown": "a day\n", "revision": "rev-1", "images": [] }),
    );
    s.page.answer(
        "outline",
        json!({
            "revision": "rev-1",
            "bytes": 900,
            "opening": null,
            "headings": [
                { "level": 1, "text": "Trip", "occurrence": 1, "open_tasks": 2, "bytes": 800 }
            ]
        }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let tools = defined(&mut client).await;
    let calls = [
        ("search_notes", json!({ "query": "river" })),
        ("search_notes", json!({ "query": "nothing-matches-this" })),
        ("list_notes", json!({ "limit": 2 })),
        ("list_notes", json!({})),
        ("list_todos", json!({})),
        ("list_tags", json!({})),
        ("notes_with_tag", json!({ "tag": "travel" })),
        ("get_backlinks", json!({ "id": "n1" })),
        (
            "get_journals",
            json!({ "from": "2026-12-13", "to": "2026-12-16" }),
        ),
        (
            "get_journals",
            json!({ "from": "2026-12-01", "to": "2026-12-02" }),
        ),
        ("get_outline", json!({ "id": "n1" })),
        ("read_notes", json!({ "ids": ["n1", "n2", "nope"] })),
    ];
    for (tool, args) in calls {
        let result = client.call(tool, args).await;
        assert_eq!(result["isError"], false, "{tool}: {result}");
        fits(&schema_of(&tools, tool), &result["structuredContent"], tool).unwrap();
    }
}

#[tokio::test]
async fn a_search_hit_in_an_email_names_its_subject_in_snake_case() {
    let s = setup(Access::ReadOnly);
    with_emails(&s);
    crate::commands::email::index_email_text(&s.ctx.db.lock(), MAIL, EMAIL).unwrap();
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let result = client
        .call("search_notes", json!({ "query": "Revenue" }))
        .await;
    let hit = &result["structuredContent"]["results"][0];
    assert_eq!(hit["in_email"], "Quarterly report", "{result}");
    assert!(hit.get("inEmail").is_none());
    assert!(text(&result).contains("in an attached email"));
}

#[tokio::test]
async fn what_a_write_tool_returns_fits_its_schema() {
    let s = setup(Access::ReadWrite);
    s.page
        .answer("createNote", json!({ "id": "new-1", "revision": "r1" }));
    s.page.answer(
        "createNoteFromHtml",
        json!({
            "id": "new-1", "revision": "r1", "tooLong": false,
            "losses": { "scripts": true, "outside": false, "imagesKeptAsText": 0, "leftOut": 0 }
        }),
    );
    s.page.answer(
        "editNote",
        json!({ "status": "changed", "revision": "rev-2", "blocks": 3 }),
    );
    s.page.answer(
        "appendNote",
        json!({ "status": "changed", "revision": "r" }),
    );
    s.page
        .answer("renameNote", json!({ "title": "Kyoto, again" }));
    s.page
        .answer("createJournal", json!({ "id": "25 Oct 2026" }));
    s.page.answer("toggleTodo", json!({ "status": "changed" }));
    s.page.answer(
        "replaceInNote",
        json!({ "status": "changed", "revision": "rev-2", "blocks": 1, "replaced": 2 }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;
    let tools = defined(&mut client).await;

    let calls = [
        (
            "replace_in_note",
            json!({ "id": "n1", "old_text": "a", "new_text": "b" }),
        ),
        ("create_note", json!({ "title": "Ideas" })),
        (
            "create_note_from_html",
            json!({ "title": "Report", "html": "<p>hi</p>" }),
        ),
        (
            "edit_note",
            json!({ "id": "n1", "markdown": "new\n", "revision": "rev-1" }),
        ),
        ("append_to_note", json!({ "id": "n1", "markdown": "x" })),
        (
            "append_to_journal",
            json!({ "date": "2026-10-20", "markdown": "x" }),
        ),
        (
            "append_to_journal",
            json!({ "date": "2026-10-25", "markdown": "x" }),
        ),
        (
            "rename_note",
            json!({ "id": "n1", "title": "Kyoto, again" }),
        ),
        (
            "toggle_todo",
            json!({ "note_id": "n2", "ordinal": 1, "text": "charger", "checked": true }),
        ),
    ];
    for (tool, args) in calls {
        let result = client.call(tool, args).await;
        assert_eq!(result["isError"], false, "{tool}: {result}");
        fits(&schema_of(&tools, tool), &result["structuredContent"], tool).unwrap();
    }
}

#[tokio::test]
async fn resources_list_notes_and_journals_newest_first() {
    let (mut client, info) = connected(Access::ReadOnly).await;
    assert!(info["result"]["capabilities"]["resources"].is_object());
    assert!(info["result"]["capabilities"]["resources"]["subscribe"].is_null());

    let listed = client.request("resources/list", json!({})).await;
    let resources = listed["result"]["resources"].as_array().unwrap();
    let uris: Vec<&str> = resources
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();
    assert_eq!(
        uris,
        [
            "oyot://note/20%20Oct%202026",
            "oyot://note/n2",
            "oyot://note/n1"
        ]
    );
    assert_eq!(resources[0]["name"], "2026-10-20");
    assert_eq!(resources[0]["title"], "2026-10-20");
    assert_eq!(resources[2]["name"], "Kyoto trip");
    assert_eq!(resources[2]["mimeType"], "text/markdown");
    assert_eq!(
        resources[2]["annotations"]["lastModified"],
        "1970-01-01T00:00:01+00:00"
    );
    assert!(listed["result"]["nextCursor"].is_null());
}

#[tokio::test]
async fn resources_are_listed_a_page_at_a_time() {
    let s = setup(Access::ReadOnly);
    {
        let db = s.ctx.db.lock();
        for n in 0..120 {
            db.execute(
                "INSERT INTO documents (id, type, title, created_at, updated_at) VALUES (?1, 'note', ?1, 10000, ?2)",
                params![format!("bulk-{n:03}"), 10_000 + n],
            )
            .unwrap();
        }
    }
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let first = client.request("resources/list", json!({})).await;
    assert_eq!(first["result"]["resources"].as_array().unwrap().len(), 100);
    assert_eq!(first["result"]["resources"][0]["name"], "bulk-119");
    let cursor = first["result"]["nextCursor"].as_str().unwrap().to_string();

    let second = client
        .request("resources/list", json!({ "cursor": cursor }))
        .await;
    // 20 bulk notes and the 3 from the fixture.
    assert_eq!(second["result"]["resources"].as_array().unwrap().len(), 23);
    assert!(second["result"]["nextCursor"].is_null());

    let bad = client
        .request("resources/list", json!({ "cursor": "x" }))
        .await;
    assert!(bad["error"]["message"]
        .as_str()
        .unwrap()
        .contains("not a cursor"));
}

#[tokio::test]
async fn resource_templates_name_both_addresses() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    let listed = client.request("resources/templates/list", json!({})).await;
    let templates: Vec<&str> = listed["result"]["resourceTemplates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["uriTemplate"].as_str().unwrap())
        .collect();
    assert_eq!(templates, ["oyot://note/{id}", "oyot://journal/{date}"]);
}

#[tokio::test]
async fn a_note_is_read_by_its_address() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readNote",
        json!({ "markdown": "two nights\n", "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let read = client
        .request("resources/read", json!({ "uri": "oyot://note/n1" }))
        .await;
    let content = &read["result"]["contents"][0];
    assert_eq!(content["uri"], "oyot://note/n1");
    assert_eq!(content["mimeType"], "text/markdown");
    let shown = content["text"].as_str().unwrap();
    assert!(
        shown.starts_with("Title: Kyoto trip\nId: n1 (note)\n"),
        "{shown}"
    );
    assert!(shown.ends_with("two nights\n"), "{shown}");
}

#[tokio::test]
async fn a_journal_is_read_by_an_encoded_id_or_by_its_day() {
    let s = setup(Access::ReadOnly);
    s.page.answer(
        "readNote",
        json!({ "markdown": "wrote the plan\n", "revision": "r", "images": [] }),
    );
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    for uri in ["oyot://note/20%20Oct%202026", "oyot://journal/2026-10-20"] {
        let read = client
            .request("resources/read", json!({ "uri": uri }))
            .await;
        let content = &read["result"]["contents"][0];
        assert_eq!(content["uri"], uri);
        assert!(
            content["text"]
                .as_str()
                .unwrap()
                .contains("Id: 20 Oct 2026 (journal)"),
            "{read}"
        );
    }
    assert!(s
        .page
        .asked
        .lock()
        .iter()
        .all(|(_, params)| params["docId"] == "20 Oct 2026"));
}

#[tokio::test]
async fn an_unknown_resource_is_a_not_found_error_that_says_why() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    for (uri, why) in [
        ("oyot://note/nope", "there is no note with that id"),
        (
            "oyot://journal/2020-01-01",
            "there is no journal for that day",
        ),
        ("oyot://journal/soon", "date must be a day"),
        ("file:///etc/passwd", "Oyot offers oyot://note/<id>"),
    ] {
        let read = client
            .request("resources/read", json!({ "uri": uri }))
            .await;
        assert_eq!(read["error"]["code"], -32002, "{read}");
        let message = read["error"]["message"].as_str().unwrap();
        assert!(message.contains(uri) && message.contains(why), "{message}");
    }
}

#[tokio::test]
async fn the_data_says_what_only_the_text_said() {
    let s = setup(Access::ReadWrite);
    with_emails(&s);
    s.page.answer(
        "editNote",
        json!({ "status": "changed", "revision": "rev-2", "blocks": 2 }),
    );
    s.page
        .answer("renameNote", json!({ "title": "Kyoto, again" }));
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let edit = client
        .call(
            "edit_note",
            json!({ "id": "n1", "markdown": "new\n", "revision": "rev-1" }),
        )
        .await;
    assert_eq!(edit["structuredContent"]["blocks"], 2);

    let renamed = client
        .call(
            "rename_note",
            json!({ "id": "n1", "title": "Kyoto, again" }),
        )
        .await;
    assert_eq!(renamed["structuredContent"]["previous_title"], "Kyoto trip");

    let email = client.call("read_attachment", json!({ "ref": MAIL })).await;
    let body = email["structuredContent"]["body"].as_str().unwrap();
    assert!(body.contains("Revenue grew."), "{body}");
}

#[tokio::test]
async fn off_offers_no_resources_and_refuses_reads() {
    let (mut client, _) = connected(Access::Off).await;
    let listed = client.request("resources/list", json!({})).await;
    assert!(listed["result"]["resources"].as_array().unwrap().is_empty());
    let templates = client.request("resources/templates/list", json!({})).await;
    assert!(templates["result"]["resourceTemplates"]
        .as_array()
        .unwrap()
        .is_empty());
    let read = client
        .request("resources/read", json!({ "uri": "oyot://note/n1" }))
        .await;
    assert!(read["error"]["message"]
        .as_str()
        .unwrap()
        .contains("off in Oyot's settings"));
}

#[tokio::test]
async fn read_write_offers_resources_too() {
    let (mut client, _) = connected(Access::ReadWrite).await;
    let listed = client.request("resources/list", json!({})).await;
    assert_eq!(listed["result"]["resources"].as_array().unwrap().len(), 3);
}

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    async fn prompts(&mut self) -> Vec<String> {
        let response = self.request("prompts/list", json!({})).await;
        response["result"]["prompts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap().to_string())
            .collect()
    }

    async fn prompt(&mut self, name: &str, arguments: Value) -> Value {
        self.request(
            "prompts/get",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }
}

fn prompt_text(reply: &Value) -> String {
    reply["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn error_message(reply: &Value) -> String {
    reply["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn the_instructions_carry_todays_date_and_how_journals_are_named() {
    let (_client, info) = connected(Access::ReadOnly).await;
    let instructions = info["result"]["instructions"].as_str().unwrap();
    let today = chrono::Local::now();
    assert!(instructions.contains(&today.format("%Y-%m-%d").to_string()));
    assert!(instructions.contains(&format!("UTC{}", today.format("%:z"))));
    assert!(instructions.contains("YYYY-MM-DD"));
    assert!(instructions.contains(&today.format("%-d %b %Y").to_string()));
    assert!(instructions.contains("oyot://note/<id>"));
    assert!(instructions.len() < 1_500, "{}", instructions.len());
    assert!(!instructions.contains('\u{2014}'));
}

#[tokio::test]
async fn the_instructions_point_to_the_tools_that_save_work_at_every_access_level() {
    for access in [Access::ReadOnly, Access::ReadWrite] {
        let (_client, info) = connected(access).await;
        let instructions = info["result"]["instructions"].as_str().unwrap();
        for name in [
            "read_notes",
            "get_journals",
            "get_outline",
            "list_todos",
            "replace_in_note",
            "edit_note",
        ] {
            assert!(instructions.contains(name), "{name}");
        }
        // What needs write access says so.
        assert!(instructions.contains("With write access, use replace_in_note"));
    }
}

#[tokio::test]
async fn prompts_follow_the_access_level() {
    let (mut client, info) = connected(Access::ReadOnly).await;
    assert!(info["result"]["capabilities"]["prompts"].is_object());
    assert_eq!(
        client.prompts().await,
        ["daily_review", "weekly_review", "find_notes"]
    );
    let (mut client, _) = connected(Access::ReadWrite).await;
    assert_eq!(
        client.prompts().await,
        ["daily_review", "weekly_review", "find_notes", "capture"]
    );
    let (mut client, _) = connected(Access::Off).await;
    assert!(client.prompts().await.is_empty());
}

#[tokio::test]
async fn a_prompt_names_its_steps_and_tools() {
    let (mut client, _) = connected(Access::ReadWrite).await;
    let reply = client
        .prompt("daily_review", json!({ "date": "2026-10-20" }))
        .await;
    assert_eq!(reply["result"]["messages"][0]["role"], "user");
    let body = prompt_text(&reply);
    assert!(body.contains("2026-10-20") && body.contains("get_journal"));
    assert!(body.contains("list_todos(checked: false, to: 2026-10-20)"));

    // A week starts on its Monday: 2026-10-20 is a Tuesday.
    let reply = client
        .prompt("weekly_review", json!({ "week_of": "2026-10-20" }))
        .await;
    let body = prompt_text(&reply);
    assert!(body.contains("2026-10-19 to 2026-10-25") && body.contains("get_journals"));
    assert!(body.contains("from: 2026-10-19, to: 2026-10-25"));
    assert!(body.contains("list_todos(checked: false, to: 2026-10-25)"));

    let reply = client
        .prompt("find_notes", json!({ "topic": "Kyoto" }))
        .await;
    let body = prompt_text(&reply);
    assert!(body.contains("Kyoto") && body.contains("search_notes") && body.contains("read_notes"));

    let reply = client.prompt("capture", json!({ "text": "buy tea" })).await;
    let body = prompt_text(&reply);
    assert!(body.contains("buy tea") && body.contains("append_to_journal"));
}

#[tokio::test]
async fn a_prompt_without_its_argument_or_with_a_bad_one_is_refused() {
    let (mut client, _) = connected(Access::ReadWrite).await;
    let reply = client.prompt("find_notes", json!({})).await;
    assert!(error_message(&reply).contains("topic"));
    let reply = client.prompt("capture", json!({ "text": "  " })).await;
    assert!(error_message(&reply).contains("text"));
    let reply = client
        .prompt("daily_review", json!({ "date": "yesterday" }))
        .await;
    assert!(error_message(&reply).contains("YYYY-MM-DD"));
    // The day is optional.
    let reply = client.prompt("daily_review", json!({})).await;
    assert!(!prompt_text(&reply).is_empty());
}

#[tokio::test]
async fn an_unknown_prompt_or_one_the_access_level_does_not_offer_is_refused() {
    let (mut client, _) = connected(Access::ReadOnly).await;
    for name in ["no_such_prompt", "capture"] {
        let reply = client.prompt(name, json!({ "text": "x" })).await;
        assert!(error_message(&reply).contains("no prompt"));
    }
    let (mut client, _) = connected(Access::Off).await;
    let reply = client.prompt("find_notes", json!({ "topic": "x" })).await;
    assert!(reply["error"].is_object());
}

#[tokio::test]
async fn a_section_says_its_notes_tags_pin_links_and_backlinks() {
    let s = setup(Access::ReadOnly);
    {
        let db = s.ctx.db.lock();
        db.execute_batch(
            "UPDATE documents SET pinned = 1 WHERE id = 'n2';
             INSERT INTO document_tags (document_id, name) VALUES ('n2', 'asia');",
        )
        .unwrap();
    }
    let found = json!({
        "status": "found",
        "markdown": "## Ideas\n\nramen\n",
        "revision": "rev-9",
        "images": [],
        "heading": { "level": 2, "text": "Ideas", "occurrence": 1 }
    });
    s.page.answer("readSection", found.clone());
    let (mut client, _) = connected_to(s.ctx.clone()).await;

    let result = client
        .call("read_note", json!({ "id": "n2", "heading": "Ideas" }))
        .await;
    assert_eq!(result["isError"], false, "{result}");
    let shown = text(&result);
    assert!(shown.contains("Tags: asia, travel\nPinned\nLinks to: Kyoto trip (n1)\n"));
    let data = &result["structuredContent"];
    assert_eq!(data["tags"], json!(["asia", "travel"]));
    assert_eq!(data["pinned"], true);
    assert_eq!(
        data["links"],
        json!([{ "id": "n1", "title": "Kyoto trip" }])
    );
    assert_eq!(data["backlinks"], 0);
    assert_eq!(data["section"]["text"], "Ideas");

    s.page.answer("readSection", found);
    let result = client
        .call("read_note", json!({ "id": "n1", "heading": "Ideas" }))
        .await;
    assert!(text(&result).contains("Linked from 1 (see get_backlinks)\n"));
    assert_eq!(result["structuredContent"]["backlinks"], 1);
}

#[tokio::test]
async fn the_tool_list_stays_within_its_size_budget() {
    // Every description is sent with every session, and Claude Desktop on
    // Windows is reported to drop large tools/list answers. A new tool or a
    // longer description has to fit, or trim something that repeats itself.
    // About 10 percent above what each was once every tool had its output
    // schema: 12,761 and 20,275 bytes.
    for (access, budget) in [(Access::ReadOnly, 14_000), (Access::ReadWrite, 22_300)] {
        let (mut client, _) = connected(access).await;
        let response = client.request("tools/list", json!({})).await;
        let size = serde_json::to_string(&response["result"]).unwrap().len();
        assert!(size <= budget, "{access:?}: {size} bytes, over {budget}");
    }
}
