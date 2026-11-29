import { describe, it, expect } from 'vitest';
import { matchesShortcut } from './findShortcut';

describe('matchesShortcut', () => {
    it('finds every shortcut for an empty query', () => {
        expect(matchesShortcut('  ', 'Bold', ['Mod-b'], false)).toBe(true);
    });

    it('finds a shortcut by what it does, in any case', () => {
        expect(matchesShortcut('BOLD', 'Bold', ['Mod-b'], false)).toBe(true);
        expect(
            matchesShortcut('day before', 'Open the journal for the day before', [], false),
        ).toBe(true);
        expect(matchesShortcut('italic', 'Bold', ['Mod-b'], false)).toBe(false);
    });

    it('finds a shortcut by its keys as the keyboard labels them', () => {
        expect(matchesShortcut('ctrl+b', 'Bold', ['Mod-b'], false)).toBe(true);
        expect(matchesShortcut('Ctrl + B', 'Bold', ['Mod-b'], false)).toBe(true);
        expect(matchesShortcut('⌘b', 'Bold', ['Mod-b'], true)).toBe(true);
        expect(matchesShortcut('ctrl+i', 'Bold', ['Mod-b'], false)).toBe(false);
    });
});
