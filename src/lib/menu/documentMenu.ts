import type { DocumentSummary } from '$lib/types';
import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { openDocument } from '$lib/services/navigation';
import { setPinned } from '$lib/services/documentActions';
import { toasts } from '$lib/services/toast';
import { exportOneNote } from '$lib/export/exportNotes';
import { documentItems, type DocumentMenuOptions } from './documentItems';
import type { MenuItem } from './items';

// A document's menu, wired to the app. Renaming and deleting ask first in a
// dialog that belongs to the page the menu opened on, so those two come in
// from the caller; the rest are the same everywhere.

export interface DocumentMenuCallbacks extends DocumentMenuOptions {
    onRename: (doc: DocumentSummary) => void;
    onDelete: (doc: DocumentSummary) => void;
    onMoveUp?: () => void;
    onMoveDown?: () => void;
}

export async function togglePin(doc: DocumentSummary): Promise<void> {
    try {
        await setPinned(doc.id, !doc.pinned);
    } catch (error) {
        console.error('[menu] could not change the pin:', error);
        toasts.error(doc.pinned ? 'Could not unpin this note' : 'Could not pin this note');
    }
}

export async function exportMarkdown(doc: DocumentSummary): Promise<void> {
    try {
        const summary = await exportOneNote(doc);
        if (!summary) return;
        const file = summary.path.split(/[\\/]/).pop() ?? summary.path;
        toasts.success(`Exported "${doc.title}" to ${file}`);
        if (summary.missingAttachmentCount > 0) {
            toasts.warning(
                summary.missingAttachmentCount === 1
                    ? 'An image is not on this device yet, so it could not be included'
                    : `${summary.missingAttachmentCount} images are not on this device yet, so they could not be included`,
            );
        }
    } catch (error) {
        console.error('[menu] could not export:', error);
        toasts.error(`Could not export "${doc.title}"`);
    }
}

export function documentMenu(doc: DocumentSummary, callbacks: DocumentMenuCallbacks): MenuItem[] {
    return documentItems(
        doc,
        {
            open: () => openDocument(doc.id),
            // eslint-disable-next-line svelte/no-navigation-without-resolve -- resolved, with a query added
            showTodos: () => goto(`${resolve('/todos')}?doc=${encodeURIComponent(doc.id)}`),
            togglePin: () => togglePin(doc),
            rename: () => callbacks.onRename(doc),
            exportMarkdown: () => exportMarkdown(doc),
            delete: () => callbacks.onDelete(doc),
            moveUp: callbacks.onMoveUp,
            moveDown: callbacks.onMoveDown,
        },
        callbacks,
    );
}
