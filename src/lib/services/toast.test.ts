import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { get } from 'svelte/store';
import { createToastStore } from './toast';

describe('toasts', () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    it('runs its action once and goes away', () => {
        const store = createToastStore();
        const run = vi.fn();
        store.info('Ticked off "Groceries"', { action: { label: 'Undo', run } });
        const [toast] = get(store);
        store.act(toast);
        store.act(toast);
        expect(run).toHaveBeenCalledTimes(1);
        expect(get(store)).toEqual([]);
    });

    it('stays longer when it offers something to do', () => {
        const store = createToastStore();
        store.info('Plain');
        store.info('With Undo', { action: { label: 'Undo', run: () => {} } });
        vi.advanceTimersByTime(3500);
        expect(get(store).map((t) => t.message)).toEqual(['With Undo']);
        vi.advanceTimersByTime(3000);
        expect(get(store)).toEqual([]);
    });

    it('still takes a duration on its own', () => {
        const store = createToastStore();
        store.warning('Stays', 0);
        vi.advanceTimersByTime(60_000);
        expect(get(store)).toHaveLength(1);
    });
});
