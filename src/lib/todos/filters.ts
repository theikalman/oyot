import { todoSegments } from './todoText';
import type { TodoGroup, TodoHit, TodoSections } from './grouping';

// Narrowing and regrouping the Todos page's rows: by a tag, by the one
// document they are in, and under each tag instead of each document. Pure,
// so the page and the phone's list read the same rules.

/** The tags a todo carries in its own words, chips only, not hashes typed by hand. */
export function tagsIn(todo: TodoHit, group: TodoGroup): string[] {
    return todoSegments(todo.text, group.tags).flatMap((s) => (s.kind === 'tag' ? [s.name] : []));
}

export interface TagChip {
    name: string;
    /** How many open todos carry it. */
    count: number;
}

/** The tags open todos carry, most used first, then by name. */
export function tagChips(sections: TodoSections): TagChip[] {
    const counts = new Map<string, number>();
    for (const group of [...sections.journals, ...sections.notes]) {
        for (const todo of group.todos) {
            if (todo.checked) continue;
            for (const tag of new Set(tagsIn(todo, group))) {
                counts.set(tag, (counts.get(tag) ?? 0) + 1);
            }
        }
    }
    return [...counts]
        .map(([name, count]) => ({ name, count }))
        .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}

export interface TodoFilter {
    /** Only todos carrying this tag. */
    tag?: string | null;
    /** Only this document's todos. */
    docId?: string | null;
}

/** The sections with only what the filter lets through, empty groups gone. */
export function filterSections(sections: TodoSections, filter: TodoFilter): TodoSections {
    const keep = (groups: TodoGroup[]) =>
        groups
            .filter((group) => !filter.docId || group.docId === filter.docId)
            .map((group) =>
                filter.tag
                    ? {
                          ...group,
                          todos: group.todos.filter((todo) =>
                              tagsIn(todo, group).includes(filter.tag as string),
                          ),
                      }
                    : group,
            )
            .filter((group) => group.todos.length > 0);
    return { journals: keep(sections.journals), notes: keep(sections.notes) };
}

/** One todo with the document it is in, for a list grouped some other way. */
export interface PlacedTodo {
    todo: TodoHit;
    group: TodoGroup;
}

export interface TagGroup {
    /** Null for the todos that carry no tag. */
    tag: string | null;
    items: PlacedTodo[];
}

/**
 * The same todos under each tag they carry, instead of under each
 * document: a todo with two tags is under both. Tags with the most open
 * todos first; the untagged last.
 */
export function groupByTag(sections: TodoSections): TagGroup[] {
    const byTag = new Map<string | null, PlacedTodo[]>();
    for (const group of [...sections.journals, ...sections.notes]) {
        for (const todo of group.todos) {
            const tags = [...new Set(tagsIn(todo, group))];
            for (const tag of tags.length > 0 ? tags : [null]) {
                const items = byTag.get(tag) ?? [];
                items.push({ todo, group });
                byTag.set(tag, items);
            }
        }
    }
    const open = (items: PlacedTodo[]) => items.filter((item) => !item.todo.checked).length;
    return [...byTag]
        .map(([tag, items]) => ({ tag, items }))
        .sort((a, b) => {
            if (a.tag === null) return 1;
            if (b.tag === null) return -1;
            return open(b.items) - open(a.items) || a.tag.localeCompare(b.tag);
        });
}

export interface OpenIn {
    docId: string;
    title: string;
    open: number;
}

/** Where the open todos are: each document with any, most first. */
export function openByDocument(sections: TodoSections): { journals: OpenIn[]; notes: OpenIn[] } {
    const count = (groups: TodoGroup[]) =>
        groups
            .map((group) => ({
                docId: group.docId,
                title: group.title,
                open: group.todos.filter((todo) => !todo.checked).length,
            }))
            .filter((row) => row.open > 0)
            .sort((a, b) => b.open - a.open);
    return { journals: count(sections.journals), notes: count(sections.notes) };
}
