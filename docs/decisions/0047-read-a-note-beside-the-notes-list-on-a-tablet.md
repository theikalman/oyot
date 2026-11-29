# 0047: Read a note beside the notes list on a tablet

- **Status:** Proposed
- **Date:** 2026-11-29
- **Extends:** [0015](0015-the-url-is-the-open-document.md)

## Context

The redesign draws Notes on a tablet as a split view: the list of notes on
the left, the open note on the right, and a divider between them that can be
dragged. Until now, Notes was a list, and opening a note replaced it with the
note: on a tablet in landscape that left a column of text in the middle of a
wide screen and a trip back to the list for each next note.

ADR 0015 made the URL the open document: `/doc/<id>` is a note, and opening
one is a navigation, so Back and links work. A split view has to keep that.
So there are three things to decide: which route draws the split, what the
other route does at the same size, and where the divider's width lives.

## Decision

**1. The URL still names the open document.** On a tablet (700 to 1199px
wide), `/doc/<id>` for a note draws the notes list on its left, the note
marked in it. Picking another note is the same navigation as anywhere else,
so Back goes to the previous note and a link to a note still opens it.

**2. `/notes` on a tablet draws the same list, with "Pick a note" where the
note goes.** The list is one component, `NotesList`, in both routes. Moving
from `/notes` to a note keeps its place on screen; the list is drawn again
by the other route, so a filter typed on `/notes` is not carried over.

**3. The split is the workspace's, not the Notes page's.** `WorkspaceShell`
takes a `split` pane and draws it to the left of the page's header and body,
with the divider. A journal, or any other page, passes none and is drawn as
before. A phone never splits, and a desktop keeps its own Notes page and its
full-width notes.

**4. The divider is dragged between 280 and 480px, remembered on the device**
(`oyot:split-width`), as the order and view of Notes are. A double click puts
it back to 360px, and with focus on it the arrow keys move it 16px.

## Alternatives considered

- **A nested route, `/notes/<id>`.** It would make the list a layout around
  the note, which is what a split view is. It would also give a note two
  addresses, and every link to a note, and Back, would have to know which
  one to use. Rejected for one address per note.
- **Keeping the open note in Notes page state.** No navigation, so no Back
  and no link to the note open in the split. Rejected for the reasons of
  ADR 0015.

## Consequences

- A note's page knows about the notes list at one size. Kept to a snippet
  passed to the shell, guarded by `viewport.tablet`.
- The list's filter does not survive moving between `/notes` and a note. If
  that matters it can move into a small store like the sort order.
- On a desktop, Notes and a note are still separate pages; the outline beside
  a note (Phase 1) is what the wider screen gets instead.
