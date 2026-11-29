import { documentRepository } from '$lib/sync/client';
import { toggleTodoInDoc } from '$lib/mcp/todos';
import { toasts } from '$lib/services/toast';
import type { TodoHit } from './grouping';

// Ticking a todo from a list of them, the Todos page's on a phone or a
// desktop, without opening the note it is in. The box shows the tick at once
// rather than after the index catches up, which it does on the next
// revision. A todo ticked here stays in its place, though done todos are
// hidden, until the list is filtered again or left, so it does not jump out
// from under the pointer and can be unticked; a toast offers Undo as well.

const UNDO_TEXT_MAX = 60;

export function createTicker() {
    let ticked = $state<Record<string, boolean>>({});
    let stay = $state<Record<string, true>>({});

    const key = (todo: TodoHit) => `${todo.document_id}:${todo.ordinal}`;

    function shortText(todo: TodoHit): string {
        const text = todo.text.trim();
        return text.length > UNDO_TEXT_MAX ? `${text.slice(0, UNDO_TEXT_MAX - 1)}…` : text;
    }

    async function tick(todo: TodoHit, checked: boolean, options: { undo?: boolean } = {}) {
        const k = key(todo);
        ticked[k] = checked;
        stay[k] = true;
        try {
            const outcome = await documentRepository.editDocument(todo.document_id, (ydoc) =>
                toggleTodoInDoc(ydoc, todo.ordinal, todo.text, checked),
            );
            if (outcome === 'moved') {
                delete ticked[k];
                toasts.error('That todo has changed since. Open it to tick it there.');
                return;
            }
            if (checked && options.undo !== false) {
                toasts.info(`Ticked off "${shortText(todo)}"`, {
                    action: { label: 'Undo', run: () => tick(todo, false, { undo: false }) },
                });
            }
        } catch (error) {
            console.error('[todos] could not tick a todo:', error);
            delete ticked[k];
            toasts.error('Could not tick that todo');
        }
    }

    return {
        /** Ticked, by this list's own say until the index has caught up. */
        isChecked: (todo: TodoHit) => ticked[key(todo)] ?? todo.checked,
        /** Ticked or unticked from this list, so kept in view. */
        stays: (todo: TodoHit) => stay[key(todo)] === true,
        tick,
        /** The index caught up: what it says is what is so. */
        caughtUp(): void {
            ticked = {};
        },
        /** The list changed under the user: done todos may go. */
        letGo(): void {
            stay = {};
        },
    };
}

export type Ticker = ReturnType<typeof createTicker>;
