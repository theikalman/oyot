import { describe, expect, it } from 'vitest';
import type { TodoGroup, TodoHit, TodoSections } from './grouping';
import { filterSections, groupByTag, openByDocument, tagChips, tagsIn } from './filters';

function todo(docId: string, ordinal: number, text: string, checked = false): TodoHit {
    return {
        document_id: docId,
        document_title: docId,
        doc_type: docId.startsWith('j') ? 'journal' : 'note',
        ordinal,
        text,
        checked,
        depth: 0,
    };
}

function group(docId: string, tags: string[], todos: TodoHit[]): TodoGroup {
    return { docId, title: docId, docType: todos[0].doc_type, tags, todos };
}

const sections: TodoSections = {
    journals: [
        group(
            'j1',
            ['work', 'ninjaone'],
            [
                todo('j1', 0, 'Setup insurance #ninjaone #work'),
                todo('j1', 1, 'Prepare data', true),
                todo('j1', 2, 'Meet and greet #work'),
            ],
        ),
    ],
    notes: [
        group(
            'n1',
            ['work'],
            [todo('n1', 0, 'Write the plan #work'), todo('n1', 1, 'Read #notatag')],
        ),
    ],
};

describe('tagsIn', () => {
    it('reads only the tags the document carries', () => {
        expect(tagsIn(sections.notes[0].todos[1], sections.notes[0])).toEqual([]);
        expect(tagsIn(sections.journals[0].todos[0], sections.journals[0])).toEqual([
            'ninjaone',
            'work',
        ]);
    });
});

describe('tagChips', () => {
    it('counts open todos per tag, most first', () => {
        expect(tagChips(sections)).toEqual([
            { name: 'work', count: 3 },
            { name: 'ninjaone', count: 1 },
        ]);
    });
});

describe('filterSections', () => {
    it('keeps only todos with the tag, and drops groups left empty', () => {
        const out = filterSections(sections, { tag: 'ninjaone' });
        expect(out.journals.map((g) => g.todos.map((t) => t.ordinal))).toEqual([[0]]);
        expect(out.notes).toEqual([]);
    });

    it('keeps only the one document', () => {
        const out = filterSections(sections, { docId: 'n1' });
        expect(out.journals).toEqual([]);
        expect(out.notes[0].todos).toHaveLength(2);
    });
});

describe('groupByTag', () => {
    it('puts a todo under each tag it carries, the untagged last', () => {
        const out = groupByTag(sections);
        expect(
            out.map((g) => [g.tag, g.items.map((i) => `${i.group.docId}:${i.todo.ordinal}`)]),
        ).toEqual([
            ['work', ['j1:0', 'j1:2', 'n1:0']],
            ['ninjaone', ['j1:0']],
            [null, ['j1:1', 'n1:1']],
        ]);
    });
});

describe('openByDocument', () => {
    it('counts the open todos in each document that has any', () => {
        expect(openByDocument(sections)).toEqual({
            journals: [{ docId: 'j1', title: 'j1', open: 2 }],
            notes: [{ docId: 'n1', title: 'n1', open: 2 }],
        });
    });
});
