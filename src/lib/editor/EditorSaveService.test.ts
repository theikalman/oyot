import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import * as Y from 'yjs';

// The service talks to Tauri through the repository, which does not exist
// under vitest. Capture the calls instead. What peers are sent is Rust's to
// work out from each save (ADR 0031, decision 4).
const saved: Array<{ docId: string; state: Uint8Array }> = [];
let saveShouldThrow = false;

vi.mock('$lib/sync', () => ({
    documentRepository: {
        saveLocalUpdate: async (docId: string, mergedState: Uint8Array) => {
            if (saveShouldThrow) throw new Error('boom');
            saved.push({ docId, state: mergedState });
        },
    },
}));

const counts: Array<{ docId: string; todo: number; done: number }> = [];
vi.mock('$lib/stores/app', () => ({
    appStore: {
        markDocumentHasContent: () => {},
        setDocumentCounts: (docId: string, todo: number, done: number) =>
            counts.push({ docId, todo, done }),
    },
}));

vi.mock('$lib/services/toast', () => ({
    toasts: { error: () => {} },
}));

const { EditorSaveService, persistSnapshot } = await import('./EditorSaveService');

function docWith(text: string): Y.Doc {
    const ydoc = new Y.Doc();
    ydoc.getText('content').insert(0, text);
    return ydoc;
}

function asDocument(id: string) {
    return { id } as never;
}

// Text a Yjs update decodes to, so a test can assert *which* document's content
// was written rather than just that something was.
function textOf(state: Uint8Array): string {
    const ydoc = new Y.Doc();
    Y.applyUpdate(ydoc, state);
    return ydoc.getText('content').toString();
}

describe('EditorSaveService', () => {
    beforeEach(() => {
        saved.length = 0;
        counts.length = 0;
        saveShouldThrow = false;
        vi.useFakeTimers();
    });

    afterEach(() => {
        vi.useRealTimers();
    });

    it('flushNow writes the document that was set, not one set later', async () => {
        // The regression this guards: the old flush read `this.ydoc` after the
        // editor had already been swapped, writing the incoming document's
        // state under the outgoing document's id.
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc-a'));
        svc.setYDoc(docWith('alpha'));

        const pending = svc.flushNow();

        // Swap in a different document before the write settles.
        svc.setDocument(asDocument('doc-b'));
        svc.setYDoc(docWith('beta'));

        await pending;

        expect(saved).toHaveLength(1);
        expect(saved[0].docId).toBe('doc-a');
        expect(textOf(saved[0].state)).toBe('alpha');
    });

    it('triggerSave coalesces a burst into a single write', async () => {
        const svc = new EditorSaveService({ debounceMs: 100 });
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('hello'));

        svc.triggerSave();
        svc.triggerSave();
        svc.triggerSave();
        expect(saved).toHaveLength(0);

        await vi.advanceTimersByTimeAsync(100);
        expect(saved).toHaveLength(1);
    });

    it('flushNow cancels a pending debounce so the edit is written once', async () => {
        const svc = new EditorSaveService({ debounceMs: 100 });
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('hello'));

        svc.triggerSave();
        expect(svc.hasPendingWrite()).toBe(true);

        await svc.flushNow();
        expect(svc.hasPendingWrite()).toBe(false);
        expect(saved).toHaveLength(1);

        // The cancelled timer must not fire a second write.
        await vi.advanceTimersByTimeAsync(200);
        expect(saved).toHaveLength(1);
    });

    it('flushNow after destroy is a no-op', async () => {
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('hello'));

        svc.destroy();

        expect(svc.flushNow()).toBeNull();
        expect(saved).toHaveLength(0);
    });

    it('destroy cancels a pending write', async () => {
        const svc = new EditorSaveService({ debounceMs: 100 });
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('hello'));

        svc.triggerSave();
        svc.destroy();

        await vi.advanceTimersByTimeAsync(200);
        expect(saved).toHaveLength(0);
    });

    it('an untouched document is not written', () => {
        // A fresh Y.Doc encodes to a 2-byte "empty update", never zero length,
        // so a `=== 0` guard here would let every opened-but-unedited document
        // write a row.
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(new Y.Doc());

        expect(svc.flushNow()).toBeNull();
        expect(saved).toHaveLength(0);
    });

    it('an edit schedules a write that carries it', async () => {
        const ydoc = docWith('shared');
        const svc = new EditorSaveService({ debounceMs: 100 });
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(ydoc);

        ydoc.getText('content').insert(6, '!');
        svc.recordUpdate();
        expect(svc.hasPendingWrite()).toBe(true);

        await vi.advanceTimersByTimeAsync(100);

        expect(saved).toHaveLength(1);
        expect(textOf(saved[0].state)).toBe('shared!');
        expect(svc.hasPendingWrite()).toBe(false);
    });

    // The sidebar badge read whatever the counts had been when the app
    // opened, however many tasks had been ticked since: nothing pushed the
    // new numbers into the store after a save.
    it('pushes the task counts it extracted into the store', async () => {
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('two tasks'));
        svc.setIndexReader(() => ({
            text: 'two tasks',
            linkTargets: [],
            attachmentHashes: [],
            tags: [],
            todos: [
                { ordinal: 0, text: 'one', checked: true, depth: 0 },
                { ordinal: 1, text: 'two', checked: false, depth: 0 },
            ],
            todoCount: 2,
            completedTodoCount: 1,
        }));

        await svc.flushNow();

        expect(counts).toEqual([{ docId: 'doc', todo: 2, done: 1 }]);
    });

    // A failed save was reported to the user and then forgotten. If nothing
    // else was typed, the edit died with the Y.Doc on the next document
    // switch, so the user saw an error and then lost the work anyway.
    it('remembers a failed save as still needing to be written', async () => {
        saveShouldThrow = true;
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('important'));

        await svc.flushNow();

        expect(svc.hasPendingWrite()).toBe(true);
    });

    it('writes again after a failure', async () => {
        const ydoc = docWith('base');
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(ydoc);

        ydoc.getText('content').insert(4, '!');
        svc.recordUpdate();

        saveShouldThrow = true;
        await svc.flushNow();
        expect(saved).toHaveLength(0);

        saveShouldThrow = false;
        await svc.flushNow();

        expect(saved).toHaveLength(1);
        expect(textOf(saved[0].state)).toBe('base!');
        expect(svc.hasPendingWrite()).toBe(false);
    });

    it('a document switch drops the dirty flag', () => {
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc-a'));
        svc.setYDoc(docWith('x'));
        svc.recordUpdate();
        svc.flushNow();

        svc.setDocument(asDocument('doc-b'));
        expect(svc.hasPendingWrite()).toBe(false);
    });

    it('a failed save reports instead of rejecting the caller', async () => {
        saveShouldThrow = true;
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('hello'));

        // Teardown paths call this without awaiting, so it must not produce an
        // unhandled rejection.
        await expect(svc.flushNow()).resolves.toBeUndefined();
    });

    it('recordUpdate after destroy is ignored', () => {
        const svc = new EditorSaveService();
        svc.setDocument(asDocument('doc'));
        svc.setYDoc(docWith('x'));
        svc.destroy();

        svc.recordUpdate();
        expect(svc.hasPendingWrite()).toBe(false);
    });
});

describe('persistSnapshot', () => {
    beforeEach(() => {
        saved.length = 0;
        saveShouldThrow = false;
    });

    it('writes exactly what it was handed', async () => {
        const state = Y.encodeStateAsUpdate(docWith('captured'));
        await persistSnapshot('doc-x', state);

        expect(saved).toEqual([{ docId: 'doc-x', state }]);
    });

    it('skips an empty snapshot', async () => {
        await persistSnapshot('doc-x', new Uint8Array());
        expect(saved).toHaveLength(0);
    });

    it('skips the bare empty Yjs update', async () => {
        const empty = Y.encodeStateAsUpdate(new Y.Doc());
        await persistSnapshot('doc-x', empty);
        expect(saved).toHaveLength(0);
    });

    describe('state', () => {
        beforeEach(() => {
            saveShouldThrow = false;
            vi.useFakeTimers();
        });

        afterEach(() => {
            vi.useRealTimers();
        });

        it('is saving from a change until the write lands', async () => {
            const states: string[] = [];
            const svc = new EditorSaveService({ onStateChange: (s) => states.push(s) });
            svc.setDocument(asDocument('doc-a'));
            svc.setYDoc(docWith('alpha'));
            expect(svc.state).toBe('saved');
            svc.recordUpdate();
            expect(svc.state).toBe('saving');
            await svc.flushNow();
            expect(svc.state).toBe('saved');
            expect(states).toEqual(['saving', 'saved']);
        });

        it('stays saving when another change came while a write was out', async () => {
            const svc = new EditorSaveService();
            svc.setDocument(asDocument('doc-a'));
            svc.setYDoc(docWith('alpha'));
            svc.recordUpdate();
            const write = svc.flushNow();
            svc.recordUpdate();
            await write;
            expect(svc.state).toBe('saving');
            await vi.runAllTimersAsync();
            expect(svc.state).toBe('saved');
        });

        it('says so when a write fails', async () => {
            saveShouldThrow = true;
            const svc = new EditorSaveService();
            svc.setDocument(asDocument('doc-a'));
            svc.setYDoc(docWith('alpha'));
            svc.recordUpdate();
            await svc.flushNow();
            expect(svc.state).toBe('failed');
        });
    });
});
