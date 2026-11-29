import type { Editor } from '@tiptap/core';
import type { SaveState } from './EditorSaveService';

// The editor on screen, and whether what was typed in it is saved, for
// what sits outside it: the header's "Saved", a phone's Undo and Redo, the
// outline beside the page. Set by Editor.svelte, which owns both.

let editor = $state<Editor | null>(null);
let saveState = $state<SaveState>('saved');

export const openEditor = {
    get editor() {
        return editor;
    },
    get saveState() {
        return saveState;
    },
    set(next: Editor | null): void {
        editor = next;
        saveState = 'saved';
    },
    setSaveState(next: SaveState): void {
        saveState = next;
    },
    /** Let go of it, unless another editor has taken its place since. */
    release(old: Editor | null): void {
        if (editor === old) {
            editor = null;
            saveState = 'saved';
        }
    },
};
