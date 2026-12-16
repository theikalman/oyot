# Plan: make the MCP server easier for agents

ADR 0037 gave assistants a way into Oyot: search, read, edit, todos, images.
This plan is the second round. It is about how an agent gets on once it is in:
finding the right note, asking about dates, and changing a little of a note
without rewriting all of it.

It is both the reference for each change and the tracker for the work. The
orchestrating session keeps the tracker up to date. Task PRs do not edit this
file, so they do not conflict over it.

Extends [ADR 0037](../decisions/0037-let-mcp-clients-read-and-edit-notes-through-the-running-app.md)
and [ADR 0045](../decisions/0045-let-mcp-clients-save-html-pages-as-notes.md).

## Tracker

Status is one of: Not started, In progress, PR open, Merged, Dropped.

### Phase 1: independent tasks, built in parallel

| Task | What                                                          | Branch                          | PR                                                  | Status |
| ---- | ------------------------------------------------------------- | ------------------------------- | --------------------------------------------------- | ------ |
| A    | `replace_in_note`: change a passage by exact match            | `feat/mcp-replace-in-note`      | [#121](https://github.com/theikalman/oyot/pull/121) | Merged |
| B    | Search that handles natural-language queries                  | `feat/mcp-search-any-word`      | [#116](https://github.com/theikalman/oyot/pull/116) | Merged |
| C    | Ordering and date filters for `list_notes` and `list_todos`   | `feat/mcp-list-dates`           | [#118](https://github.com/theikalman/oyot/pull/118) | Merged |
| D    | Journals: `get_journals` for a range, `get_journal` today     | `feat/mcp-journal-range`        | [#122](https://github.com/theikalman/oyot/pull/122) | Merged |
| E    | `read_note` says a note's tags, links, backlinks and pin      | `feat/mcp-read-note-metadata`   | [#114](https://github.com/theikalman/oyot/pull/114) | Merged |
| F    | Sections: `get_outline`, read and append by heading           | `feat/mcp-sections`             | [#123](https://github.com/theikalman/oyot/pull/123) | Merged |
| G    | Notes and journals as MCP resources                           | `feat/mcp-resources`            | [#120](https://github.com/theikalman/oyot/pull/120) | Merged |
| H    | Server instructions with today's date, and MCP prompts        | `feat/mcp-instructions-prompts` | [#117](https://github.com/theikalman/oyot/pull/117) | Merged |
| I    | Tool metadata: output schemas, titles, hints, text/data agree | `feat/mcp-tool-metadata`        | [#119](https://github.com/theikalman/oyot/pull/119) | Merged |
| J    | A shorter revision                                            | `feat/mcp-short-revision`       | [#112](https://github.com/theikalman/oyot/pull/112) | Merged |
| K    | Setup snippets for Cursor, VS Code and Codex                  | `feat/mcp-more-clients`         | [#113](https://github.com/theikalman/oyot/pull/113) | Merged |
| L    | `read_notes`: several notes in one call                       | `feat/mcp-read-notes`           | [#115](https://github.com/theikalman/oyot/pull/115) | Merged |

### Phase 2: after Phase 1 has merged

All of Phase 1 merged on 2026-12-17, and all of Phase 2 but P5 the same day.
P1 to P3, P6 and P7 were built in parallel, like Phase 1. P4 was written by
the orchestrating session. P5 is left to do by hand.

| Task | What                                                                        | Branch                        | PR                                                  | Status      |
| ---- | --------------------------------------------------------------------------- | ----------------------------- | --------------------------------------------------- | ----------- |
| P1   | Output schemas and titles for the tools Phase 1 added                       | `feat/mcp-new-tool-schemas`   | [#126](https://github.com/theikalman/oyot/pull/126) | Merged      |
| P2   | Cross-references: descriptions, instructions and prompts name the new tools | `feat/mcp-point-to-new-tools` | [#128](https://github.com/theikalman/oyot/pull/128) | Merged      |
| P3   | Date bounds on `search_notes`, using the day parser from task C             | `feat/mcp-search-dates`       | [#125](https://github.com/theikalman/oyot/pull/125) | Merged      |
| P4   | ADR 0048 and the README, recording what was built                           | `docs/adr-0048-mcp-agents`    | [#124](https://github.com/theikalman/oyot/pull/124) | Merged      |
| P5   | Try the whole set by hand in Claude Desktop and Claude Code                 | (by hand)                     |                                                     | Not started |
| P6   | One `read_note` path for a whole note and a section                         | `refactor/mcp-one-read-path`  | [#129](https://github.com/theikalman/oyot/pull/129) | Merged      |
| P7   | Small gaps found while building Phase 1                                     | `fix/mcp-small-gaps`          | [#127](https://github.com/theikalman/oyot/pull/127) | Merged      |

### Suggested merge order

Phase 1 tasks don't depend on each other's code, but several edit the same
registries (see [Where tasks touch the same code](#where-tasks-touch-the-same-code)).
Merging the ones with the least overlap first keeps rebases small:

1. J, K, I, E, B, C
2. A, D, L, F
3. G, H

A PR that conflicts after a sibling merges is rebased on `main`. The
conflicts are expected to be registry lines: a tool count, a list of names.

## What prompted this

Using the live tools from Claude Code on 2026-12-16 showed:

1. **Natural-language searches miss.** `to_fts_query` (`src-tauri/src/indexer.rs`)
   makes every word required, as a prefix. "online courses I want to take"
   found an unrelated note and missed "Comparison of Online Courses", which
   doesn't contain "want" or "take". Agents write queries like that all the
   time.
2. **Future journals come first.** `list_notes` sorts by creation date, so
   journals made ahead of time for 27 to 31 December sit at the top.
   `list_todos` puts the latest journal day first, so the first open tasks
   were from February 2027. Neither has a date filter, so "what is on today"
   means reading through all 105 open tasks.
3. **Claude Code reads only `structuredContent`.** Every answer it showed was
   the JSON, never the text `tools.rs` formats. Other clients may show only
   the text. So the two have to say the same things.
4. **A small edit costs a whole note.** `edit_note` takes the full new
   Markdown. Changing one line of a long note means sending all of it back,
   which is slow, costs output tokens, and risks changing something by
   accident. ADR 0037 already names "an edit scoped to a section" as the
   remedy.

## Rules every task follows

### Scope

- Desktop MCP server only: `src-tauri/src/mcp/`, `src/lib/mcp/`, and what they
  call. The app's own UI behaves as before unless the task says otherwise.
  `run_search`, `query_all_documents` and `query_all_todos` also serve the
  page, so a task changes what MCP sees without changing what they return to
  the page.
- `notes::read_note(ctx, id, include_images)` keeps its signature. Tasks D, E,
  F, G and L all call it.
- No delete tool (ADR 0037, decision 11). No writing images.
- A tool error is a `CallToolResult` error whose text tells the assistant what
  to do next, as the current tools do.

### The shape of an answer

- Every answer has text and `structuredContent`, and they say the same
  things. A fact only in the text is invisible in Claude Code. A fact only in
  the data is invisible in clients that show the text.
- Field names in the data are `snake_case`.
- Tool descriptions stay short. Claude Desktop on Windows is reported to drop
  large `tools/list` responses (see `mcp-server.md`), and every description
  is sent with every session.
- Dates the user sees are their local day, `YYYY-MM-DD`. Times in the data
  are RFC 3339.

### Code

- Read like the code around it: the same comment voice (short, plain
  sentences that say why), the same naming, the same error style.
- Tests sit where the module's tests are: `src-tauri/src/mcp/tests.rs` for the
  protocol end to end against the fake page, unit tests beside the code,
  `src/lib/mcp/*.test.ts` for the page half.
- A task that adds a tool updates the tool-list tests:
  - `tools.rs`: `list(Access::ReadOnly)` has 9 tools today
  - `tests.rs`: `read_only_lists_the_tools_that_read` names them in order
  - `tests.rs`: `read_write_offers_the_tools_that_write_and_none_that_delete`
    expects 16

  Sibling PRs will each change these lines. That conflict is expected and is
  resolved by taking both sides' tools.

### Checks before a PR

- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (the `mcp` tests at least, then the whole crate).
- Frontend: `npm run format:check`, `npm run lint`, `npm run check`, `npm test`
  (the `src/lib/mcp` tests at least), and `npm run build` after adding a
  `.svelte` file or a dependency.
- Parallel worktrees share one Cargo build directory, so builds queue behind
  each other. "Blocking waiting for file lock" means wait.

### Commits and PRs

- One branch per task, named in the tracker, from `main`.
- Commit subjects like `feat(mcp): find notes when only some of the words match`.
  The body says why, in plain prose wrapped at 72 columns.
- No co-author trailers on commits.
- The PR body has a Summary (why, then what) and a Testing section saying what
  was run and what it showed, and links to this plan's section for the task.

## Phase 1 tasks

### A. `replace_in_note`: change a passage by exact match

**Why.** The edit agents are best at is "replace this exact text with that"
(Claude Code's own Edit tool works this way). Today the only way to change a
word is `edit_note`, which needs the whole note back.

**Tool** (write, offered only with Read and write):

```
replace_in_note(id, old_text, new_text, replace_all = false, accept_formatting_loss = false)
```

- `old_text` is copied exactly from what `read_note` gave. It may span blocks
  (it can contain blank lines).
- It must appear exactly once, unless `replace_all` is true.
- `new_text` may be empty, which deletes the passage.
- Annotations: not read-only, destructive (it can remove text), not
  idempotent.

**Behaviour.** All of it runs in the page, in one step of the note's write
queue, so nothing typed in between is overwritten:

1. Render the note to Markdown, as `read_note` does.
2. Count the occurrences of `old_text`:
   - none: refuse, saying it isn't in the note and to copy it from `read_note`
   - more than one without `replace_all`: refuse, saying how many, and to add
     words around it so it is unique or to pass `replace_all`
3. Splice in `new_text`, then run the result through `planEdit` exactly as
   `edit_note` does. The block diff keeps every untouched block's original
   node, and the formatting-loss check refuses to change a fragile block
   without `accept_formatting_loss`.
4. Apply the hunks with `applyEdit`.

No `revision` is needed. The exact match is the guard: if the passage
changed, it no longer matches and nothing is written. Unlike `edit_note`, it
works on a note longer than `MAX_EDITABLE_BYTES`, since nothing is sent back
whole. This is the way to edit a long note.

**Answer.** `status` (`changed` or `unchanged`), `revision`, `blocks` (how
many blocks changed), `replaced` (how many occurrences). The text says the
same.

**Also.** `edit_note`'s description points to `replace_in_note` for small
changes. Keep it to one short sentence.

**Files.** `src/lib/mcp/writes.ts` (`replaceInNote`, sharing the plan-and-apply
steps with `editNote` rather than copying them), `src/lib/mcp/relay.ts` (a
`replaceInNote` method), `src/lib/mcp/writes.test.ts`,
`src-tauri/src/mcp/writes.rs` (tool, handler, `NAMES`), `src-tauri/src/mcp/tests.rs`.

**Tests.** Unique match replaced and untouched blocks kept as their original
nodes; not found; ambiguous; `replace_all`; a deletion; a passage across two
blocks; a fragile block refused and accepted; a note over 200 KB edited; the
Rust side passing the call on and turning each page status into an answer or
an error.

**Done when** an agent can change one sentence of a long note by sending only
that sentence and its replacement.

### B. Search that handles natural-language queries

**Why.** Every word is required today. Agents send whole phrases, and one
word the note lacks hides it.

**Behaviour of `search_notes`** (the in-app search is unchanged):

1. Search for all the words, as now.
2. If that finds nothing and the query has two or more words, search for any
   of them, ranked by `bm25` as now. Rare words weigh more than common ones,
   so the best partial matches come first without a stopword list. A list
   would also only suit one language, and notes are often in more than one.
3. Words in double quotes are a phrase: `"two nights"` matches those words
   together. Today quotes are stripped.
4. The answer says which happened: `matched: "all" | "any"` in the data, and
   a line in the text such as "No note has all of these words. These have
   some of them."

**New filter.** `tag`: only notes and journals carrying it, normalized as
`notes_with_tag` does it. An email hit counts if the note holding the email
carries the tag.

**More in each result.** `updated_at` (RFC 3339) in the data, and the updated
day in the text line, as `list_notes` writes it.

Date bounds on search come later (P3), from task C's day parser, so the two
tasks don't each write one.

**Files.** `src-tauri/src/indexer.rs` (a query builder for MCP beside
`to_fts_query`, which the page keeps using unchanged),
`src-tauri/src/commands/documents.rs` (`run_search`, or a variant of it, taking
the mode and the tag), `src-tauri/src/mcp/tools.rs`, `src-tauri/src/mcp/tests.rs`.

**Tests.** The query builder: phrases, prefixes, a stray quote, punctuation,
an empty query. End to end: a natural-language query falls back and says so;
a query whose words all match does not; the tag filter; `updated_at` in
results; the in-app search still requires every word.

**Done when** "online courses I want to take" finds "Comparison of Online
Courses".

### C. Ordering and date filters for `list_notes` and `list_todos`

**Why.** The common questions are about time: what I changed lately, what is
due today, what was planned this week.

**`list_notes`:**

- `sort`: `updated` (the default, most recently changed first) or `created`.
  The description says which is the default.
- `updated_after`, `updated_before`: a day, `YYYY-MM-DD`, taken as the
  user's local day and inclusive, or an RFC 3339 time.

**`list_todos`:**

- `type`: `note` or `journal`, as the other tools take it.
- `from`, `to`: days, inclusive. They pick journals by their day. When
  either is given, the tasks in notes are left out, since a note has no day.
  The schema says so.
- `tag`: tasks whose own text carries the tag, plus every task in a note (not
  a journal) that carries it. A journal is about many things, so its tags
  don't say what each of its tasks is about.
- `offset`, with `next_offset` in the answer as `list_notes` has it, and the
  same "Pass offset N for more" line in the text.

The order of `list_todos` stays as `query_all_todos` gives it, since the page
shares that query. `to` is how an agent leaves out the future.

**Shared helper.** One day parser, for example
`fn day_bound(raw: &str, end_of_day: bool) -> Result<i64, String>` in
`tools.rs`. It turns a day or an RFC 3339 time into milliseconds, with an
error an assistant can act on. P3 reuses it for search.

**Files.** `src-tauri/src/mcp/tools.rs`, `src-tauri/src/mcp/tests.rs` (the
existing ordering test changes with the new default).

**Tests.** Both sorts; each bound alone and together; a bad date; journals by
day with notes left out; the tag rule for journals and for notes; paging
`list_todos`.

**Done when** "my open tasks up to today" is one call:
`list_todos(checked: false, to: "2026-12-16")`.

### D. Journals: a range, and today by default

**Why.** A weekly review takes seven `get_journal` calls today. An agent also
doesn't reliably know the user's local date, yet `get_journal` requires one.

**`get_journal`:** `date` becomes optional, and today (the user's local day)
when left out, as `append_to_journal` already does. The answer always says
which day it read, and its data has `date`. When there is no journal: "There
is no journal for 2026-12-16 (today)."

**New tool, `get_journals(from, to)`** (read):

- Inclusive days, at most 31 of them, oldest first.
- Each journal that exists: its day, id, revision and Markdown, as `read_note`
  gives them, one after the other in the text with a clear separator.
- The days without a journal are listed once: "No journal for: 2026-12-14,
  2026-12-15."
- The Markdown of all of them shares one budget, `MAX_MARKDOWN` (200 KB). Once
  it is spent, the remaining days are named as left out, to be read with
  `get_journal`.
- No images, which keeps the result small. The description points to
  `get_journal` with `include_images` for those.

**Files.** `src-tauri/src/mcp/notes.rs` (built on `read_note`, whose signature
stays), `src-tauri/src/mcp/tools.rs` (tool count), `src-tauri/src/mcp/tests.rs`.

**Tests.** Today by default; a range with gaps; more than 31 days refused;
`from` after `to` refused; the budget running out part way.

**Done when** a weekly review is one call.

### E. `read_note` says a note's tags, links, backlinks and pin

**Why.** After reading a note an agent usually wants to know what it is
connected to, and today that takes `get_backlinks`, `list_tags` and more
reads.

**Added to the answer** (the header lines of the text and the data):

- `tags`: the tags it carries, from `document_tags`, sorted
- `pinned`
- `links`: the live notes it links to, `{ id, title }`, from `document_links`
- `backlinks`: how many live notes link to it, with "see get_backlinks"

Lines with nothing to say are left out of the text. The data always has the
fields. `get_journal` gets all of this through `read_note`.

**Files.** `src-tauri/src/mcp/notes.rs` (one SQL helper read alongside
`note_row`), `src-tauri/src/mcp/tests.rs`.

**Tests.** A note with tags, links, backlinks and a pin; one with none; a
link to a deleted note left out.

### F. Sections: `get_outline`, and reading and appending by heading

**Why.** A long note can be bigger than an agent wants to read, and "add this
under Ideas" can't be done without a full rewrite. The plan for ADR 0037
already listed `read_note(section=heading)` for later.

**What a section is.** A top-level heading and the top-level blocks after it,
up to the next top-level heading of the same or a higher level. Headings
inside lists or quotes don't start sections. What comes before the first
heading is the note's opening, which has no heading.

**Matching a heading.** By its words: trimmed, ignoring case and any leading
`#` marks the agent includes. Two headings with the same words are told apart
by `occurrence`, counted from 1. An ambiguous or unknown heading is refused,
and the refusal lists the note's headings.

**Tools:**

- `get_outline(id)` (read, new): the headings in order, each with its
  `level`, `text`, `occurrence`, how many open tasks its section holds, and
  its size in bytes of Markdown, so an agent can see which part is big. The
  page's `outlineOf` (`src/lib/editor/outline.ts`) already counts open tasks
  per section and may be reused, but sections here are by top-level block.
- `read_note(id, heading?, occurrence?)`: with `heading`, only that section's
  Markdown, under the same header as the whole note, whose revision it still
  gives. The text says that it is one section.
- `append_to_note(id, markdown, under_heading?, occurrence?)`: with
  `under_heading`, the Markdown goes at the end of that section rather than
  the end of the note.

**Page half.** A new `src/lib/mcp/sections.ts`, pure like `noteMarkdown.ts`:
the sections of a ProseMirror document as ranges of top-level block indices,
and the lookup by heading. `relay.ts` gets the methods for the outline and a
section's Markdown, and passes the heading to `appendToNote`.

**Rust half.** `notes.rs`: `get_outline`, and the section path of `read_note`
in its own function (the signature of `read_note` stays). `writes.rs`: the
new `append_to_note` arguments.

**Tests.** `sections.ts`: nested levels, duplicate headings, headings in a
list, a note with no headings, the opening. End to end: the outline; reading
a section; appending under a heading in the middle of a note, and under the
last one; an unknown and an ambiguous heading.

### G. Notes and journals as MCP resources

**Why.** Clients let the user attach a resource to a conversation: Claude
Code with an `@` mention, Claude Desktop from its attachment menu. Notes
already have an address, `oyot://note/<id>`, which is what links in
`read_note` use.

**What the server offers** (the `resources` capability, with neither
`subscribe` nor `listChanged`):

- `resources/list`: notes and journals, most recently changed first, in pages
  of 100 with a cursor. Each has its URI, its title as `name` and `title`,
  `mimeType: text/markdown`, and its last change in `annotations.lastModified`.
- `resources/templates/list`: `oyot://note/{id}` and `oyot://journal/{date}`.
- `resources/read`: the note's Markdown, as `read_note` renders it, as
  `text/markdown` contents. A journal by day reads that day's journal.
- Ids are percent-encoded in URIs. Journal ids hold spaces (`16 Dec 2026`).

**Access.** Off lists nothing and refuses every read, like the tools. Read
only and Read and write both offer resources.

**Files.** A new `src-tauri/src/mcp/resources.rs`, `src-tauri/src/mcp/server.rs`
(the capability and the three handlers), `src-tauri/src/mcp/tests.rs`.

**Tests.** Listing and paging; a note and a journal read by URI; a journal by
day; an encoded id; an unknown URI; Off.

### H. Server instructions with today's date, and MCP prompts

**Why.** The instructions are the one place an agent is told how Oyot works
before it calls anything. Today they are five sentences, with nothing about
dates, journals' ids, or how to edit safely. Prompts give the user ready-made
starts, and Claude Code shows them as slash commands.

**Instructions,** built when a client connects rather than a constant:

- Today's date and the user's UTC offset when the session began, said to be
  as of then.
- Journals: one per day, titled `YYYY-MM-DD`, with ids like `16 Dec 2026`,
  which `read_note` also takes.
- Search before listing. Read a note before editing it. `edit_note` needs
  the revision `read_note` gave. Use `toggle_todo` for a task, and
  `append_to_note` or `append_to_journal` to add.
- Tags are written `#name`, and links to notes are `oyot://note/<id>`.
- Notes can't be deleted through these tools. Tell the user what to delete.
- Name only tools that are on `main` now. P2 adds the new ones after Phase 1
  merges. Keep it to about 1,200 characters.

**Prompts** (the `prompts` capability):

| Prompt          | Arguments            | Offered with  | Asks the assistant to                                                                |
| --------------- | -------------------- | ------------- | ------------------------------------------------------------------------------------ |
| `daily_review`  | `date` (optional)    | Read only, RW | read the day's journal and open tasks, then summarize and suggest what is next       |
| `weekly_review` | `week_of` (optional) | Read only, RW | read the week's journals and tasks, then summarize what was done, open and recurring |
| `find_notes`    | `topic`              | Read only, RW | search, read the best matches, and answer with links to them                         |
| `capture`       | `text`               | RW only       | add the text to today's journal with `append_to_journal`                             |

Each returns a user message naming the steps and tools. None writes unless
the user asked, which only `capture` is for. Off offers no prompts.

**Files.** `src-tauri/src/mcp/server.rs`, a new `src-tauri/src/mcp/prompts.rs`,
`src-tauri/src/mcp/tests.rs`.

**Tests.** The instructions carry a date and the journal-id rule; prompts by
access level; each prompt's arguments; an unknown prompt; a missing required
argument.

### I. Tool metadata: output schemas, titles, hints, and text and data agree

**Why.** Claude Code reads the data, so the data is the answer there.
Schemas let a client know its shape, and titles and hints make the tool list
read better in clients' menus and permission prompts.

**Changes:**

1. A `title` on every tool, such as "Search notes" or "Read a note".
2. `openWorldHint: false` on every tool. They reach only the user's own
   notes.
3. An `outputSchema` for each tool on `main` today, in a new
   `src-tauri/src/mcp/schemas.rs`, attached by name in `tools::list`, so the
   tool definitions that other tasks edit aren't touched. The schemas are
   permissive: extra properties allowed, and `required` only for fields
   every successful answer has. Phase 1 tasks add fields, and the spec says
   `structuredContent` must match a declared schema, so a schema that is
   too tight would break them. A test calls each tool and checks its data
   against its schema with a small checker of the keywords the schemas use,
   not a new dependency.
4. Text and data agree. Go through every answer and add to the data what
   only the text says. Known gaps:
   - `edit_note` says how many blocks changed, and its data doesn't.
   - Search results have `inEmail`, the one `camelCase` field. Rename it to
     `in_email`.
   - Look for others.
5. **Images.** Find out whether Claude Code shows the image content of a
   result that also has `structuredContent`. Use `read_attachment` on an
   image in one of the user's notes through the live `oyot` MCP tools, if
   the session has them.
   - If Claude Code shows the image, nothing more is needed.
   - If it drops it, answers that carry images leave out
     `structuredContent`, and those tools declare no `outputSchema`.
   - If this can't be found out, declare no `outputSchema` for
     `read_attachment`, `read_note` and `get_journal`, and say so in the PR.

**Files.** A new `src-tauri/src/mcp/schemas.rs`, `src-tauri/src/mcp/tools.rs`
(`tool()`, `list()`, the search field), `src-tauri/src/mcp/writes.rs`
(`write_tool()`, the `edit_note` data), `src-tauri/src/mcp/tests.rs`.

### J. A shorter revision

**Why.** The revision is a 64-character SHA-256 that an agent copies into
every `edit_note`. Sixteen hex characters (64 bits) are plenty to notice that
a note changed.

**Changes:**

- `revisionOf` (`src/lib/mcp/noteMarkdown.ts`) returns the first 16 hex
  characters.
- `editNote` takes a revision that matches on its first 16 characters, so a
  64-character revision read before the change still works. A client mid
  conversation during an upgrade then gets no spurious conflict.
- Tests that assume the length change with it.

**Files.** `src/lib/mcp/noteMarkdown.ts`, `src/lib/mcp/writes.ts`, their tests.
Nothing in Rust reads the revision's length.

### K. Setup snippets for Cursor, VS Code and Codex

**Why.** The settings card tells the user how to connect Claude Desktop and
Claude Code. People use other clients too, and each spells its setup
differently.

**Changes:**

- `src/lib/mcp/settings.ts`: helpers like `claudeDesktopConfig` and
  `claudeCodeCommand` for Cursor (`mcp.json`), VS Code (its `mcp.json`, or
  `code --add-mcp`) and the Codex CLI (`codex mcp add`, or `config.toml`).
  Check each client's current documentation for the exact format before
  writing it.
- The MCP card on the settings page: the user picks their client and sees
  that client's snippet with a copy button, rather than a stack of all of
  them. Follow the card's existing patterns and the redesign's styles.
- Tests for each helper, including a path with spaces.
- Check the card outside Tauri, mounted in a scratch Vite harness, built and
  previewed. Run `npm run build`.

**Files.** `src/lib/mcp/settings.ts`, `src/lib/mcp/settings.test.ts`, the
settings page's MCP card.

### L. `read_notes`: several notes in one call

**Why.** After a search an agent reads the top few results one call at a
time.

**Tool** (read): `read_notes(ids)`, with 1 to 10 ids.

- Each note in the order asked, as `read_note` gives it (header and
  Markdown), with a clear separator.
- An id with no note doesn't fail the call. It is listed under `missing`.
- One Markdown budget for all of them, `MAX_MARKDOWN` (200 KB). Once it is
  spent, the rest are listed under `left_out`, to be read with `read_note`.
- No images. The description points to `read_note` with `include_images`.
- Data: `{ notes: [...], missing: [...], left_out: [...] }`, each note with
  the fields `read_note`'s data has.

**Files.** `src-tauri/src/mcp/notes.rs` (built on `read_note`),
`src-tauri/src/mcp/tools.rs` (tool count), `src-tauri/src/mcp/tests.rs`.

**Tests.** Several notes; a missing id; duplicates; 0 and 11 ids refused; the
budget running out.

## Where tasks touch the same code

| Code                                       | Tasks      | What conflicts                                              |
| ------------------------------------------ | ---------- | ----------------------------------------------------------- |
| `tools.rs`, the read-only tool count       | D, F, L    | The same number. Sum the new tools                          |
| `tests.rs`, the tool-list tests            | A, D, F, L | The same lines. Take every side's tools                     |
| `notes.rs`, `NAMES` and `tools()`          | D, F, L    | Neighbouring entries                                        |
| `notes.rs`, `read_note`'s body             | E, F       | E adds to the header, F adds a section path                 |
| `writes.rs`, `tools()` and `NAMES`         | A, F       | A adds a tool after `edit_note`, F changes `append_to_note` |
| `relay.ts`, the method switch              | A, F       | Neighbouring cases                                          |
| `server.rs`, `get_info` and the handlers   | G, H       | The capabilities line                                       |
| `tools.rs`, `tool()` and the search answer | B, I       | I sets annotations in `tool()`, B changes search            |

None of these needs another task's code to build or pass. They need a rebase
once a neighbour merges.

## Phase 2 tasks

The rules for Phase 1 apply. No Phase 2 task adds a tool, so the tool-list
counts stay as they are on `main`: 12 read-only tools and 20 with Read and
write.

Where they touch the same code:

| Code                                  | Tasks  | What conflicts                                              |
| ------------------------------------- | ------ | ----------------------------------------------------------- |
| `notes.rs`, `tools()` and `read_note` | P2, P6 | P2 edits `read_note`'s description, P6 its body             |
| `tools.rs`                            | P3, P7 | P3 changes `search_notes`, P7 `list_todos` and `list_notes` |
| `tests.rs`, the end of the file       | all    | Each adds tests at the end. Keep every side's               |
| `schemas.rs`                          | P1, P7 | P7 adds `created` to `append_to_journal`'s data             |

### P1. Output schemas and titles for the tools Phase 1 added

**Why.** Task I gave every tool on `main` at the time a title and, except the
three that can send images, an output schema. Four tools came after it.

**Changes, in `src-tauri/src/mcp/schemas.rs`:**

- A title and an output schema for `get_journals`, `get_outline`,
  `read_notes` and `replace_in_note`, built from their real answers. None of
  the four sends images, so all four get a schema.
- Bring the existing schemas up to date with what Phase 1 added, still
  permissive:
  - `search_notes`: `matched` (`all` or `any`), and `updated_at` and
    `in_email` on a result
  - `list_todos`: `next_offset`, an integer or null
- Change `every_tool_has_a_title_and_reaches_only_the_users_notes` back to
  every listed tool. Each needs a title, and each except `read_note`,
  `get_journal` and `read_attachment` needs a schema. A tool added later
  then fails the test until it has both, which is the point now that none
  is in flight.
- Add calls to the four new tools to the tests that check a tool's data
  against its schema, through the fake page where the tool needs the page.

### P2. Cross-references: the instructions, descriptions and prompts name the new tools

**Why.** Tasks H, F and others were told to name only tools already on
`main`, so nothing yet points an assistant to `replace_in_note`,
`get_journals`, `get_outline` or `read_notes`.

**Changes:**

- `instructions()` in `server.rs`:
  - prefer `replace_in_note` for a small change, and keep `edit_note` for a
    rewrite
  - `get_journals` reads a range of days
  - `get_outline`, then `read_note` with `heading`, for a long note
  - `read_notes` reads several notes at once
  - `list_todos` with `to` gives the tasks up to a day

  Stay under about 1,500 characters, worded true at every access level.

- `read_note`'s description says a section is changed with
  `replace_in_note`. `append_to_note`'s description mentions
  `under_heading` only if it doesn't already.
- Prompts in `prompts.rs`:
  - `weekly_review` reads the week with one `get_journals` call
  - `daily_review` lists open tasks with `list_todos(checked: false, to: <day>)`
  - `find_notes` reads the best matches with `read_notes`
- **`tools/list` size.** Measure the JSON of `tools/list` with Read and write
  before and after. Trim wording that repeats what a schema already says.
  Add a test that fails if it grows past a budget with some headroom, and
  give the numbers in the PR.

**Files.** `src-tauri/src/mcp/server.rs`, `prompts.rs`, `notes.rs` and
`writes.rs` (descriptions only), and `tests.rs`.

### P3. Date bounds on `search_notes`

**Why.** "What did I write about X last month" needs a search limited to
dates. Task B left this for later, so that it would use task C's day parser
rather than write a second one.

**Changes:**

- `search_notes` takes `updated_after` and `updated_before`, parsed with
  `Args::day` and `day_bound` from `tools.rs` exactly as `list_notes` takes
  them: a local day, inclusive, or an RFC 3339 time.
- The bounds apply in SQL in `run_agent_search`, to the note hits and to the
  email hits by the note holding the email. They apply before the fallback
  to any word, so a fallback never brings in a note outside the dates. The
  page's `run_search` is unchanged.
- `updated_after` later than `updated_before` is refused, the way task P7
  refuses it for `list_notes`.

**Files.** `src-tauri/src/commands/documents.rs`, `src-tauri/src/mcp/tools.rs`,
`src-tauri/src/mcp/tests.rs`.

### P4. ADR 0048 and the README

Written by the orchestrating session, as `docs/adr-0048-mcp-agents`:

- **ADR 0048**, in the repo's ADR form. It records what Phase 1 and 2 decided
  and why, where the build differs from this plan, and what is still open
  (the images question in P5).
- **README.** The AI assistants section names what is new: changing a
  passage, sections, ranges of journals, resources, prompts, and the other
  clients in Settings.
- The decisions index gets the new ADR.
- **This tracker.** The Phase 2 rows get their PRs.

### P5. By hand

This needs the app built from `main` and the user's own clients. Try it in
Claude Desktop and Claude Code:

- a weekly review
- an edit to a long note
- appending under a heading
- an `@` mention of a note
- `tools/list` size on Windows, if a machine is to hand
- whether Claude Code shows an image that comes with `structuredContent`.
  Task I couldn't find out, since none of the notes it read had an image, so
  `read_note`, `get_journal` and `read_attachment` declare no output schema
  until this is known
- the settings card's client picker (task K) in the real app. Its layout was
  only checked in a harness without the app's global styles

### P6. One `read_note` path for a whole note and a section

**Why.** Task F's `read_section` repeats about 70 lines of `read_note`: the
header, the image list, the cut and the image loop. It was kept apart so it
didn't collide with task E. So a section read doesn't show E's tags, links,
backlinks and pin, and the two can drift apart.

**Changes, in `src-tauri/src/mcp/notes.rs`:**

- One internal path renders the header, lists the images, cuts a long body
  short, and adds images when asked. `read_note` and `read_section` both
  use it, with what differs passed in: the whole note's Markdown or one
  section's, and that section's images.
- `read_note(ctx, id, include_images)` keeps its signature. `read_notes`,
  `get_journal`, `get_journals` and the resources call it.
- A section read's header shows the tags, pin, links and backlinks, as the
  whole note's does, plus its `Section:` line. Its data has the same fields.
- No change to what a whole-note read answers. Its existing tests pass as
  they are.

**Tests.** A section read carries E's fields. The existing read and section
tests pass unchanged.

### P7. Small gaps found while building Phase 1

**Changes:**

- **Day bounds in the wrong order are refused.** `list_todos` with `from`
  after `to`, and `list_notes` with `updated_after` after `updated_before`,
  are refused in the wording `get_journals` uses: "from (X) is after to (Y).
  Give the earlier day as from." Today they give nothing.
- **`append_to_journal` says when it made the journal.** Its data gains
  `created` (true when the day had no journal), and the text says so: "Made
  the journal for 2026-12-17 and added to it." Add `created` to its schema in
  `schemas.rs` as an optional field, and to the test that checks its data
  against the schema.

**Files.** `src-tauri/src/mcp/tools.rs`, `writes.rs`, `schemas.rs`, `tests.rs`.

The two timing tests that failed under load during Phase 1
(`src/lib/import/html.test.ts`, `src/lib/import/markdown.test.ts`) passed in
CI on every PR, so they are left alone.

## Phase 1 notes

What each PR did beyond or differently from its section above, as its agent
reported it:

- **A (#121):** `editNote` and `replaceInNote` share one helper, `rewrite()`.
  `edit_note`'s refusal over formatting now says "the change would lose it".
- **B (#116):** `run_agent_search` sits beside the page's `run_search`, which
  is unchanged. A search that falls back and still finds nothing has
  `matched: "any"`.
- **C (#118):** `from` and `to` also take an RFC 3339 time, read as its local
  day.
- **D (#122):** `get_journals`' `to` defaults to today.
- **F (#123):** an empty heading ends the section above it but isn't listed.
  A section read lists only the images in that section, numbered as in the
  whole note.
- **G (#120):** journals are listed under `oyot://note/<id>`, like notes, and
  `oyot://journal/{date}` still reads. A resource holds `read_note`'s whole
  answer, header included.
- **H (#117):** `weekly_review` reviews the Monday to Sunday week holding
  `week_of`.
- **I (#119):** also added `previous_title` to `rename_note`, `note_id`,
  `ordinal` and `text` to `toggle_todo`, and `body` to an email read.
- **L (#115):** a repeated id is read once and listed under `repeated`. A note
  that would overrun the budget is left out whole, unless it is the first.

### What merging needed

Each PR was merged in the suggested order once CI's checks passed on what
`main` would become. J, K, I, E, B, C and A merged as they were. The others
were rebased on `main`, and the rebase is in the PR's own commits:

- **Tool counts.** Git merged identical edits to a count silently, so a
  count could be wrong with no conflict. D got a commit counting 18 tools
  with Read and write. L's rebase counts 11 read-only and 19. F's counts 12
  and 20.
- **F's outline test** expected a 64-character revision, which J had made 16.
  Its rebase expects 16.
- **The other conflicts kept both sides:** `NAMES` and `answer()` in
  `notes.rs`, new functions and tests added in the same place, `mod.rs`, and
  `server.rs`, whose `get_info` now enables tools, resources and prompts.
- **The overlaps the plan warned of merged as they should.** J's revision
  match, I's `blocks` and I's `in_email` all survived, and their tests
  passed.

## Phase 2 notes

- **P1 (#126)** made `matched` and `updated_at` required in `search_notes`'s
  schema, and `next_offset` in `list_todos`'s, since every answer has them.
- **P2 (#128)** measured its `tools/list` budget before P1's schemas and P3's
  arguments were merged. Together they came to 12,761 bytes in Read only and
  20,275 with Read and write, so a commit on the PR set the budgets to 14,000
  and 22,300. It was rebased after P6, keeping both PRs' tests at the end of
  `tests.rs`.
- **P3 (#125)** passes its date bounds to `run_agent_search` as one pair. The
  page's `run_search` passes none.
- **P6 (#129)** left 78 fewer lines in `notes.rs`. A section read also gives
  `images_not_included` when images are left out, as a whole-note read does.
- **P7 (#127)** gave `append_to_journal` its own schema entry, apart from
  `append_to_note`, so only it declares `created`.
- P1, P3, P7, P6, P2 and P4 merged in that order. Each was checked first on
  what `main` would become.

## Not in this plan

- **Semantic search with embeddings.** It would find "syllabus" in a note
  that says "Silabus", but it needs a model and an index on every device.
  The fallback to any word is the cheap half of it.
- **A delete tool.** ADR 0037, decision 11 stands.
- **Writing images.** ADR 0037, decision 10 stands.
- **An `.mcpb` Desktop Extension.** It is still listed for later in
  `mcp-server.md`.
