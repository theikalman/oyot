// Whether the Notes page lists notes as rows or as cards, kept per device
// like its order (see noteOrder.svelte.ts).

export type NotesView = 'list' | 'cards';

const VIEW_KEY = 'oyot:notes-view';

function stored(): NotesView {
    try {
        return localStorage.getItem(VIEW_KEY) === 'cards' ? 'cards' : 'list';
    } catch {
        return 'list';
    }
}

let view = $state<NotesView>(stored());

export const notesView = {
    get value() {
        return view;
    },
    set value(next: NotesView) {
        view = next;
        try {
            localStorage.setItem(VIEW_KEY, next);
        } catch {
            // Remembered until the app closes.
        }
    },
};
