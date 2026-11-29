# Plan: close the gaps between the redesign and the app

The redesign lives in the "Oyot UI Redesign" design canvas
(https://claude.ai/artifact/QDhiVqGtnyj4if4kAiiWfu): an overview of
principles and parts, 14 desktop screens (1440 x 900), 2 tablet screens
(1180 x 820) and 10 phone screens (390 x 844). Most of it was built on
2026-10-25 (the commits from `678cd4f` to `5a5e07a`). This plan lists what is
still different, screen by screen, and how to close each gap.

## How this was checked (2026-11-28)

Every artboard's source was read and compared with the Svelte code that draws
the same screen, plus the desktop screenshot of Today on 0.0.37-alpha. The
running app was not rendered at each size, so differences of a few pixels in
spacing or type are not listed. Each item below ends with a visual check for
that reason.

## Already matching the design

These were checked and need no work beyond the shared parts in Phase 0:

- The frame and the raised sheet, Geist and Geist Mono, the scheme tokens, tag
  hues picked from the name (`678cd4f`, `16ef2f0`).
- The desktop sidebar: logo, new note, hide sidebar, Search or jump to with
  its keys, the five places with counts, the month calendar with dots, Pinned
  with open counts and +, the sync row, Help, Settings and the version.
- The Read and Edit switch, the floating formatting pill while writing, and
  tick boxes that strike through when done.
- Journals on desktop: List, Month and Year, the year strip with its legend,
  Hide empty days, folded runs of empty days, pinch and Ctrl-scroll zoom.
- Phone: tab bar, drawer, swipe between days, the week strip with its pull
  handle, the journal head, Notes with pinned cards, swipe rows and the
  long-press sheet, Todos with chips and swipes, Settings as grouped cards,
  pull to check on Devices.
- Settings joins the workspace: the sidebar swaps to the sections, with Back
  to Oyot and Esc.

## Status

- Phase 0: done on `feat/redesign-foundations` (2026-11-28). Differences from
  the plan below:
  - F1: windows from 700 to 768px wide now get the desktop layout, as the
    tablet's rail (G13) is not built yet. Single pages' 480 and 640px queries
    are unchanged.
  - F3: Show its todos is not in the menus yet; it comes with the Todos
    filter (G9). Journals have no Rename or Delete in their menu, as a day's
    journal would only come back. So far the sidebar's pinned notes and the
    Notes page use the menu.
  - F4: a tooltip shows the keys as one key cap ("Ctrl+K"), the way the
    sidebar's search box already did.
  - D1: the opening words, not the first line: the index has no lines.
  - The changelog gets its entries with the version bump.
- Phase 1: done on `feat/redesign-foundations` (2026-11-28). Differences from
  the plan below:
  - G1: the note's pin stays a button in the header beside More, as T-Notes
    draws it, as well as being in More.
  - G2: a note's head is left out on a phone, whose bar already names it.
  - G3: the panel lists headings down to level 3; the bar of links under
    the page stays where the panel is not shown.
  - G4: the card reads from a new `document_peek` command rather than the
    todo index, and shows the opening words when no todo is open. It
    replaces the day's native tooltip.
  - Decision 2 is done: the calendar's Today button is gone.
- Phase 2: done on `feat/redesign-foundations` (2026-11-28). Differences from
  the plan below:
  - G8: pinned cards cannot be dragged to reorder on the Notes page; the
    sidebar and the menu's Move up and Move down still reorder them. In the
    List view the pinned notes are cards only, not rows as well.
  - G9: Group by offers By day or note and By tag (decision 5). A ticked
    todo stays in place until the list is filtered, grouped or searched
    again, or the page is left. Show its todos joined the document menu.
  - G10: rows on the tag's pane have no menu of their own yet.
  - G7: the preview is the real editor, read-only, with every press inside
    it held back, since nothing there saves. On a desktop a click on a row
    chooses it and Enter, a double click or Open opens it. Counts beside
    Notes and Journals come from All's results, or from the choice itself.
  - G11: the opening words, from D1, sit before a day's tags.
- Phase 3: done on `feat/redesign-foundations` (2026-11-29). Differences from
  the plan below:
  - G5: Quote and Table joined the Blocks, and Email and Emoji stay in
    Insert. On a phone the menu still opens at the caret, placed clear of
    the keyboard as before, rather than docked full width; its rows are
    44px on any touch screen. The emoji list and the tag and link pickers
    share its new look.
  - G16: the edge swipe still opens the drawer while writing.
- Phase 4: done on `feat/redesign-foundations` (2026-11-29). Differences from
  the plan below:
  - G6: up to two notes and four journals found by what they say join
    those found by title. The > commands are the places, New note, Show
    or hide the sidebar, and Edit or read for the open page; each part of
    the app offers its own while on screen. The sidebar's pen now starts a
    note that is not pinned.
  - G12: Search help marks words with the CSS Custom Highlight API, so a
    webview without it filters without marking. The design's rows for
    zooming images, and the edge swipe going back inside a note, are left
    out of Gestures until the app does them. The basics are eight cards,
    as the page had eight points.
- Phase 5: done on `feat/redesign-foundations` (2026-11-29). Differences from
  the plan below:
  - G13: the rail's logo is the button that opens the full sidebar, so the
    swipe has a visible twin. Header buttons keep their size, with the
    larger tap areas touch screens already had.
  - G14: the panel is left out below 1000px, where the page would be too
    narrow beside it; Journals takes `?view=year` (and `month`) for the
    pinch.
  - G15: done as ADR 0047 records it; the list's filter is not carried
    between `/notes` and a note.
- Phase 6: done on `feat/redesign-foundations` (2026-11-29). Differences from
  the plan: Cancel on Search goes back, or home when there is nothing to go
  back to; a phone's Journals opens a month on a second tap, the first only picks it; the swipe
  tip is shown once per device, until a swipe or a tap; Scan to pair is shown
  only where the app can scan, so not on a desktop build at phone width.
- Next: Phase 7, settings on desktop (G22 to G27).

## The gaps at a glance

| ID  | Gap                                                           | Where                  | Size |
| --- | ------------------------------------------------------------- | ---------------------- | ---- |
| F1  | Three layout sizes (phone, tablet, desktop) and the wide size | all                    | M    |
| F2  | The design's shared parts are not shared                      | all                    | M    |
| F3  | One menu: More buttons, right-click and long-press            | desktop, tablet, phone | M    |
| F4  | Styled tooltips with keys                                     | desktop, tablet        | S    |
| F5  | A page head inside the sheet                                  | desktop, tablet        | M    |
| F6  | Toasts that carry an action (Undo)                            | all                    | S    |
| F7  | The open editor and its save state, shared                    | all                    | S    |
| D1  | A first line for any document                                 | data                   | S    |
| G1  | Document header: breadcrumb, More, outline toggle, Saved      | desktop, tablet        | M    |
| G2  | Document head in the page: eyebrow, title, meta               | desktop, tablet        | S    |
| G3  | Outline panel beside the page                                 | desktop                | L    |
| G4  | Hover a calendar day for what it holds                        | desktop                | M    |
| G5  | The insert menu (/)                                           | all                    | M    |
| G6  | Quick switcher: subtitles, content matches, commands          | desktop, tablet        | M    |
| G7  | Search: two panes with a preview                              | desktop, tablet        | L    |
| G8  | Notes: pinned cards, a table, hover actions, a fuller menu    | desktop                | M    |
| G9  | Todos: tick in place, cards, tag chips, where they are, Undo  | desktop                | L    |
| G10 | Tags: list and tag on one page                                | desktop, tablet        | M    |
| G11 | Journals: page head and first lines                           | desktop                | S    |
| G12 | Help: side contents, cards, legend, Gestures, search          | desktop                | M    |
| G13 | Tablet: the rail and the edge swipe                           | tablet                 | M    |
| G14 | Tablet Today: calendar and outline beside the page            | tablet                 | M    |
| G15 | Tablet Notes: split view with a divider                       | tablet                 | L    |
| G16 | Phone writing: Undo and Redo bar, its own toolbar             | phone                  | M    |
| G17 | Phone Search                                                  | phone                  | M    |
| G18 | Phone Journals                                                | phone                  | M    |
| G19 | Phone Notes sheet: Show its todos, Export as Markdown         | phone                  | S    |
| G20 | Phone Today: first-run tip and the fade over the tab bar      | phone                  | S    |
| G21 | Phone Devices: Scan to pair and My QR code                    | phone                  | S    |
| G22 | Settings shell: device name, Backup dot, foot                 | desktop                | S    |
| G23 | Settings General: scheme cards, fewer link cards              | desktop                | S    |
| G24 | Keyboard shortcuts: find, badges, hover Change                | desktop                | S    |
| G25 | Devices & sync: two columns, a More menu per device           | desktop                | M    |
| G26 | Backup: status card, Off / Daily / Weekly, History            | desktop                | S    |
| G27 | About: identity card and release timeline                     | desktop                | S    |

Sizes: S is up to a day, M a few days, L a week or more.

## Decisions (settled 2026-11-28)

Each of these went the recommended way.

1. **Shortcut numbers.** The Keyboard shortcuts artboard has Ctrl 1 Search,
   Ctrl 2 Notes, Ctrl 3 Journals, Ctrl 4 Todos and Ctrl 5 Tags. The app has
   Ctrl 1 Today, then Journals, Notes, Todos and Tags, which is the sidebar's
   order and what the overview's "Ctrl 1 to Ctrl 5" describes. Recommended:
   keep the app's numbers and treat the artboard as a sketch.
2. **The sidebar calendar's Today button.** The app has one, the design does
   not, as Today is the first place right above it. Recommended: remove it.
3. **Where Export notes goes.** The design's General page drops the Keyboard,
   Sync, Backup, Data and Help link cards, since the settings sidebar has them.
   Data (export every note as Markdown) has no home in the design.
   Recommended: a card on the Backup page, "Export as Markdown".
4. **Renaming a paired device.** The Devices artboard's More menu has Rename
   for another device. Today a device names itself. Recommended: leave Rename
   out of that menu unless a local nickname is wanted.
5. **Todos "Group by".** The artboard shows "By day or note" only.
   Recommended: By day or note, and By tag.
6. **Notes "Cards" view.** The List and Cards switch has no Cards artboard.
   Recommended: Cards is the pinned-card style for every note, five across.
7. **A stray line in the Today artboard.** D-Today ends with the text "days
   all look right, though I spotted a missing spa", left in by mistake. Remove
   it from the canvas.

## Phase 0: foundations

Built first, because most screens below use them.

### F1. Three layout sizes and the wide size

**Design.** "The layout follows the window, not the device." Phone below
700 px, tablet from 700 to 1199 px with a rail, desktop from 1200 px with the
sidebar, and from 1360 px the outline panel beside the page.

**Now.** One breakpoint, 768 px, kept separately in
[viewport.svelte.ts](../../src/lib/utils/viewport.svelte.ts),
[Sidebar.svelte](../../src/lib/components/Sidebar.svelte) (`SMALL_SCREEN_QUERY`),
[WorkspaceShell.svelte](../../src/lib/components/WorkspaceShell.svelte),
[SettingsShell.svelte](../../src/lib/components/SettingsShell.svelte),
[Toolbar.svelte](../../src/lib/editor/Toolbar.svelte) and
[EditorInstance.svelte](../../src/lib/editor/EditorInstance.svelte), plus 480,
640 and 700 px in single pages. Everything from 769 px up is drawn as a
desktop.

**Plan.**

1. Extend `viewport` with `size: 'phone' | 'tablet' | 'desktop'` and `wide`
   (1360 px and up), each from one `matchMedia`, and keep `phone` as a getter
   so callers do not change.
2. Put the numbers in one place as CSS custom media is not available: export
   `PHONE_MAX = 699`, `TABLET_MAX = 1199`, `WIDE_MIN = 1360` from
   `viewport.svelte.ts`, and write the CSS queries with the same numbers, with
   a comment naming the file.
3. Replace each component's own `matchMedia` with `viewport`. `isSmallScreen()`
   and `startsCollapsed()` in `Sidebar.svelte` read it too.
4. Move the 768 px CSS queries to 699 px where they mean "phone", and decide
   case by case for the 480 and 640 px ones (most mean phone).

**Check.** A unit test for the size from a width. Resize the window across
699/700, 1199/1200 and 1359/1360 and see one change at each.

### F2. The design's shared parts

**Design.** `oyot.css` defines parts every screen uses: `.seg`, `.switch`,
`.select`, `.field` (an input with an icon), `.card` and `.srow`, `.pop` with
`.menu-i`, `.tip`, `.icon-tile`, `.pg-head`, `.pg-title`, `.pg-sub`, `.grp-h`,
`.set-h`, `.cb`, `.ring`, `.toast`.

**Now.** [app.css](../../src/app.css) shares `.badge`, `.btn`, `.kbd`,
`.menu`, `.menu-item`, `.tag-pill`, `.page-bar` and the phone header parts.
`.seg` and `.switch` are written again in Journals, native `<select>` and
checkboxes are used for Sort, Hide completed and the backup schedule, and
older classes remain (`btn-danger`, `modal-btn`, `field-input`).

**Plan.**

1. Port each part from `oyot.css` into `app.css`, mapped onto the app's token
   names (`--bg-primary` for `--sheet`, and so on), keeping the design's
   sizes: 32 px controls, 8 px radius for buttons and rows, 12 to 14 px for
   cards, 6 px for keys and tags.
2. Add `Select.svelte`: a button that looks like the design's `.select` and
   opens a `Menu` (F3) of options, so sorting and grouping stop using the
   platform's dropdown. Keep a native `<select>` on phones, where the system
   picker is the better control.
3. Replace the local `.seg` and `.switch` in Journals, and the checkbox for
   Hide completed on Todos, with the shared ones.

**Check.** Every scheme in Settings, light and dark, with the parts side by
side on a scratch page; text contrast at least 4.5:1.

### F3. One menu for More, right-click and long-press

**Design.** "Rows reveal Pin and More on hover (right-click opens the same
menu)." On touch, a long-press opens every action as a sheet. Menus have an
icon per row, separators, and a red row for removing.

**Now.** The sidebar's pinned list and the Notes page each have a menu of
their own, with text only. No right-click anywhere. Long-press only on phone
Notes ([PhoneNotes.svelte](../../src/routes/notes/PhoneNotes.svelte)).

**Plan.**

1. `Menu.svelte`: the `.pop` with `.menu-i` rows, `{ icon, label, keys?,
danger?, run }` items and separators. Arrow keys, Enter, Esc and a click
   outside close it. Placed at an element or at the pointer, kept on screen.
2. A `use:actions={() => items}` action: right-click opens `Menu` at the
   pointer, and on touch a long-press opens
   [ActionSheet.svelte](../../src/lib/components/ActionSheet.svelte) with the
   same items. It builds on [longpress.ts](../../src/lib/gestures/longpress.ts).
3. `$lib/services/documentMenu.ts` builds the items once, for every place that
   shows them:
   - a note: Open, Pin to sidebar or Unpin, Rename, Show its todos, Export as
     Markdown, then Delete note;
   - a journal: Open, Show its todos, Export as Markdown;
   - a todo: Show in journal (or in note), Copy text;
   - a tag: Open, Its todos, Rename.
4. Export as Markdown for one document: reuse the converter in
   [markdown.ts](../../src/lib/export/markdown.ts) and the save dialog that
   [exportNotes.ts](../../src/lib/export/exportNotes.ts) uses, for one file.
5. Show its todos: `/todos?doc=<id>`, which the Todos page filters by (G9).
6. Use it in the sidebar's pinned rows (replacing their own menu), Notes rows,
   the document header's More (G1), Todos rows, Tags rows and Search results.

**Check.** Unit tests for the item lists. Right-click, keyboard-only and
long-press on a phone each open the same actions.

### F4. Styled tooltips with keys

**Design.** "Hover any icon for its name and keys": a dark `.tip` with the
keys as key caps, such as "Hide sidebar Ctrl \\".

**Now.** The browser's own `title` tooltip, with the keys in brackets, built
by `withKeys` in Sidebar, the document page and WorkspaceShell.

**Plan.**

1. A `use:tip={{ label, shortcut }}` action. One tooltip element mounted in
   [+layout.svelte](../../src/routes/+layout.svelte), shown after 500 ms of
   hover, hidden on press, scroll and Esc, and never on touch
   (`(hover: none)`). Keys come from `customShortcuts.keysFor(id)`, so a
   changed shortcut shows its new keys.
2. Swap `title={withKeys(...)}` for `use:tip` in Sidebar, WorkspaceShell, the
   document page, EditToggle and Toolbar. Keep `aria-label`; drop `title`, so
   there are never two tooltips.

**Check.** Hover each icon button in the sidebar and the header; a changed
shortcut shows in the tip at once.

### F5. A page head inside the sheet

**Design.** Index pages (Notes, Journals, Todos, Tags) have no header bar:
the sheet opens with a 26/32 title, a line under it ("19 notes · 5 pinned")
and the page's controls on the right of the title. Search, Help and Settings
have a slim header with a breadcrumb.

**Now.** Every page gets the 52 px header from WorkspaceShell with a small
title, and the counts are a small grey line in a bar below.

**Plan.**

1. `PageHead.svelte`: `title`, `sub`, and a `tools` snippet, laid out as the
   design's `.pg-head` (padding 28 px 40 px 14 px, title 26/32 at weight 650).
2. A `headless` prop on WorkspaceShell for pages that head themselves. With
   the sidebar hidden, its toggle and the sync status sit at the start of the
   page head instead of in a bar.
3. Use it on Notes, Journals, Todos and Tags (desktop and tablet). The phone
   keeps its own large title.

**Check.** Each index page at 1440 and 900 px wide, sidebar shown and hidden.

### F6. Toasts that carry an action

**Design.** "Ticked off 'Prepare Elmi's data for release'" with Undo, at the
foot of the page.

**Now.** [toast.ts](../../src/lib/services/toast.ts) shows text only.

**Plan.** Give a toast an optional `{ label, run }` action, drawn as a button
in [ToastContainer.svelte](../../src/lib/components/ToastContainer.svelte),
and keep a toast with an action up for 6 seconds. Restyle to the design's
`.toast` (raised, shadow-pop, centred at the bottom of the sheet).

**Check.** A unit test that the action runs once and closes the toast.

### F7. The open editor and its save state

Several gaps need to reach the editor from outside it: the outline (G3), the
header's Saved (G1) and the phone's Undo and Redo (G16).

**Plan.**

1. `$lib/editor/openEditor.svelte.ts`: the editor on screen, set in
   [Editor.svelte](../../src/lib/editor/Editor.svelte) when it is ready and
   cleared when it goes.
2. A `saveState`, `'saved' | 'saving' | 'failed'`, set from
   [EditorSaveService.ts](../../src/lib/editor/EditorSaveService.ts): saving
   while a write is pending, saved after `onSaved`. Today the phone shows
   "Saved" whether or not it is.

**Check.** Unit test on the save service's state changes.

### D1. A first line for any document

The Tags page, the Journals list and the quick switcher show a document's
first line ("Follow up on VPN and Database access"). Document summaries do not
carry text.

**Plan.** A Rust command `document_previews(ids) -> [{ id, preview }]`
that reads the indexed plain text (already stored for search, see
[documentIndex.ts](../../src/lib/editor/documentIndex.ts)) and returns its
opening words, cut at a word near 140 characters. The index joins blocks with
spaces, so there is no first line to take; the opening words read the same on
a one-line row. A small cache on the frontend, cleared on `indexRevision`
([previews.ts](../../src/lib/services/previews.ts)).

**Check.** Rust tests for the cut, empty and deleted documents, and the cap
on how many are asked for at once; a frontend test for the cache.

### G1. Document header

**Design (D-Today, D-Editing).** `‹ ›` first, then `Journals / Saturday, 24
October 2026` as a breadcrumb (Journals is a link), then on the right Read and
Edit, More (…) and the outline toggle. While writing, "✓ Saved" to the left of
the switch. A note (T-Notes): `Notes / Nixiza`, Read and Edit, Unpin, More.

**Now.** [doc/[id]/+page.svelte](../../src/routes/doc/[id]/+page.svelte) puts
the day as the title with Today and the arrows after it, and Edit on the
right. No breadcrumb, no More, no outline toggle, no Saved on desktop.

**Plan.**

1. Give WorkspaceShell a `crumb` (`{ parent: { label, href }, current }`) and
   a `lead` snippet for controls before it. The document page passes the
   arrows as `lead`, and `Journals` or `Notes` as the parent.
2. Move the Today badge out of the header into the page (G2).
3. More (…) opens `Menu` (F3) with the journal or note items.
4. The outline toggle (panel-right icon, pressed while shown) appears from
   1360 px and flips the panel (G3).
5. While editing, "Saving..." or "✓ Saved" from `saveState` (F7), and the
   same on the phone instead of the fixed text.

**Check.** Journal and note, reading and writing, at 1440 px; tooltips name
the keys.

### G2. Document head in the page

**Design.** Above the first line: an eyebrow (Today badge and "Week 43", or
"Note" and "Pinned"), the title at 32/40, and a meta line ("28 open", "6
tags", "Edited 2 minutes ago", or "Writing" while editing).

**Now.** The `journalHead` snippet draws this only on a phone and only for a
journal. On desktop the page starts with the first todo, as the screenshot
shows. A note has no head anywhere.

**Plan.**

1. Draw the head at every size, for journals and notes, through the
   existing `head` slot of Editor.
2. Load tags for the document at every size, not only `phoneJournal`.
3. "Edited 2 minutes ago" from `updated_at`, with a relative formatter
   (extend `editedLabel` in [noteIndex.ts](../../src/lib/notes/noteIndex.ts)
   for minutes and hours), refreshed each minute.
4. The title in the head is the page's title, so the header shows the
   breadcrumb only (G1).

**Check.** A test for the relative times. Today, another day, a pinned note,
an empty note.

### G3. Outline panel beside the page

**Design (D-Today).** A 272 px panel on the right of the sheet, from 1360 px:
"On this page" (Top of the page, then each heading, with its open todos in
orange, the section in view highlighted), "Tags here" (each tag with how many
times it appears, opening the tag), "Links to" (notes this one links to) and
"Linked from" ("No note links here yet." when none).

**Now.** None of it. Backlinks are a one-line bar at the bottom of the editor
([Backlinks.svelte](../../src/lib/editor/Backlinks.svelte)).

**Plan.**

1. `OutlinePanel.svelte`, next to the editor in the document page's body.
2. Sections from the open editor (F7): walk the ProseMirror document on each
   change (debounced 200 ms), cutting at headings level 1 to 3, counting
   unchecked task items in each. A pure function `outlineOf(doc)` so it can
   be tested.
3. Click a section to scroll its heading into view
   (`editor.view.nodeDOM(pos)`). The section in view comes from the
   scroller's position, checked on scroll.
4. Tags here: count tag nodes by name in the same walk.
5. Links to: `extractDocumentIndex(doc).linkTargets`, named from
   `$documents`. Linked from: move the `get_backlinks` call out of
   `Backlinks.svelte` into the panel, and keep the bottom bar only where the
   panel is not shown (below 1360 px, and when the panel is hidden).
6. Shown or hidden by the header toggle (G1), remembered in `localStorage`
   like the sidebar's hidden state.

**Check.** Unit tests for `outlineOf` (no headings, nested lists, ticked and
open items). A long journal: click a section, scroll, see the highlight move.

### G4. Hover a calendar day for what it holds

**Design.** Hovering a day in the sidebar calendar shows a card: "Monday, 26
October" with "In 2 days", its first open todo with a box, "1 open" and its
tags.

**Now.** A `title` naming what the dot means
([CalendarDay.svelte](../../src/lib/components/CalendarDay.svelte)).

**Plan.**

1. `DayPeek.svelte`, opened after 400 ms of hover over a day that has a
   journal, on pointers that hover only.
2. Its todos from the todo index (ADR 0017) for that document, the first two
   open ones; its tags from `loadTagsByDocument`; the relative day from a
   small `relativeDay(date, today)` helper (Today, Yesterday, In 2 days,
   3 days ago, then the date).
3. A day with no journal shows only its date and "Nothing written".

**Check.** A test for `relativeDay`. Hover a past, a future and an empty day.

## Phase 2: the index pages on desktop

### G8. Notes

**Design (D-Notes).** Page head "Notes", "19 notes · 5 pinned", a filter
field, a Sort select ("Last edited"), a List and Cards switch, Import and New
note. Pinned notes as cards five across (icon, title, tags, "4 open" or
"Edited yesterday"). All notes as a table with column headings Title, Tags,
Todos and Edited; Pin and More appear on hover; right-click opens the same
menu (Open, Pin to sidebar, Rename, Export as Markdown, Delete note).

**Now.** [notes/+page.svelte](../../src/routes/notes/+page.svelte) has one
list with a pin and a menu (Rename and Delete) on each row, a native Sort
select and no Edited column.

**Plan.**

1. Page head (F5) with the field, `Select` for sort (F2), the List and Cards
   switch, Import and New note.
2. Pinned cards: reuse the phone's pinned-card markup from
   [PhoneNotes.svelte](../../src/routes/notes/PhoneNotes.svelte) in a
   five-column grid; drag to reorder as in the sidebar
   ([reorder.ts](../../src/lib/gestures/reorder.ts)).
3. The table: a grid of `minmax(0,1fr) 230px 110px 110px 72px`, a heading
   row, Edited from `editedLabel`, Todos as a badge or "None".
4. Row actions on hover only (already so for pointers), More opens `Menu`
   with the note items (F3), right-click too.
5. Cards view: every note as a card (decision 6), the choice remembered.

**Check.** 0, 1 and 200 notes; filter by `#tag`; keyboard through a row's
actions.

### G9. Todos

**Design (D-Todos).** Page head "Todos", "114 open of 367 · 253 done", Find a
todo, Group by, a Hide done switch. A row of tag chips (All tags, the most
used tags, More). Each day or note is a card with a heading row ("Monday, 26
October", "In 2 days", "1 open", "Open journal"). A todo's box ticks it where
it is; it stays in place with "Just now" and a toast offers Undo. Hovering a
row shows "Show in journal" and More. On the right, "Where the open todos
are": journals and notes with a bar and a count, each one a filter.

**Now.** [todos/+page.svelte](../../src/routes/todos/+page.svelte) on desktop
draws each box as a picture, and a click opens the note; the phone already
ticks in place through `toggleTodoInDoc`
([PhoneTodos.svelte](../../src/routes/todos/PhoneTodos.svelte)). No chips on
desktop, no cards, no aside, a checkbox for Hide completed.

**Plan.**

1. Move the phone's `tick()` (optimistic state, `toggleTodoInDoc`, the error
   when the todo has changed) into `$lib/todos/tick.ts` and use it on both.
2. The box becomes a real checkbox; clicking the text still opens the note at
   the todo. A ticked todo stays in its place until the page is left or the
   list is filtered again, marked "Just now".
3. A toast with Undo (F6) that unticks it.
4. Tag chips from the phone, on desktop: the eight most used tags among open
   todos, then More (a `Menu` of the rest). The chosen tag goes in the URL as
   `?tag=`, so Tags' "Its todos" (G10) can link here. Also `?doc=` for Show
   its todos (F3).
5. Group by: By day or note (today's grouping) and By tag (decision 5).
6. Cards with heading rows; "Open journal" or "Open note" as a ghost button.
7. The aside, 280 px, from 1200 px: open counts per document from the todo
   index, bars as a share of the largest, a click filters to that document.

**Check.** Tests for tick and untick through Undo, and for the `?tag=` and
`?doc=` filters. Tick, undo, then tick on another device and see it sync.

### G10. Tags

**Design (D-Tags).** One page with two panes. On the left (380 px): "Tags",
"28 tags", a filter, Name and Notes count as a segmented switch, and each tag
with its # in its hue and its count. On the right, the chosen tag: "#work" at
30 px with the # in its hue, "5 notes and 9 journals", Its todos and Rename;
then Notes (with their other tags and open counts), then Journals (the day, its
first line, and "1 open" or "2 done").

**Now.** Two routes: a list ([tags/+page.svelte](../../src/routes/tags/+page.svelte))
with a native Sort select, and a tag's page
([tags/[name]/+page.svelte](../../src/routes/tags/[name]/+page.svelte)) with
Journals first and no other tags, first lines or done counts.

**Plan.**

1. Keep both URLs. `/tags/[name]` draws the same two-pane page with that tag
   chosen; `/tags` chooses none and says "Pick a tag" on the right. Both
   render one `TagsPage.svelte`.
2. Sort as `.seg` (F2), keeping `tagOrder`.
3. The right pane: Notes first, then Journals; other tags from
   `loadTagsByDocument`; journal first lines from D1; open or done badges as
   on Journals (`shortStatus` in
   [journalViews.ts](../../src/lib/journals/journalViews.ts)).
4. Its todos links to `/todos?tag=<name>` (G9).
5. Below 1200 px (tablet) the list narrows to 300 px; on a phone the two
   routes stay as they are today.

**Check.** Rename a tag from the right pane and see the list update; a tag
that disappears while chosen.

### G7. Search

**Design (D-Search).** A slim header ("Search", "Titles first, then everything
else"). On the left, 560 px: a large field with Clear, All, Notes, Journals,
Todos and Tags as a segmented switch with counts, and results with a kind icon,
the title, a snippet with matches marked, and when on the right ("Note", "2
weeks ago", "Jul 21"). Keys at the foot. On the right, the chosen result:
its kind, "Pinned · 3 matches", previous and next match, Open (Enter), and the
document itself with every match marked.

**Now.** [search/+page.svelte](../../src/routes/search/+page.svelte) is one
column of results, scope as radio pills without counts, no icons, no dates,
no preview.

**Plan.**

1. Two panes from 1200 px; one column below.
2. Counts per scope: run the document search once for all and count by type;
   todos and tags are counted from their own searches, which already run.
3. Result rows to the design: kind icon tile, title, one-line snippet, when
   (`relativeDay` from G4 for journals, "Note" for notes).
4. The preview: a read-only `EditorInstance` (`editable={false}`) of the
   chosen document, with the query marked through the find decorations in
   [findInDocument.ts](../../src/lib/editor/findInDocument.ts), which also
   give previous, next and the match count. Loaded 150 ms after the choice
   settles.
5. Risk: a second open document beside the one in the store. Check how
   `documentRepository.openDocument` counts opens and that remote updates
   still reach both (ADR 0010). If that is not safe, fall back to a static
   preview: the note as Markdown (from
   [noteMarkdown.ts](../../src/lib/mcp/noteMarkdown.ts)) rendered with
   markdown-it, matches marked.
6. Enter opens the chosen result; Esc clears the field.

**Check.** Arrow through results and see the preview follow without lag; a
document changed on another device while previewed.

### G11. Journals

**Design (D-Journals).** As built, plus: the page head (F5), and a day's first
line before its tags when it has one ("Follow up on VPN and Database access").

**Plan.** Page head; first lines from D1 for the days in view; tags keep two
and "+N".

**Check.** A month of days with and without text.

## Phase 3: writing

### G5. The insert menu (/)

**Design (D-Editing, M-Editing).** A raised menu, 304 px, in two groups.
Insert: Todo `[ ]`, Date (today, "Sat, 24 Oct"), Link to a note, Tag `#`,
Image. Blocks: Heading `##`, Code block ` ``` `, Mermaid diagram
` ```mermaid `. Hints on the right, and a foot with "↑ ↓ choose, Enter
insert, Esc close". On a phone it docks above the keyboard, full width, with
44 px rows and "Image from photos".

**Now.**
[SlashSuggestionPopup.svelte](../../src/lib/components/SlashSuggestionPopup.svelte)
is the older look (system font, small shadow, primary background), one flat
list labelled "Insert Todo", "Link Document", "Insert Image" and so on, and no
block commands.

**Plan.**

1. Give each command in
   [CommandRegistry.ts](../../src/lib/tiptap/CommandRegistry.ts) a `group`
   (`insert` or `blocks`), a `hint`, and `aliases` so that "insert todo" and
   "link document" still match.
2. Rename to the design's words: Todo, Date, Link to a note, Tag, Image,
   Emoji, Email.
3. Add Heading, Code block and Mermaid diagram as commands, each running the
   editor command the toolbar runs (and `setCodeBlock({ language:
'mermaid' })`). Consider Table and Quote too.
4. Draw group headings, hints and the foot; restyle to the tokens; on a phone
   dock it above the keyboard with
   [popupPlacement.ts](../../src/lib/tiptap/popupPlacement.ts).
5. Update the Help page and the changelog where they name the old labels
   (Help says "choose Attach Email").

**Check.** Registry tests for grouping and aliases. Type `/`, `/mer`, `/head`
and Enter for each command.

### G16. Phone writing

**Design (M-Editing).** While writing, the bar has Undo and Redo on the left
(in place of the menu), "✓ Saved" in the middle and Done on the right. The
title shrinks to 24 px and the week strip goes. The toolbar above the keyboard
has its own set: Todo list, Bulleted list, Heading, Bold, Italic, Add a tag,
Link to a note, then Hide the keyboard on the right.

**Now.** WorkspaceShell always puts the menu first; the bar then has the month
or the title, the sync dot, a fixed "Saved" and Done. The docked toolbar is
the desktop set.

**Plan.**

1. A `phoneLead` snippet on WorkspaceShell that replaces the menu button. The
   document page passes Undo and Redo while editing, wired to the open editor
   (F7), greyed when `editor.can().undo()` is false.
2. Saved from `saveState` (F7).
3. Hide the week strip and use the smaller title while editing.
4. A `PHONE_TOOLS` list in [toolbarTools.ts](../../src/lib/editor/toolbarTools.ts):
   taskList, bulletList, a Heading button that cycles H1, H2, H3 and plain
   text, bold, italic, Add a tag (runs the tag command), Link to a note (runs
   the link command), and Hide the keyboard (blurs the editor). Toolbar uses it
   below 700 px.

**Check.** On an Android phone: undo and redo through a few edits, add a tag
from the bar, hide the keyboard and see Done still there.

## Phase 4: the quick switcher and Help

### G6. Quick switcher

**Design (D-Switcher).** Rows are two lines: the title with its match marked,
and a quieter line ("Pinned · Onboarding Elmi's Praktik Mandiri Clinic...",
"#nixiza · 2 open todos", "Tag · 4 notes"). Journals are found by what they
say, with the matching line. Tags and the two actions share "Tags and
actions". Create a note is Ctrl Enter; Search everything says "10 results".
The foot adds "Tab, next group" and "Type > for commands, like Go to Todos or
New note".

**Now.** [QuickSwitcher.svelte](../../src/lib/components/QuickSwitcher.svelte)
finds journals by their date only, shows one line per row with "Pinned" on
the right, and has no Ctrl Enter, Tab or `>`.

**Plan.**

1. A `subtitle` per item: for a note, Pinned and its first line (D1), or its
   tags and open todos; for a tag, "Tag · N notes".
2. Content matches: run the document search (the Search page's backend call)
   150 ms after typing stops, and add up to four journals and notes it finds
   that the title ranking did not, with their matching line marked. Its
   total is the "N results" beside Search everything.
3. Merge Tags and Actions into "Tags and actions".
4. Keys: Ctrl Enter creates the note; Tab and Shift Tab move to the next and
   previous group.
5. `>` mode: the query after `>` ranks commands instead: the places, New note,
   Show or hide the sidebar, Switch to Edit, Open Settings, each with its keys.
6. Icon tiles and two-line rows as in the design; the foot as drawn.

**Check.** Ranking tests with content matches; `>todo` then Enter; Tab
through groups.

### G12. Help

**Design (D-Help).** A slim header with "Help" and a Search help field. On the
left, "On this page" with the section in view marked by an accent bar. The
article opens with "How Oyot works"; the basics are six cards with icons;
"What the colours mean" is a card that draws real calendar days (grey dot,
orange dot, today, ring); and there is a Gestures section.

**Now.** [help/+page.svelte](../../src/routes/help/+page.svelte) has the
contents as a row of links at the top, the basics as a list, prose for the
colours, and gestures only in passing.

**Plan.**

1. The contents as a sticky side column from 1200 px, the section in view
   marked as the page scrolls.
2. Search help: filter sections and paragraphs by the words typed, and mark
   them, using the same term matching as Todos
   ([todoSearch.ts](../../src/lib/todos/todoSearch.ts)).
3. The basics as six cards; the colour legend drawn with `CalendarDay`.
4. A Gestures section: the overview's table of "what you do", pointer and
   keys, and touch, with the keys from `customShortcuts`.

**Check.** Every heading reachable from the contents; Ctrl / still opens Help.

## Phase 5: tablet

### G13. The rail and the edge swipe

**Design (T-Today, T-Notes).** From 700 to 1199 px the sidebar folds to a
64 px rail: the logo, Today, Journals, Notes, Todos and Tags, a line, Search,
then at the foot the sync dot and Settings. Swiping in from the left edge opens
the full sidebar over the page. 40 px buttons in the header.

**Now.** Above 768 px the full sidebar shows; below, the phone's drawer and
tab bar.

**Plan.**

1. A `mode` on [Sidebar.svelte](../../src/lib/components/Sidebar.svelte):
   `full`, `rail` or `drawer`. `rail` draws only the icons, each with a tooltip
   (F4) and `aria-label`, and the current place marked.
2. WorkspaceShell: on a tablet, the rail beside the sheet, and the existing
   edge `swipe` opens the full sidebar as an overlay; no tab bar.
3. Header buttons 40 px on a tablet (`(pointer: coarse)` as well as the size).

**Check.** At 1180 and 820 px wide, landscape and portrait, on an Android
tablet or emulator: every place reachable from the rail and from the drawer.

### G14. Tablet Today

**Design (T-Today).** Beside a journal, a 330 px panel with the month calendar
sized for a finger (40 px days) and "On this page" with 44 px rows. Pinching
the calendar goes to the year.

**Plan.** On a tablet the outline panel (G3) shows for journals with
`JournalCalendar` at its head (a `size="touch"` prop), and "Tags here" and the
links left out. Pinching the calendar in, through
[pinch.ts](../../src/lib/gestures/pinch.ts), opens Journals at Year.

**Check.** Tap days, pinch on the calendar, rotate to portrait.

### G15. Tablet Notes split view

**Design (T-Notes).** The notes list (360 px) on the left, a divider with a
grip that can be dragged, and the open note on the right with its own header
(Notes / Nixiza, Read and Edit, Unpin, More).

**Now.** Notes is a list; opening a note replaces it.

**Plan.**

1. The URL stays the open document (ADR 0015). On a tablet, `/doc/[id]` for
   a note draws the notes list on the left, and `/notes` draws the list with
   "Pick a note" on the right.
2. A `NotesList.svelte` taken out of the Notes page, compact rows as T-Notes
   draws them (title, tags, open badge), the open note marked.
3. The divider: drag between 280 and 480 px, remembered in `localStorage`,
   and a double-click resets it.
4. Write an ADR: the split changes what the Notes route and a note's route
   draw on one size.

**Check.** Open notes from the list, use Back, rotate, drag the divider.

## Phase 6: the rest of the phone

### G17. Phone Search

**Design (M-Search).** No menu bar: the field fills the top with Clear and
a Cancel link beside it. Chips for All, Notes, Journals, Todos and Tags with
counts. "10 results, titles first" over rows with an icon, the title, two
lines of snippet and when.

**Plan.** A `PhoneSearch.svelte` the way Notes and Todos have one: Cancel goes
back (or to Today when there is no history), chips use the counts from G7,
rows as drawn. The tab bar stays.

**Check.** Type, change chips, Cancel, and the system back gesture.

### G18. Phone Journals

**Design (M-Journals).** A bar with Back to today, "Journals" and Search. A
switch of Year, Month and Days across the width, Year first and chosen. "2026"
large with "127 days with a journal". The twelve months as dot grids three
across. The chosen month as a card at the foot ("October, 22 days with a
journal · 2 with open todos") that opens it. Spreading two fingers on a month
opens it.

**Now.** The desktop page narrowed: the shell's header, List, Month and Year in
that order, List first.

**Plan.**

1. A `phoneBar` for Journals with Back to today and Search (the switcher or
   the Search page with Journals chosen).
2. On a phone the switch reads Year, Month, Days and starts on Year.
3. The large year and count, and the month card, which a tap on a month
   chooses and a second tap opens.

**Check.** Pinch out on a month, tap through to a day and back.

### G19. Phone Notes sheet

**Design (M-NoteActions).** Below Open, Unpin and Rename: Show its todos,
Export as Markdown and Delete note.

**Plan.** Build the sheet from `documentMenu` (F3), which adds the two
missing actions.

### G20. Phone Today: first-run tip and the fade

**Design (M-Today).** The page fades into the sheet colour above the tab bar,
and a first-run tip says "Swipe for the day before or after".

**Plan.** A fixed gradient above the tab bar, letting touches through. The tip
shows until the first swipe between days, remembered in `localStorage`, and
never with reduced motion asking otherwise.

### G21. Phone Devices

**Design (M-Devices).** This device as a card with its short ID, Rename, and
two buttons, Scan to pair and My QR code. Paired devices as rows with a
status line and a chevron.

**Now.** The same components as desktop, stacked; the QR scan sits inside the
pairing form.

**Plan.** On a phone, put Scan to pair (the scanner from
[PairDeviceForm.svelte](../../src/lib/settings/PairDeviceForm.svelte)) and My
QR code (a sheet with the QR from
[IdentityCard.svelte](../../src/lib/settings/IdentityCard.svelte)) on the
device card, and open a device's details from its row.

**Check.** Pair two phones by QR.

## Phase 7: settings on desktop

### G22. Settings shell

**Design.** "On Aji-ThinkPad-T14s" under Settings; a warning dot on Backup
when there is no backup or the last one failed; the foot has the sync row,
Help and the version (opening About); the breadcrumb's "Settings" opens
General.

**Plan.** In [SettingsShell.svelte](../../src/lib/components/SettingsShell.svelte),
read the device's name from the identity store, the backup state from the
backup store, add the two foot links and make the crumb a link. The phone's
"On Xiaomi HP" line uses the same name.

### G23. Settings General

**Design.** Colour scheme as six cards, three across, each with a small
picture of the app in that scheme and a check on the chosen one; Desktop (keep
running, start at login); AI assistants (a select, and Connected assistants
with How to connect one).

**Now.** Schemes grouped by family; also link cards to Keyboard, Sync, Backup,
Data and Help.

**Plan.** Lay out
[ColorSchemePicker.svelte](../../src/lib/settings/ColorSchemePicker.svelte) as
the 3 x 2 grid; drop the link cards that repeat the settings sidebar; move Data
to Backup (decision 3); AI access as `Select` (F2) and a row for connected
assistants.

### G24. Keyboard shortcuts

**Design.** A Find a shortcut field; Change shows on hover; while recording, a
pill says "Press the new keys" with Cancel; a changed shortcut has a "Changed"
badge and "Reset to Ctrl \\"; a new one has a "New" badge.

**Plan.** Add the field (filter rows by action and keys), and the badges and
per-row reset in [ShortcutRow.svelte](../../src/lib/settings/ShortcutRow.svelte),
which already knows `isChanged`. "New" from a list of shortcut ids added in
the current version.

### G25. Devices & sync

**Design (D-Devices).** Two columns. On the left: This device (icon, name,
"This device", the ID cut in the middle with Copy and QR code, Rename); one
card in two halves for Same network ("Looking · 1 device nearby") and Saved
addresses ("1 device answering", Check now); Paired devices, each with a status
badge, when it last synced, its addresses, Add another address, Disconnect or
Reconnect, and More (Add an address, Remove this device). On the right, a
360 px "Pair a device" card: Same network or Somewhere else, the Node ID field
and Pair.

**Now.** [settings/sync/+page.svelte](../../src/routes/settings/sync/+page.svelte)
stacks the same parts in one column, with Remove as a red button on each
device and the pairing form above the device list.

**Plan.** Lay the page out in two columns from 1200 px with the pairing card
on the right; restyle `IdentityCard`, `LocalNetworkStatus` and
`ConnectedPeerList` to the cards drawn; move Remove into a More menu (F3);
place Background sync below the devices. Rename for another device only if
decision 4 says so.

### G26. Backup

**Design (D-Backup).** A status card at the top ("No backup yet" in the
warning colour, or when and where the last one went) with Back up now; Back up
on a schedule as Off, Daily and Weekly; Import a backup; History with an empty
state.

**Plan.** Restyle [settings/backup/+page.svelte](../../src/routes/settings/backup/+page.svelte)
to these four cards; the schedule's frequency as `.seg` (F2) with its other
choices (time, keep) as `Select`; the export from decision 3 as a fifth card.

### G27. About

**Design (D-About).** An identity card (logo, Oyot, the version as a badge, a
line on what it is, Help and MIT licence), then What's new as a timeline: the
running version open with "You have this", older ones one line each that
open.

**Plan.** Restyle [settings/about/+page.svelte](../../src/routes/settings/about/+page.svelte)
to the card and timeline; MIT licence opens the licence text.

## Order of work

Each phase is one or a few pull requests, and each can ship alone:

1. Phase 0 (F1 to F7, D1), in small pull requests: breakpoints, shared parts,
   menu, tooltip, page head, toast action, editor state, previews.
2. Phase 1, Today on desktop (G1 to G4): the gap the screenshot shows.
3. Phase 2, the index pages (G8, G9, G10, G7, G11).
4. Phase 3, writing (G5, G16).
5. Phase 4, the switcher and Help (G6, G12).
6. Phase 5, tablet (G13 to G15).
7. Phase 6, the rest of the phone (G17 to G21).
8. Phase 7, settings (G22 to G27).

Phases 2, 4 and 7 can run beside each other once Phase 0 is in; Phase 5 needs
F1 and G3. Each pull request adds its changelog entry and, where it changes
what the app does on a size or a route (G15), an ADR.

## Checking each step

- `npm run check`, `npm run lint` and `npm run test`.
- A production build (`npm run build`) for anything that adds or lazy-loads a
  dependency, run in WebKitGTK as well as Chromium.
- The changed screen beside its artboard at the artboard's size, in Latte and
  in Macchiato, using a scratch harness that mounts the real component, as the
  app shows nothing in a plain browser.
- On a phone and a tablet (or an emulator) for every touch gesture.
