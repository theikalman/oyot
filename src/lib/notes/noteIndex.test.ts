import { describe, it, expect } from 'vitest';
import {
    DEFAULT_NOTE_ORDER,
    editedAgo,
    editedLabel,
    filterNotes,
    nextNoteOrder,
    NOTE_ORDERS,
    notesOf,
    noteStatus,
    parseNoteOrder,
    pinnedNotes,
    sortNotes,
    type NoteOrder,
} from './noteIndex';
import { tagsByDocument } from '$lib/tags/documentTags';
import type { DocumentSummary } from '$lib/types';

function doc(
    id: string,
    title: string,
    docType: string,
    extra: Partial<DocumentSummary> = {},
): DocumentSummary {
    return {
        id,
        doc_type: docType,
        title,
        todo_count: 0,
        completed_todo_count: 0,
        created_at: 0,
        updated_at: 0,
        has_content: true,
        pinned: false,
        pin_position: null,
        ...extra,
    };
}

describe('notesOf', () => {
    it('takes the notes and leaves the journals', () => {
        const notes = notesOf([doc('j1', '2026-09-14', 'journal'), doc('n1', 'Groceries', 'note')]);

        expect(notes.map((n) => n.id)).toEqual(['n1']);
    });

    it('lists the newest note first', () => {
        const notes = notesOf([
            doc('n1', 'Oldest', 'note', { created_at: 10 }),
            doc('n2', 'Newest', 'note', { created_at: 30 }),
            doc('n3', 'Middle', 'note', { created_at: 20 }),
        ]);

        expect(notes.map((n) => n.title)).toEqual(['Newest', 'Middle', 'Oldest']);
    });

    // The store appends a note made during a session at the end, and the list
    // has to put it first all the same.
    it('orders by creation, not by where the store happens to hold a note', () => {
        const notes = notesOf([
            doc('n1', 'Loaded at startup', 'note', { created_at: 10 }),
            doc('n2', 'Made just now', 'note', { created_at: 20 }),
        ]);

        expect(notes[0].title).toBe('Made just now');
    });

    it('keeps two notes made in the same millisecond in one order', () => {
        const a = doc('a', 'A', 'note', { created_at: 10 });
        const b = doc('b', 'B', 'note', { created_at: 10 });

        expect(notesOf([b, a]).map((n) => n.id)).toEqual(['a', 'b']);
        expect(notesOf([a, b]).map((n) => n.id)).toEqual(['a', 'b']);
    });

    it('leaves the list it was given as it was', () => {
        const documents = [
            doc('n1', 'Old', 'note', { created_at: 10 }),
            doc('n2', 'New', 'note', { created_at: 20 }),
        ];
        notesOf(documents);

        expect(documents.map((d) => d.id)).toEqual(['n1', 'n2']);
    });
});

describe('pinnedNotes', () => {
    it('keeps only the pinned notes, newest first', () => {
        const pinned = pinnedNotes([
            doc('n1', 'Pinned, old', 'note', { pinned: true, created_at: 10 }),
            doc('n2', 'Not pinned', 'note', { created_at: 20 }),
            doc('n3', 'Pinned, new', 'note', { pinned: true, created_at: 30 }),
        ]);

        expect(pinned.map((n) => n.title)).toEqual(['Pinned, new', 'Pinned, old']);
    });

    it('lists notes in the order they were put, whenever they were made', () => {
        const pinned = pinnedNotes([
            doc('n1', 'Second', 'note', { pinned: true, pin_position: '5', created_at: 30 }),
            doc('n2', 'Third', 'note', { pinned: true, pin_position: '7', created_at: 20 }),
            doc('n3', 'First', 'note', { pinned: true, pin_position: '3', created_at: 10 }),
        ]);

        expect(pinned.map((n) => n.title)).toEqual(['First', 'Second', 'Third']);
    });

    // A note just pinned has no place yet, and that is what puts it on top.
    it('lists a note never placed above the ones that were, newest first', () => {
        const pinned = pinnedNotes([
            doc('n1', 'Placed', 'note', { pinned: true, pin_position: '3', created_at: 40 }),
            doc('n2', 'New, old', 'note', { pinned: true, created_at: 10 }),
            doc('n3', 'New, newer', 'note', { pinned: true, created_at: 20 }),
        ]);

        expect(pinned.map((n) => n.title)).toEqual(['New, newer', 'New, old', 'Placed']);
    });

    // Two devices can each move a note into one gap and land on one position.
    // Every device has to break that the same way, whatever order it holds
    // them in.
    it('agrees on two notes at one position, whichever came first', () => {
        const a = doc('a', 'A', 'note', { pinned: true, pin_position: '5', created_at: 10 });
        const b = doc('b', 'B', 'note', { pinned: true, pin_position: '5', created_at: 20 });

        expect(pinnedNotes([a, b]).map((n) => n.id)).toEqual(['b', 'a']);
        expect(pinnedNotes([b, a]).map((n) => n.id)).toEqual(['b', 'a']);
    });

    // Nothing offers a pin on a journal, and the section is for notes, so one
    // that arrived pinned from somewhere has no place in it.
    it('leaves out a pinned journal', () => {
        expect(pinnedNotes([doc('j1', '2026-09-14', 'journal', { pinned: true })])).toEqual([]);
    });
});

describe('filterNotes', () => {
    const notes = [doc('n1', 'Groceries', 'note'), doc('n2', 'House move', 'note')];

    it('matches part of a title, whatever its case', () => {
        expect(filterNotes(notes, 'GROC').map((n) => n.id)).toEqual(['n1']);
        expect(filterNotes(notes, 'se mo').map((n) => n.id)).toEqual(['n2']);
    });

    it('keeps every note for a blank filter', () => {
        expect(filterNotes(notes, '   ')).toEqual(notes);
    });

    it('finds nothing when nothing matches', () => {
        expect(filterNotes(notes, 'holiday')).toEqual([]);
    });

    describe('with tags', () => {
        const tagged = [
            doc('n1', 'Homework', 'note'),
            doc('n2', 'Chores', 'note'),
            doc('n3', 'Reading list', 'note'),
        ];
        const tags = tagsByDocument([
            { document_id: 'n2', name: 'home' },
            { document_id: 'n2', name: 'weekend' },
            { document_id: 'n3', name: 'deep work' },
        ]);
        const ids = (query: string) => filterNotes(tagged, query, tags).map((n) => n.id);

        // The chips are on the row, so what they say is as much a way to find
        // a note as its title is.
        it('matches a note by any of its tags as well as by its title', () => {
            expect(ids('weekend')).toEqual(['n2']);
            expect(ids('home')).toEqual(['n1', 'n2']);
        });

        // A chip reads "#home". Typed that way, the filter asks about tags,
        // and a note titled "Homework" is not what was meant.
        it('looks at tags alone when the filter starts with a hash', () => {
            expect(ids('#home')).toEqual(['n2']);
            expect(ids('#read')).toEqual([]);
        });

        it('spells a tag the way tags are stored, whatever case and spacing it is typed in', () => {
            expect(ids('#Deep   Work')).toEqual(['n3']);
            expect(ids('DEEP')).toEqual(['n3']);
        });

        // Where typing a tag begins, and it already narrows the list.
        it('keeps every note with a tag at all for a hash on its own', () => {
            expect(ids('#')).toEqual(['n2', 'n3']);
        });
    });
});

describe('noteStatus', () => {
    it('says when nothing has been written', () => {
        expect(noteStatus(doc('n1', 'Empty', 'note', { has_content: false }))).toBe(
            'Nothing written yet',
        );
    });

    it('counts the todos still open', () => {
        const one = doc('n1', 'One', 'note', { todo_count: 3, completed_todo_count: 2 });
        const two = doc('n2', 'Two', 'note', { todo_count: 3, completed_todo_count: 1 });

        expect(noteStatus(one)).toBe('1 open todo');
        expect(noteStatus(two)).toBe('2 open todos');
    });

    it('says when every todo is done', () => {
        const one = doc('n1', 'One', 'note', { todo_count: 1, completed_todo_count: 1 });
        const all = doc('n2', 'All', 'note', { todo_count: 4, completed_todo_count: 4 });

        expect(noteStatus(one)).toBe('1 todo, done');
        expect(noteStatus(all)).toBe('4 todos, all done');
    });

    it('says nothing about a note with writing and no todos', () => {
        expect(noteStatus(doc('n1', 'Prose', 'note'))).toBe('');
    });
});

describe('sortNotes', () => {
    it('puts the most recently edited first', () => {
        const a = doc('a', 'A', 'note', { updated_at: 10 });
        const b = doc('b', 'B', 'note', { updated_at: 30 });
        expect(sortNotes([a, b], 'edited').map((n) => n.id)).toEqual(['b', 'a']);
        expect(sortNotes([a, b], 'created').map((n) => n.id)).toEqual(['a', 'b']);
    });

    const named = (...titles: string[]) => titles.map((title) => doc(title, title, 'note'));
    const byName = (notes: DocumentSummary[]) => sortNotes(notes, 'name').map((n) => n.title);

    it('puts names in alphabetical order, whatever their case', () => {
        expect(byName(named('banana', 'Cherry', 'apple'))).toEqual(['apple', 'banana', 'Cherry']);
    });

    it('reads the numbers in a name as numbers', () => {
        expect(byName(named('Week 10', 'Week 2', 'Week 1'))).toEqual([
            'Week 1',
            'Week 2',
            'Week 10',
        ]);
    });

    it('keeps an accented name by its plain letter', () => {
        expect(byName(named('Zoo', 'Éclair', 'Apple'))).toEqual(['Apple', 'Éclair', 'Zoo']);
    });

    it('keeps two notes of the same name in one order, however they arrive', () => {
        const a = doc('a', 'Same', 'note');
        const b = doc('b', 'same', 'note');

        expect(sortNotes([a, b], 'name').map((n) => n.id)).toEqual(['a', 'b']);
        expect(sortNotes([b, a], 'name').map((n) => n.id)).toEqual(['a', 'b']);
    });

    it('leaves the list it was given as it was', () => {
        const notes = named('b', 'a');

        sortNotes(notes, 'name');

        expect(notes.map((n) => n.title)).toEqual(['b', 'a']);
    });

    it('gives a filtered list the same order', () => {
        const notes = notesOf([
            doc('n1', 'Zebra plan', 'note', { created_at: 30 }),
            doc('n2', 'Apple plan', 'note', { created_at: 20 }),
            doc('n3', 'Shopping', 'note', { created_at: 10 }),
        ]);

        const shown = sortNotes(filterNotes(notes, 'plan'), 'name');

        expect(shown.map((n) => n.id)).toEqual(['n2', 'n1']);
    });
});

describe('note orders', () => {
    it('lists by name until told otherwise', () => {
        expect(DEFAULT_NOTE_ORDER).toBe('name');
        expect(parseNoteOrder(null)).toBe('name');
    });

    it('keeps an order it knows', () => {
        for (const order of NOTE_ORDERS) expect(parseNoteOrder(order)).toBe(order);
    });

    it('falls back to the default on anything else', () => {
        expect(parseNoteOrder('size')).toBe('name');
        expect(parseNoteOrder(3)).toBe('name');
    });

    it('steps through every order and back to the first', () => {
        const seen: NoteOrder[] = [NOTE_ORDERS[0]];
        while (seen.length < NOTE_ORDERS.length) seen.push(nextNoteOrder(seen[seen.length - 1]));

        expect(seen).toEqual([...NOTE_ORDERS]);
        expect(nextNoteOrder(seen[seen.length - 1])).toBe(NOTE_ORDERS[0]);
    });
});

describe('editedLabel', () => {
    const now = new Date(2026, 9, 25, 15, 0);
    const at = (y: number, m: number, d: number) => new Date(y, m, d, 9, 0).getTime();

    it('names the last few days by how long ago they were', () => {
        expect(editedLabel(at(2026, 9, 25), now)).toBe('Today');
        expect(editedLabel(at(2026, 9, 24), now)).toBe('Yesterday');
        expect(editedLabel(at(2026, 9, 22), now)).toBe('3 days ago');
    });

    it('gives a date after a week, with the year once it is not this one', () => {
        expect(editedLabel(at(2026, 9, 11), now)).toBe('Oct 11');
        expect(editedLabel(at(2025, 11, 31), now)).toBe('Dec 31, 2025');
    });
});

describe('editedAgo', () => {
    const now = new Date(2026, 9, 24, 15, 0);
    const ago = (minutes: number) => now.getTime() - minutes * 60_000;

    it('counts minutes, then hours, within today', () => {
        expect(editedAgo(ago(0), now)).toBe('Edited just now');
        expect(editedAgo(ago(1), now)).toBe('Edited 1 minute ago');
        expect(editedAgo(ago(2), now)).toBe('Edited 2 minutes ago');
        expect(editedAgo(ago(61), now)).toBe('Edited 1 hour ago');
        expect(editedAgo(ago(14 * 60), now)).toBe('Edited 14 hours ago');
    });

    it('names the day once it was another one', () => {
        expect(editedAgo(ago(16 * 60), now)).toBe('Edited yesterday');
        expect(editedAgo(new Date(2026, 9, 11, 9).getTime(), now)).toBe('Edited Oct 11');
    });
});
