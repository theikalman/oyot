import { exportAllNotes } from '$lib/export';
import { noteImport } from '$lib/import';
import { openDocument, openNotes } from '$lib/services/navigation';
import { toasts } from '$lib/services/toast';

// Every note out as Markdown, and Markdown or HTML back in: on the Backup
// page on a desktop and in a phone's list of settings.

let exporting = $state(false);

function plural(count: number, noun: string): string {
    return `${count} ${noun}${count === 1 ? '' : 's'}`;
}

function filename(path: string): string {
    return path.split(/[\\/]/).pop() || path;
}

// A Tauri command rejects with a string, not an Error.
function message(error: unknown): string {
    if (typeof error === 'string') return error;
    return error instanceof Error ? error.message : 'unknown error';
}

// The whole corpus is rendered before the save dialog opens, which on a
// large library is a visible wait, so the button says what it is doing and
// cannot be pressed twice.
async function exportNotes(): Promise<void> {
    if (exporting) return;
    exporting = true;
    try {
        const summary = await exportAllNotes();
        // Null means the user closed the save dialog; nothing to report.
        if (!summary) return;

        const parts = [`Exported ${plural(summary.noteCount, 'note')}`];
        if (summary.attachmentCount > 0) {
            parts.push(`and ${plural(summary.attachmentCount, 'image')}`);
        }
        toasts.success(`${parts.join(' ')} to ${filename(summary.path)}`);

        // Both of these are partial exports, and the user is the only one
        // who can tell whether that matters.
        if (summary.missingAttachmentCount > 0) {
            toasts.warning(
                `${plural(summary.missingAttachmentCount, 'image')} could not be included: ` +
                    'their files have not reached this device yet.',
            );
        }
        if (summary.failedTitles.length > 0) {
            toasts.warning(`Could not read the contents of ${summary.failedTitles.join(', ')}.`);
        }
    } catch (error) {
        console.error('Failed to export notes:', error);
        toasts.error(`Export failed: ${message(error)}`);
    } finally {
        exporting = false;
    }
}

/**
 * Import, then show where the notes went: the one note, or Notes with the
 * rest, unless `stillHere` says the user has gone elsewhere since.
 */
async function importNotes(stillHere: () => boolean): Promise<void> {
    const result = await noteImport.start();
    if (!stillHere() || !result || result.notes.length === 0) return;
    if (result.notes.length === 1) await openDocument(result.notes[0].id);
    else await openNotes();
}

export const noteData = {
    get exporting() {
        return exporting;
    },
    get importing() {
        return noteImport.running;
    },
    get importLabel() {
        return noteImport.label;
    },
    exportNotes,
    importNotes,
};
