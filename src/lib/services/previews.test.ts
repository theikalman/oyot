import { beforeEach, describe, expect, it, vi } from 'vitest';

const asked: string[][] = [];
vi.mock('@tauri-apps/api/core', () => ({
    invoke: async (_cmd: string, args: { ids: string[] }) => {
        asked.push(args.ids);
        return args.ids
            .filter((id) => id !== 'empty')
            .map((id) => ({ id, preview: `words of ${id}` }));
    },
}));

const { loadPreviews } = await import('./previews');
const { bumpIndexRevision } = await import('$lib/stores/derivedIndex');

describe('loadPreviews', () => {
    beforeEach(() => {
        asked.length = 0;
        bumpIndexRevision();
    });

    it('asks once for what it has not read, empty ones included', async () => {
        const first = await loadPreviews(['a', 'empty']);
        expect([...first]).toEqual([['a', 'words of a']]);
        await loadPreviews(['a', 'empty', 'b']);
        expect(asked).toEqual([['a', 'empty'], ['b']]);
    });

    it('asks again once any document has changed', async () => {
        await loadPreviews(['a']);
        bumpIndexRevision();
        await loadPreviews(['a']);
        expect(asked).toEqual([['a'], ['a']]);
    });
});
