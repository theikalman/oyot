import type { Node as ProseMirrorNode } from '@tiptap/pm/model';
import { textOf } from '$lib/tiptap/attrValues';
import { normalizeTagName, TAG_NODE_NAME } from '$lib/tiptap/tags';

// What the panel beside a long journal or note lists (see OutlinePanel): its
// sections with how many todos are still open in each, the tags it carries
// with how often, and the notes it links to. Read from the open editor's
// document, so it is current as the user types, with no save in between.

export interface OutlineSection {
    /** The heading's words, or null for what comes before the first heading. */
    title: string | null;
    /** Where the heading starts in the document; 0 for the top of the page. */
    pos: number;
    level: number;
    /** Unticked task items between this heading and the next. */
    open: number;
}

export interface OutlineTag {
    name: string;
    count: number;
}

export interface Outline {
    sections: OutlineSection[];
    tags: OutlineTag[];
    /** Ids of the documents linked to, in the order they first appear. */
    links: string[];
}

/** Headings deeper than this are detail, not sections. */
const DEEPEST = 3;

export function outlineOf(doc: ProseMirrorNode): Outline {
    const top: OutlineSection = { title: null, pos: 0, level: 0, open: 0 };
    const sections: OutlineSection[] = [top];
    const tags = new Map<string, number>();
    const links: string[] = [];

    doc.descendants((node, pos) => {
        switch (node.type.name) {
            case 'heading': {
                const level = Number(node.attrs.level) || 1;
                const title = node.textContent.trim();
                if (level <= DEEPEST && title) sections.push({ title, pos, level, open: 0 });
                return true;
            }
            case 'taskItem':
                if (node.attrs.checked !== true) sections[sections.length - 1].open++;
                return true;
            case TAG_NODE_NAME: {
                const name = normalizeTagName(textOf(node.attrs.name) ?? '');
                if (name) tags.set(name, (tags.get(name) ?? 0) + 1);
                return false;
            }
            case 'documentLink': {
                const target = node.attrs.targetId;
                if (typeof target === 'string' && target && !links.includes(target)) {
                    links.push(target);
                }
                return false;
            }
            default:
                return true;
        }
    });

    // The top of the page is a section only when something is above the
    // first heading, or there is no heading to start from at all.
    const first = sections[1];
    const hasTop = !first || first.pos > 0;

    return {
        sections: hasTop ? sections : sections.slice(1),
        // Most used first, then by name, as the Tags page sorts by count.
        tags: [...tags]
            .map(([name, count]) => ({ name, count }))
            .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name)),
        links,
    };
}

/**
 * The section the reader is in: the last one whose heading is at or above
 * the top of what is shown. `tops` is each section's position from the top
 * of the scroller, in the outline's order.
 */
export function sectionAt(tops: readonly number[], scrollTop: number, slack = 24): number {
    let at = 0;
    for (let i = 0; i < tops.length; i++) {
        if (tops[i] <= scrollTop + slack) at = i;
        else break;
    }
    return at;
}
