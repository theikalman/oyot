// What an assistant can change in a note, done the way the page does it for
// the user (ADR 0037, decisions 7 to 9).
//
// Every change runs inside the document's write queue through
// `editDocument`, so it lands in the open editor when the note is open and is
// saved and sent to paired devices like any other local edit. Creating and
// renaming go through the same actions the sidebar uses, so the lists update
// as they do for a click.

import type { Node as ProseMirrorNode } from '@tiptap/pm/model';
import type * as Y from 'yjs';
import { extractDocumentIndex } from '$lib/editor/documentIndex';
import { rootFromYDoc } from '$lib/editor/headlessIndex';
import type { SaveImage } from '$lib/import/embeddedImages';
import { applyEdit } from './applyEdit';
import { htmlNote, type HtmlLosses, type HtmlMode } from './htmlNote';
import {
    parseNote,
    renderNote,
    revisionOf,
    REVISION_LENGTH,
    type NoteContext,
} from './noteMarkdown';
import { planEdit, type EditHunk, type LossyBlock } from './planEdit';
import { endOfSection, findSection, sectionsOf, type SectionLookup } from './sections';
import { toggleTodoInDoc, type TodoToggle } from './todos';

/**
 * The longest note, in bytes of Markdown, that can be rewritten whole. Rust
 * cuts a longer one short when it is read (`MAX_MARKDOWN` in
 * src-tauri/src/mcp/notes.rs), and a rewrite sent back from the cut would
 * delete everything after it.
 */
export const MAX_EDITABLE_BYTES = 200_000;

export interface WriteDeps {
    readDocument<T>(docId: string, read: (ydoc: Y.Doc) => T): Promise<T>;
    editDocument<T>(docId: string, edit: (ydoc: Y.Doc) => T): Promise<T>;
    /** Note titles and tags, read fresh for each write. */
    noteContext(): Promise<NoteContext>;
    createNote(title: string): Promise<{ id: string }>;
    createJournal(date: string): Promise<{ id: string }>;
    renameNote(docId: string, title: string): Promise<{ title: string }>;
    /** Store a picture that was inside a page, and return its hash. */
    saveImage: SaveImage;
}

export type EditResult =
    | { status: 'changed'; revision: string; blocks: number }
    | { status: 'unchanged'; revision: string }
    | { status: 'conflict'; revision: string; markdown: string }
    | { status: 'lossy'; lossy: LossyBlock[] }
    | { status: 'too_long'; bytes: number };

/** The note's Markdown as it stands, and its revision. */
async function current(docId: string, deps: WriteDeps) {
    const markdown = await deps.readDocument(
        docId,
        (ydoc) => renderNote(rootFromYDoc(ydoc)).markdown,
    );
    return { markdown, revision: await revisionOf(markdown) };
}

/**
 * Rewrite a note whole, from the revision the assistant read (decisions 7
 * and 8). The revision is checked twice: against a read before, which is
 * where the hash is worked out, and against the Markdown inside the edit
 * itself, which cannot await, so nothing typed in between is overwritten.
 */
export async function editNote(
    docId: string,
    markdown: string,
    revision: string,
    acceptFormattingLoss: boolean,
    deps: WriteDeps,
): Promise<EditResult> {
    const before = await current(docId, deps);
    // Only the first 16 characters count, so a longer revision read before
    // they were shortened still matches.
    const named = revision.slice(0, REVISION_LENGTH);
    if (named.length < REVISION_LENGTH || before.revision !== named)
        return { status: 'conflict', ...before };
    const bytes = new TextEncoder().encode(before.markdown).length;
    if (bytes > MAX_EDITABLE_BYTES) return { status: 'too_long', bytes };

    const outcome = await rewrite(docId, acceptFormattingLoss, deps, (now) =>
        now === before.markdown ? markdown : ({ status: 'conflict' } as const),
    );
    if (outcome.status === 'lossy') return outcome;
    const after = await current(docId, deps);
    if (outcome.status === 'conflict') return { status: 'conflict', ...after };
    if (outcome.status === 'unchanged') return { status: 'unchanged', revision: after.revision };
    return { status: 'changed', revision: after.revision, blocks: outcome.blocks };
}

type Rewrite =
    | { status: 'changed'; blocks: number }
    | { status: 'unchanged' }
    | { status: 'lossy'; lossy: LossyBlock[] };

/**
 * The plan-and-apply steps both edits share, run as one step of the note's
 * write queue. `choose` is given the Markdown the note renders to at that
 * moment and answers with the Markdown it should become, or with a reason
 * to write nothing. It cannot await, so nothing typed in between is
 * overwritten.
 */
async function rewrite<R extends { status: string }>(
    docId: string,
    acceptFormattingLoss: boolean,
    deps: WriteDeps,
    choose: (now: string) => string | R,
): Promise<Rewrite | R> {
    const ctx = await deps.noteContext();
    return deps.editDocument(docId, (ydoc): Rewrite | R => {
        const root = rootFromYDoc(ydoc);
        const markdown = choose(renderNote(root).markdown);
        if (typeof markdown !== 'string') return markdown;
        const plan = planEdit(root, markdown, ctx);
        if (plan.lossy.length > 0 && !acceptFormattingLoss) {
            return { status: 'lossy', lossy: plan.lossy };
        }
        if (plan.hunks.length === 0) return { status: 'unchanged' };
        applyEdit(ydoc, plan.hunks, root.childCount);
        return { status: 'changed', blocks: changedBlocks(plan.hunks) };
    });
}

export type ReplaceResult =
    | { status: 'changed'; revision: string; blocks: number; replaced: number }
    | { status: 'unchanged'; revision: string; replaced: number }
    | { status: 'not_found' }
    | { status: 'ambiguous'; count: number }
    | { status: 'lossy'; lossy: LossyBlock[] };

/**
 * Change a passage of a note, found by exact match. The match is the guard,
 * so no revision is needed: a passage that changed no longer matches and
 * nothing is written. The note is never sent whole, so a long one can be
 * edited.
 */
export async function replaceInNote(
    docId: string,
    oldText: string,
    newText: string,
    replaceAll: boolean,
    acceptFormattingLoss: boolean,
    deps: WriteDeps,
): Promise<ReplaceResult> {
    let replaced = 0;
    const outcome = await rewrite<{ status: 'not_found' } | { status: 'ambiguous'; count: number }>(
        docId,
        acceptFormattingLoss,
        deps,
        (now) => {
            const parts = now.split(oldText);
            const count = parts.length - 1;
            if (count === 0) return { status: 'not_found' };
            if (count > 1 && !replaceAll) return { status: 'ambiguous', count };
            replaced = count;
            // Joined, not passed to `replace`, so `$&` in the text is not a pattern.
            return parts.join(newText);
        },
    );
    if (outcome.status === 'changed') {
        const { revision } = await current(docId, deps);
        return { status: 'changed', revision, blocks: outcome.blocks, replaced };
    }
    if (outcome.status === 'unchanged') {
        const { revision } = await current(docId, deps);
        return { status: 'unchanged', revision, replaced };
    }
    return outcome;
}

/** How many blocks a set of hunks touches, the larger of what goes and what comes. */
function changedBlocks(hunks: EditHunk[]): number {
    return hunks.reduce((n, h) => n + Math.max(h.to - h.from, h.insert.length), 0);
}

/** A heading an assistant named, and which of several with the same words it means. */
export interface HeadingRef {
    heading: string;
    occurrence: number | null;
}

export type AppendResult =
    | { status: 'changed' | 'unchanged'; revision: string }
    /** The heading was not found; `headings` are the note's, to choose from. */
    | (Exclude<SectionLookup, { status: 'found' }> & {
          headings: { level: number; text: string; occurrence: number }[];
      });

/**
 * Add Markdown to the end of a note. A note that is nothing but the one empty
 * paragraph every new note has gets the Markdown instead of it, rather than
 * after a blank line.
 */
export async function appendToNote(
    docId: string,
    markdown: string,
    deps: WriteDeps,
): Promise<{ status: 'changed' | 'unchanged'; revision: string }> {
    return appendBlocks(docId, await blocksOf(markdown, deps), deps);
}

/** Add Markdown to the end of the section `under` names, or say which headings there are. */
export async function appendUnderHeading(
    docId: string,
    markdown: string,
    under: HeadingRef,
    deps: WriteDeps,
): Promise<AppendResult> {
    return appendUnder(docId, await blocksOf(markdown, deps), under, deps);
}

/** The blocks of an assistant's Markdown, without the empty paragraphs it uses for spacing. */
async function blocksOf(markdown: string, deps: WriteDeps): Promise<ProseMirrorNode[]> {
    const ctx = await deps.noteContext();
    const added: ProseMirrorNode[] = [];
    parseNote(markdown, ctx).forEach((node) => {
        if (node.type.name !== 'paragraph' || node.content.size > 0) added.push(node);
    });
    return added;
}

/** Add blocks at the end of a section, looked up inside the edit so nothing typed since moves it. */
async function appendUnder(
    docId: string,
    added: ProseMirrorNode[],
    under: HeadingRef,
    deps: WriteDeps,
): Promise<AppendResult> {
    const outcome = await deps.editDocument(docId, (ydoc) => {
        const root = rootFromYDoc(ydoc);
        const { blocks } = renderNote(root);
        const { headings } = sectionsOf(root, blocks);
        const found = findSection(headings, under.heading, under.occurrence);
        if (found.status !== 'found') {
            const list = headings.map(({ level, text, occurrence }) => ({
                level,
                text,
                occurrence,
            }));
            return { ...found, headings: list };
        }
        if (added.length === 0) return { status: 'unchanged' } as const;
        const at = endOfSection(blocks, found.section);
        applyEdit(ydoc, [{ from: at, to: at, insert: added }], root.childCount);
        return { status: 'changed' } as const;
    });
    if (outcome.status !== 'changed' && outcome.status !== 'unchanged') return outcome;
    return { status: outcome.status, revision: (await current(docId, deps)).revision };
}

async function appendBlocks(
    docId: string,
    added: ProseMirrorNode[],
    deps: WriteDeps,
): Promise<{ status: 'changed' | 'unchanged'; revision: string }> {
    const changed = await deps.editDocument(docId, (ydoc) => {
        const root = rootFromYDoc(ydoc);
        if (added.length === 0) return false;
        const blank =
            root.childCount === 1 &&
            root.firstChild!.type.name === 'paragraph' &&
            root.firstChild!.content.size === 0;
        const from = blank ? 0 : root.childCount;
        applyEdit(ydoc, [{ from, to: root.childCount, insert: added }], root.childCount);
        return true;
    });
    const after = await current(docId, deps);
    return { status: changed ? 'changed' : 'unchanged', revision: after.revision };
}

export interface TodoRow {
    ordinal: number;
    text: string;
    checked: boolean;
    depth: number;
}

/** Tick or untick one task (decision 9). A task that moved comes back with the note's tasks as they are. */
export async function toggleTodo(
    docId: string,
    ordinal: number,
    text: string,
    checked: boolean,
    deps: WriteDeps,
): Promise<{ status: TodoToggle; todos?: TodoRow[] }> {
    return deps.editDocument(docId, (ydoc) => {
        const status = toggleTodoInDoc(ydoc, ordinal, text, checked);
        if (status !== 'moved') return { status };
        const todos = extractDocumentIndex(rootFromYDoc(ydoc)).todos.map(
            ({ ordinal, text, checked, depth }) => ({ ordinal, text, checked, depth }),
        );
        return { status, todos };
    });
}

/** A new note, with `markdown` in it when there is any. */
export async function createNoteWith(
    title: string,
    markdown: string,
    deps: WriteDeps,
): Promise<{ id: string; revision: string }> {
    const { id } = await deps.createNote(title);
    if (markdown.trim()) {
        const { revision } = await appendToNote(id, markdown, deps);
        return { id, revision };
    }
    return { id, revision: (await current(id, deps)).revision };
}

/**
 * A new note made from an HTML page (ADR 0045), and what of the page will not
 * be seen. The content is built first, so a page that cannot be read makes no
 * note. `tooLong` says the note is too long to be
 * read and rewritten whole.
 */
export async function createNoteFromHtml(
    title: string,
    html: string,
    mode: HtmlMode,
    deps: WriteDeps,
): Promise<{ id: string; revision: string; losses: HtmlLosses; tooLong: boolean }> {
    const { blocks, losses } = await htmlNote(
        title,
        html,
        mode,
        await deps.noteContext(),
        deps.saveImage,
    );
    const { id } = await deps.createNote(title);
    await appendBlocks(id, blocks, deps);
    const { markdown, revision } = await current(id, deps);
    const tooLong = new TextEncoder().encode(markdown).length > MAX_EDITABLE_BYTES;
    return { id, revision, losses, tooLong };
}
