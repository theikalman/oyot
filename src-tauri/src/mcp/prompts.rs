//! The prompts a client can offer the user: ready-made starts that tell the
//! assistant which steps to take and which tools to use.

use super::access::Access;
use chrono::{Datelike, Duration, Local, NaiveDate};
use rmcp::model::{
    GetPromptRequestParams, GetPromptResult, Prompt, PromptArgument, PromptMessage, Role,
};
use rmcp::ErrorData;
use serde_json::{Map, Value};

/// The prompts offered at an access level. Off offers none, and the one that
/// writes needs write access.
pub fn list(access: Access) -> Vec<Prompt> {
    if access == Access::Off {
        return Vec::new();
    }
    let argument = |name: &str, description: &str, required: bool| {
        PromptArgument::new(name)
            .with_description(description)
            .with_required(required)
    };
    let mut prompts = vec![
        Prompt::new(
            "daily_review",
            Some("Review a day: what was written, what is open, what is next."),
            Some(vec![argument(
                "date",
                "The day as YYYY-MM-DD. Defaults to today.",
                false,
            )]),
        ),
        Prompt::new(
            "weekly_review",
            Some("Review a week: what was done, what is open, what keeps coming back."),
            Some(vec![argument(
                "week_of",
                "Any day in the week, as YYYY-MM-DD. Defaults to this week.",
                false,
            )]),
        ),
        Prompt::new(
            "find_notes",
            Some("Find the notes about a topic and answer from them, with links."),
            Some(vec![argument("topic", "What to look for.", true)]),
        ),
    ];
    if access == Access::ReadWrite {
        prompts.push(Prompt::new(
            "capture",
            Some("Add some text to today's journal."),
            Some(vec![argument("text", "The text to add.", true)]),
        ));
    }
    prompts
}

/// A prompt's message, for the day it is asked on. A prompt the access level
/// does not offer is as unknown as one that does not exist.
pub fn get(
    access: Access,
    request: GetPromptRequestParams,
    today: NaiveDate,
) -> Result<GetPromptResult, ErrorData> {
    if !list(access).iter().any(|p| p.name == request.name) {
        return Err(ErrorData::invalid_params(
            format!("There is no prompt named {}.", request.name),
            None,
        ));
    }
    let args = request.arguments.unwrap_or_default();
    let text = match request.name.as_str() {
        "daily_review" => daily_review(day(&args, "date", today)?),
        "weekly_review" => weekly_review(day(&args, "week_of", today)?),
        "find_notes" => find_notes(required(&args, "topic")?),
        _ => capture(required(&args, "text")?),
    };
    Ok(GetPromptResult::new(vec![PromptMessage::new_text(
        Role::User,
        text,
    )]))
}

/// The day in the user's time zone, which is the day their journal has.
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// A required argument, which must have some text in it.
fn required<'a>(args: &'a Map<String, Value>, name: &str) -> Result<&'a str, ErrorData> {
    match args.get(name).and_then(Value::as_str).map(str::trim) {
        Some(text) if !text.is_empty() => Ok(text),
        _ => Err(ErrorData::invalid_params(
            format!("The prompt needs {name}."),
            None,
        )),
    }
}

/// A day argument, or `fallback` when there is none.
fn day(args: &Map<String, Value>, name: &str, fallback: NaiveDate) -> Result<NaiveDate, ErrorData> {
    match args.get(name).and_then(Value::as_str).map(str::trim) {
        None | Some("") => Ok(fallback),
        Some(text) => NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| {
            ErrorData::invalid_params(
                format!("{name} must be a day written YYYY-MM-DD, not {text}."),
                None,
            )
        }),
    }
}

fn daily_review(date: NaiveDate) -> String {
    format!(
        "Review my notes for {date}. Read the journal for that day with \
get_journal, and list my open tasks up to then with \
list_todos(checked: false, to: {date}). Then summarize what I wrote and what \
is still open, and suggest what to do next. Change nothing."
    )
}

fn weekly_review(week_of: NaiveDate) -> String {
    let monday = week_of - Duration::days(i64::from(week_of.weekday().num_days_from_monday()));
    let days: Vec<String> = (0..7)
        .map(|n| (monday + Duration::days(n)).to_string())
        .collect();
    format!(
        "Review my week, {first} to {last}. Read its journals with one \
get_journals call (from: {first}, to: {last}); days with none are \
listed as missing. List my open tasks with list_todos(checked: false, to: {last}). \
Then summarize what I got done, what is still open, and what keeps coming \
back. Change nothing.",
        first = days[0],
        last = days[6],
    )
}

fn find_notes(topic: &str) -> String {
    format!(
        "Find my notes about: {topic}\n\nSearch with search_notes, read the \
best matches together with read_notes, and answer from what they say. Link \
each note you used as oyot://note/<id>. If nothing matches, say so. Change \
nothing."
    )
}

fn capture(text: &str) -> String {
    format!(
        "Add the text below to today's journal with append_to_journal, and \
write nothing else, anywhere. Add it as it is, without rewording it. Then \
say it is done.\n\n{text}"
    )
}
