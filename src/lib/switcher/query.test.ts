import { describe, expect, it } from 'vitest';
import { groupStep, parseQuery } from './query';

describe('parseQuery', () => {
    it('reads > as the commands', () => {
        expect(parseQuery('> go to todos ')).toEqual({ commands: true, text: 'go to todos' });
        expect(parseQuery('>')).toEqual({ commands: true, text: '' });
    });

    it('reads anything else as words to find', () => {
        expect(parseQuery('  nixi ')).toEqual({ commands: false, text: 'nixi' });
        expect(parseQuery('a > b')).toEqual({ commands: false, text: 'a > b' });
    });
});

describe('groupStep', () => {
    const groups = ['Notes', 'Notes', 'Notes', 'Journals', 'Journals', 'Tags'];

    it('moves to the first row of the next group, round to the first', () => {
        expect(groupStep(groups, 1, false)).toBe(3);
        expect(groupStep(groups, 3, false)).toBe(5);
        expect(groupStep(groups, 5, false)).toBe(0);
    });

    it('moves back to the start of this group, then the one before', () => {
        expect(groupStep(groups, 4, true)).toBe(3);
        expect(groupStep(groups, 3, true)).toBe(0);
        expect(groupStep(groups, 0, true)).toBe(5);
    });

    it('stays put with nothing listed', () => {
        expect(groupStep([], 0, false)).toBe(0);
    });
});
