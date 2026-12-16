# 0048: Make the MCP server easier for agents

- **Status:** Proposed
- **Date:** 2026-12-17
- **Extends:** [0037](0037-let-mcp-clients-read-and-edit-notes-through-the-running-app.md), [0045](0045-let-mcp-clients-save-html-pages-as-notes.md)

## Context

ADR 0037 let an assistant into Oyot. Using it from Claude Code showed where an
agent then gets stuck:

- **Search misses natural-language queries.** Every word was required, so a
  query in plain words missed the note it was about if the note lacked one
  of them.
- **Lists put the future first and take no dates.** `list_notes` sorted by
  creation, so journals made ahead of time came first. `list_todos` gave the
  latest day first. Neither took a date, so "what is due today" meant reading
  every open task.
- **A small change costs a whole note.** `edit_note` takes the full new
  Markdown, so changing one line of a long note means sending all of it back.
- **Claude Code reads only `structuredContent`.** What a tool's text said and
  its data didn't was invisible there.
- **The assistant didn't know the date.** It wasn't told how journals are
  named either, or where to start.

The plan and its tracker are in
[docs/plans/mcp-agent-ergonomics.md](../plans/mcp-agent-ergonomics.md). It
was built as twelve tasks in parallel, then a second round of five.

## Decision

**1. A passage is changed by exact match.** `replace_in_note(id, old_text,
new_text)` replaces text copied from `read_note`. It must appear once, unless
`replace_all` is given.

- The new Markdown goes through the same block diff as `edit_note`, so
  untouched blocks keep their original nodes and fragile blocks are refused
  without `accept_formatting_loss`.
- No revision is needed. The match is the guard: if the passage changed, it
  no longer matches and nothing is written.
- It works on notes too long to rewrite whole, which makes it the way to edit
  a long note.

**2. Search falls back to any word.**

- When no note has all the words, `search_notes` looks for any of them,
  ranked by `bm25`, and says so with `matched: "any"`. Rare words weigh more,
  so the best partial matches come first.
- Quoted words are a phrase.
- It takes a tag, and dates (decision 3).
- The page's own search is unchanged.

**3. Dates are filters, in the user's local day.**

- A day is `YYYY-MM-DD`, the user's local day, inclusive. An RFC 3339 time
  is also taken.
- `list_notes` sorts by last change by default and takes `updated_after` and
  `updated_before`. `search_notes` takes the same.
- `list_todos` takes `from` and `to`, which pick journals by their day and
  leave out the tasks in notes, since a note has no day.
- A range given the wrong way round is refused.

**4. Journals default to today, and come in ranges.**

- `get_journal` reads today's when no day is given.
- `get_journals(from, to)` reads up to 31 days in one call, sharing one size
  budget, with the days that have no journal listed once.

**5. A note can be read and added to by section.** A section is a top-level
heading and the blocks under it, up to the next top-level heading of the same
or a higher level. A heading is named by its words, and `occurrence` tells
two with the same words apart.

- `get_outline` lists a note's headings, with their open tasks and sizes.
- `read_note` with `heading` reads one section, under the same header as the
  whole note.
- `append_to_note` with `under_heading` adds to the end of that section.

**6. Reading says more, and can read several at once.**

- `read_note` also gives the note's tags, pin, the notes it links to, and
  how many link to it.
- `read_notes` reads up to ten notes in one call, with one size budget.

**7. Notes are resources.**

- Every note and journal is listed at `oyot://note/<id>`, the address links
  already use, with the id percent-encoded.
- Journals can also be read by day at `oyot://journal/{date}`.
- A resource holds what `read_note` answers. There is no subscription.

**8. The server tells the assistant how Oyot works, and offers prompts.**

- The instructions are built when a client connects. They give the date and
  UTC offset then, how journals are named, and which tools save work.
- Four prompts: `daily_review`, `weekly_review` and `find_notes`, plus
  `capture` with write access.

**9. Text and data say the same, and the data is described.**

- Every fact in a tool's text is also in its data.
- Every tool has a title, and is marked as reaching only the user's own
  notes (`openWorldHint: false`).
- Each tool that can't send images declares an output schema. The schemas
  are permissive: extra properties are allowed, and only fields every answer
  has are required.
- The three tools that can send images declare none, since it isn't known
  whether Claude Code shows an image that comes with `structuredContent`.

**10. The revision is 16 hex characters.** That is 64 bits, enough to notice
a change. A longer revision that matches on its first 16 characters is still
taken, so one read before the change goes on working.

**11. Settings show the setup for more clients.** Cursor, VS Code and the
Codex CLI join Claude Desktop and Claude Code, each in that client's own
format.

## Alternatives considered

**A stopword list for search.** It would drop "I", "want" and "to" before
searching. Rejected: notes are often in more than one language, and a list
suits one. Falling back to any word, with `bm25` weighing rare words, gets
most of the benefit for every language.

**Semantic search with embeddings.** It would match words that only mean the
same. Rejected for now: it needs a model and an index on every device. The
fallback is the cheap half of it.

**A revision on `replace_in_note`.** It would refuse an edit to a note that
changed anywhere. Rejected: the agent would have to read the whole note to
change a line of it, which is what the tool exists to avoid. A change
elsewhere in the note doesn't make the passage's replacement wrong.

**Edits as operations on blocks.** Rejected in ADR 0037 for reasons that
still hold. Exact text is what agents are best at naming, and it is checked
against the note as it is.

**Strict output schemas.** They would describe each answer exactly.
Rejected: the spec requires `structuredContent` to match its declared
schema, and tools gain fields, so a strict schema breaks clients each time
one is added.

**Journals listed under `oyot://journal/<day>`.** Rejected: a journal would
then have two addresses. Links in a note and the listing both use
`oyot://note/<id>`, and the day address still reads.

## Consequences

- **More tools.** There are 12 tools in Read only and 20 with Read and write,
  and every description is sent with every session. A test holds `tools/list`
  under a size budget, since Claude Desktop is reported to drop large lists.
- **A search can be looser than it says.** Its matches can lack words the
  agent asked for. `matched` tells it when.
- **`replace_in_note` can change a passage the agent never saw in context.**
  Two places can read alike. The exact match must be unique unless
  `replace_all` is given, and the agent copies it from a read.
- **Image answers lack a schema** until someone finds out by hand how Claude
  Code treats an image next to `structuredContent`.
- **Parallel work hides conflicts from git.** Two branches that each change a
  tool count by the same edit merge cleanly and wrongly. The tests that
  count tools caught every case when Phase 1 merged.
