import type { Node as ProseMirrorNode } from '@tiptap/pm/model';

/**
 * The sections of a note, for an assistant that reads or adds to one part of
 * it (ADR 0037, decision 6).
 *
 * A section is a top-level heading and the top-level blocks after it, up to
 * the next top-level heading of the same or a higher level, so a section
 * holds the sections below it. A heading inside a list or a quote starts
 * nothing. What comes before the first heading is the note's opening, which
 * has no heading. Sections are ranges of top-level block indices, so they
 * line up with `RenderedNote.blocks`.
 *
 * Pure, like `noteMarkdown.ts`, so it can be tested without Tauri.
 */

export interface Section {
    level: number;
    text: string;
    /** Which of the headings with these words this is, counted from 1. */
    occurrence: number;
    /** The heading's block index. */
    start: number;
    /** One past the section's last block. */
    end: number;
    /** Size of the section's Markdown. */
    bytes: number;
    /** Task items in it that are not ticked, at any depth. */
    openTasks: number;
}

export interface Opening {
    end: number;
    bytes: number;
    openTasks: number;
}

export interface Sections {
    /** Null when the note starts with a heading. */
    opening: Opening | null;
    /** The headings with words, in order. */
    headings: Section[];
}

/** A heading as an assistant names it: trimmed, any `#` marks and the case ignored. */
export function headingKey(text: string): string {
    return text
        .trim()
        .replace(/^#+\s*/, '')
        .replace(/\s+/g, ' ')
        .toLowerCase();
}

/** `blocks` is what `renderNote` gave for `root`, one entry per top-level block. */
export function sectionsOf(root: ProseMirrorNode, blocks: readonly string[]): Sections {
    const count = root.childCount;
    const tops: { level: number; text: string }[] = [];
    const at: number[] = [];
    const open: number[] = [];
    root.forEach((node, _offset, index) => {
        open.push(openTasksIn(node));
        if (node.type.name !== 'heading') return;
        at.push(index);
        tops.push({ level: Number(node.attrs.level) || 1, text: node.textContent.trim() });
    });

    const seen = new Map<string, number>();
    const headings: Section[] = [];
    tops.forEach((heading, n) => {
        // An empty heading still ends the section above it, but has no words to be asked for.
        if (!heading.text) return;
        let end = count;
        for (let next = n + 1; next < tops.length; next++) {
            if (tops[next].level <= heading.level) {
                end = at[next];
                break;
            }
        }
        const key = headingKey(heading.text);
        const occurrence = (seen.get(key) ?? 0) + 1;
        seen.set(key, occurrence);
        headings.push({
            level: heading.level,
            text: heading.text,
            occurrence,
            start: at[n],
            end,
            bytes: byteLength(sectionMarkdown(blocks, at[n], end)),
            openTasks: sum(open, at[n], end),
        });
    });

    const firstHeading = at.length > 0 ? at[0] : count;
    const opening =
        firstHeading === 0
            ? null
            : {
                  end: firstHeading,
                  bytes: byteLength(sectionMarkdown(blocks, 0, firstHeading)),
                  openTasks: sum(open, 0, firstHeading),
              };
    return { opening, headings };
}

/** The Markdown of blocks `start` up to `end`, written as `renderNote` writes a note. */
export function sectionMarkdown(blocks: readonly string[], start: number, end: number): string {
    const body = blocks
        .slice(start, end)
        .filter((block) => block.trim().length > 0)
        .join('\n\n');
    return body ? `${body}\n` : '';
}

export type SectionLookup =
    | { status: 'found'; section: Section }
    /** No heading has these words. */
    | { status: 'unknown' }
    /** Several do, and no occurrence was given. */
    | { status: 'ambiguous'; count: number }
    /** The heading exists, but not that many times. */
    | { status: 'occurrence'; count: number };

/** The section an assistant means by `heading`, and `occurrence` when the words repeat. */
export function findSection(
    headings: readonly Section[],
    heading: string,
    occurrence: number | null,
): SectionLookup {
    const key = headingKey(heading);
    const same = headings.filter((section) => headingKey(section.text) === key);
    if (same.length === 0 || !key) return { status: 'unknown' };
    if (occurrence === null) {
        return same.length === 1
            ? { status: 'found', section: same[0] }
            : { status: 'ambiguous', count: same.length };
    }
    const section = same.find((s) => s.occurrence === occurrence);
    return section ? { status: 'found', section } : { status: 'occurrence', count: same.length };
}

/**
 * Where Markdown added to the end of a section goes: after its last block
 * that says anything, so a blank paragraph kept as spacing before the next
 * heading stays there.
 */
export function endOfSection(blocks: readonly string[], section: Section): number {
    for (let i = section.end - 1; i > section.start; i--) {
        if (blocks[i].trim().length > 0) return i + 1;
    }
    return section.start + 1;
}

function openTasksIn(node: ProseMirrorNode): number {
    let n = 0;
    node.descendants((child) => {
        if (child.type.name === 'taskItem' && child.attrs.checked !== true) n++;
        return true;
    });
    return n;
}

function sum(values: readonly number[], from: number, to: number): number {
    return values.slice(from, to).reduce((a, b) => a + b, 0);
}

function byteLength(text: string): number {
    return new TextEncoder().encode(text).length;
}
