import { describe, expect, it } from 'vitest';
import { renderNote } from './noteMarkdown';
import { endOfSection, findSection, headingKey, sectionMarkdown, sectionsOf } from './sections';
import { doc, h, p, t, task, tasks } from './testDocs';

function sectionsIn(...content: unknown[]) {
    const root = doc(...content);
    const { blocks } = renderNote(root);
    return { blocks, ...sectionsOf(root, blocks) };
}

const bullets = (...texts: string[]) => ({
    type: 'bulletList',
    content: texts.map((text) => ({ type: 'listItem', content: [p(t(text))] })),
});

describe('sectionsOf', () => {
    it('ends a section at the next heading of the same or a higher level', () => {
        const { headings } = sectionsIn(
            h(1, 'Trip'),
            p(t('intro')),
            h(2, 'Food'),
            p(t('ramen')),
            h(3, 'Cheap'),
            p(t('stalls')),
            h(2, 'Sights'),
            p(t('temples')),
            h(1, 'Home'),
            p(t('soon')),
        );
        expect(headings.map((s) => [s.text, s.level, s.start, s.end])).toEqual([
            ['Trip', 1, 0, 8],
            ['Food', 2, 2, 6],
            ['Cheap', 3, 4, 6],
            ['Sights', 2, 6, 8],
            ['Home', 1, 8, 10],
        ]);
    });

    it('keeps what comes before the first heading as the opening', () => {
        const { opening, headings, blocks } = sectionsIn(
            p(t('hello')),
            tasks(task('a')),
            h(1, 'One'),
        );
        expect(opening).toMatchObject({ end: 2, openTasks: 1 });
        expect(opening!.bytes).toBe(sectionMarkdown(blocks, 0, 2).length);
        expect(headings.map((s) => s.text)).toEqual(['One']);
    });

    it('has no opening when the note starts with a heading', () => {
        expect(sectionsIn(h(1, 'One'), p(t('x'))).opening).toBeNull();
    });

    it('is all opening in a note with no headings', () => {
        const { opening, headings } = sectionsIn(p(t('a')), p(t('b')));
        expect(headings).toEqual([]);
        expect(opening).toMatchObject({ end: 2 });
    });

    it('counts duplicate headings in order, whatever their case', () => {
        const { headings } = sectionsIn(h(2, 'Notes'), h(2, 'notes '), h(2, 'Other'));
        expect(headings.map((s) => [s.text, s.occurrence])).toEqual([
            ['Notes', 1],
            ['notes', 2],
            ['Other', 1],
        ]);
    });

    it('does not start a section at a heading inside a list or a quote', () => {
        const { headings, opening } = sectionsIn(
            { type: 'blockquote', content: [h(1, 'Quoted')] },
            {
                type: 'bulletList',
                content: [{ type: 'listItem', content: [p(t('item')), h(1, 'Nested')] }],
            },
        );
        expect(headings).toEqual([]);
        expect(opening).toMatchObject({ end: 2 });
    });

    it('counts open tasks at any depth and the size of the Markdown in bytes', () => {
        const { headings, blocks } = sectionsIn(
            h(1, 'Plan'),
            tasks(task('a', false, [tasks(task('b'), task('c', true))]), task('é', true)),
            h(1, 'Done'),
            tasks(task('d', true)),
        );
        expect(headings[0].openTasks).toBe(2);
        expect(headings[1].openTasks).toBe(0);
        expect(headings[1].bytes).toBe(sectionMarkdown(blocks, 2, 4).length);
    });

    it('lets an empty heading end the section above it without being listed', () => {
        const { headings } = sectionsIn(
            h(1, 'A'),
            p(t('x')),
            { type: 'heading', attrs: { level: 1 } },
            p(t('y')),
        );
        expect(headings.map((s) => [s.text, s.end])).toEqual([['A', 2]]);
    });
});

describe('findSection', () => {
    const { headings } = sectionsIn(h(1, 'Ideas'), h(1, 'Ideas'), h(1, 'Plans'));

    it('matches by words, ignoring case, spacing and leading # marks', () => {
        for (const said of ['plans', '  PLANS ', '## Plans', '#Plans']) {
            expect(findSection(headings, said, null)).toMatchObject({ status: 'found' });
        }
    });

    it('refuses an unknown heading', () => {
        expect(findSection(headings, 'Nope', null)).toEqual({ status: 'unknown' });
        expect(findSection(headings, '##', null)).toEqual({ status: 'unknown' });
    });

    it('refuses repeated words unless the occurrence says which', () => {
        expect(findSection(headings, 'ideas', null)).toEqual({ status: 'ambiguous', count: 2 });
        const second = findSection(headings, 'ideas', 2);
        expect(second).toMatchObject({ status: 'found', section: { start: 1 } });
        expect(findSection(headings, 'ideas', 3)).toEqual({ status: 'occurrence', count: 2 });
    });

    it('accepts occurrence 1 for a heading that is not repeated', () => {
        expect(findSection(headings, 'Plans', 1)).toMatchObject({ status: 'found' });
        expect(findSection(headings, 'Plans', 2)).toEqual({ status: 'occurrence', count: 1 });
    });
});

describe('headingKey', () => {
    it('drops marks, case and extra spaces', () => {
        expect(headingKey('  ### Big   Plans ')).toBe('big plans');
    });
});

describe('sectionMarkdown and endOfSection', () => {
    it('writes blocks as renderNote does, leaving out the empty ones', () => {
        expect(sectionMarkdown(['a', '', 'b'], 0, 3)).toBe('a\n\nb\n');
        expect(sectionMarkdown(['', ''], 0, 2)).toBe('');
    });

    it('adds after the last block that says something, before spacing paragraphs', () => {
        const { blocks, headings } = sectionsIn(h(1, 'A'), p(t('x')), p(), h(1, 'B'));
        expect(endOfSection(blocks, headings[0])).toBe(2);
        expect(endOfSection(blocks, headings[1])).toBe(4);
    });

    it('adds straight after a heading with nothing under it', () => {
        const { blocks, headings } = sectionsIn(h(1, 'A'), p(), h(1, 'B'));
        expect(endOfSection(blocks, headings[0])).toBe(1);
    });

    it('lists a bullet list as one block of its section', () => {
        const { headings } = sectionsIn(h(1, 'A'), bullets('x', 'y'), h(1, 'B'));
        expect(headings[0]).toMatchObject({ start: 0, end: 2 });
    });
});
