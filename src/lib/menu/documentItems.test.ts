import { describe, expect, it } from 'vitest';
import { documentItems, type DocumentActions } from './documentItems';
import { isAction, tidy, type MenuItem } from './items';

const noop: DocumentActions = {
    open: () => {},
    showTodos: () => {},
    togglePin: () => {},
    rename: () => {},
    exportMarkdown: () => {},
    delete: () => {},
};

function labels(items: MenuItem[]): string[] {
    return items.map((item) => (isAction(item) ? item.label : `(${item.kind})`));
}

describe('documentItems', () => {
    it('offers a note every action, with Delete last and apart', () => {
        expect(
            labels(documentItems({ doc_type: 'note', pinned: false, todo_count: 0 }, noop)),
        ).toEqual([
            'Open',
            'Pin to sidebar',
            'Rename',
            'Export as Markdown',
            '(separator)',
            'Delete note',
        ]);
    });

    it('offers to unpin a pinned note, and to move it when it can', () => {
        const items = documentItems(
            { doc_type: 'note', pinned: true, todo_count: 0 },
            { ...noop, moveDown: () => {} },
            { open: false },
        );
        expect(labels(items)).toEqual([
            'Unpin from sidebar',
            'Move down',
            'Rename',
            'Export as Markdown',
            '(separator)',
            'Delete note',
        ]);
    });

    it('offers a journal only what suits a day', () => {
        expect(
            labels(documentItems({ doc_type: 'journal', pinned: false, todo_count: 0 }, noop)),
        ).toEqual(['Open', 'Export as Markdown']);
    });

    it('marks Delete as removing something', () => {
        const last = documentItems({ doc_type: 'note', pinned: false, todo_count: 0 }, noop).at(-1);
        expect(last && isAction(last) && last.danger).toBe(true);
    });
});

describe('Show its todos', () => {
    it('is offered for a note or journal with todos, after Open', () => {
        const items = documentItems({ doc_type: 'journal', pinned: false, todo_count: 3 }, noop);
        expect(labels(items)).toEqual(['Open', 'Show its todos', 'Export as Markdown']);
    });
});

describe('tidy', () => {
    it('drops separators at either end and doubled ones', () => {
        const sep = { kind: 'separator' } as const;
        const a = { label: 'A', run: () => {} };
        const b = { label: 'B', run: () => {} };
        expect(labels(tidy([sep, a, sep, sep, b, sep]))).toEqual(['A', '(separator)', 'B']);
    });
});
