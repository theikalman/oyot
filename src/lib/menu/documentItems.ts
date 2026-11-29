import type { DocumentSummary } from '$lib/types';
import type { MenuItem } from './items';

// What can be done to a note or a journal, the same rows wherever its menu
// opens: a row on the Notes page, a pinned note in the sidebar, the header of
// the open document. Built from plain callbacks so it can be tested without
// the app around it; documentMenu.ts wires them to the app.

export interface DocumentActions {
    open: () => unknown;
    /** The Todos page, narrowed to this document's. */
    showTodos: () => unknown;
    togglePin: () => unknown;
    rename: () => unknown;
    exportMarkdown: () => unknown;
    delete: () => unknown;
    /** Move a pinned note up or down the sidebar, where there is a place to. */
    moveUp?: () => unknown;
    moveDown?: () => unknown;
}

export interface DocumentMenuOptions {
    /** Leave out Open, where the document is the one on screen. */
    open?: boolean;
}

export function documentItems(
    doc: Pick<DocumentSummary, 'doc_type' | 'pinned' | 'todo_count'>,
    act: DocumentActions,
    options: DocumentMenuOptions = {},
): MenuItem[] {
    const items: MenuItem[] = [];
    if (options.open ?? true) items.push({ label: 'Open', icon: 'open', run: act.open });
    if (doc.todo_count > 0)
        items.push({ label: 'Show its todos', icon: 'todos', run: act.showTodos });

    if (doc.doc_type === 'note') {
        items.push(
            doc.pinned
                ? { label: 'Unpin from sidebar', icon: 'pin-off', run: act.togglePin }
                : { label: 'Pin to sidebar', icon: 'pin', run: act.togglePin },
        );
        if (act.moveUp) items.push({ label: 'Move up', icon: 'chevron-up', run: act.moveUp });
        if (act.moveDown)
            items.push({ label: 'Move down', icon: 'chevron-down', run: act.moveDown });
        items.push({ label: 'Rename', icon: 'edit', run: act.rename });
    }

    items.push({ label: 'Export as Markdown', icon: 'download', run: act.exportMarkdown });

    // A journal is its day, so it is not renamed or deleted from a menu: its
    // day's journal would only come back the next time the day is opened.
    if (doc.doc_type === 'note') {
        items.push(
            { kind: 'separator' },
            { label: 'Delete note', icon: 'trash', danger: true, run: act.delete },
        );
    }
    return items;
}
