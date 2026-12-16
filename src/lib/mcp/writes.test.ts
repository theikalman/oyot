import { describe, it, expect, vi } from 'vitest';
import * as Y from 'yjs';
import { CONTENT_FIELD } from '$lib/editor/contentField';
import { rootFromYDoc } from '$lib/editor/headlessIndex';
import { renderNote, revisionOf } from './noteMarkdown';
import { doc, fakeDeps, h, HASH, image, p, t, task, tasks, ydocOf } from './testDocs';
import { blocksOf } from '../../test/blockJson';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const {
    appendToNote,
    appendUnderHeading,
    createNoteWith,
    editNote,
    MAX_EDITABLE_BYTES,
    replaceInNote,
    toggleTodo,
} = await import('./writes');

function setup(...content: unknown[]) {
    const ydoc = ydocOf(doc(...content));
    const docs = new Map([['n1', ydoc]]);
    return { ydoc, docs, ...fakeDeps(docs) };
}

const markdownOf = (ydoc: Y.Doc) => renderNote(rootFromYDoc(ydoc)).markdown;
const revisionNow = (ydoc: Y.Doc) => revisionOf(markdownOf(ydoc));

describe('editNote', () => {
    it('applies a rewrite and gives the new revision', async () => {
        const { ydoc, deps } = setup(p(t('one')), p(t('two')), p(t('three')));
        const result = await editNote(
            'n1',
            'one\n\nTWO\n\nthree\n',
            await revisionNow(ydoc),
            false,
            deps,
        );
        expect(result).toEqual({ status: 'changed', revision: await revisionNow(ydoc), blocks: 1 });
        expect(markdownOf(ydoc)).toBe('one\n\nTWO\n\nthree\n');
    });

    it('takes a 64-character revision read before they were shortened', async () => {
        const { ydoc, deps } = setup(p(t('one')));
        const now = await revisionNow(ydoc);

        const long = await editNote('n1', 'ONE\n', `${now}${'0'.repeat(48)}`, false, deps);
        expect(long.status).toBe('changed');

        const short = await editNote(
            'n1',
            'two\n',
            (await revisionNow(ydoc)).slice(0, 15),
            false,
            deps,
        );
        expect(short.status).toBe('conflict');
    });

    it('refuses a rewrite of a revision the note has moved on from, and gives it as it is now', async () => {
        const { ydoc, deps } = setup(p(t('one')));
        const stale = await revisionNow(ydoc);
        // The user types after the assistant read the note.
        const paragraph = ydoc.getXmlFragment(CONTENT_FIELD).get(0) as Y.XmlElement;
        (paragraph.get(0) as Y.XmlText).insert(3, '!');

        const result = await editNote('n1', 'ONE\n', stale, false, deps);

        expect(result).toEqual({
            status: 'conflict',
            markdown: 'one!\n',
            revision: await revisionNow(ydoc),
        });
        expect(markdownOf(ydoc)).toBe('one!\n');
    });

    it('says when nothing changed', async () => {
        const { ydoc, deps } = setup(p(t('one')));
        const result = await editNote('n1', 'one\n', await revisionNow(ydoc), false, deps);
        expect(result.status).toBe('unchanged');
    });

    it('refuses to rewrite what Markdown cannot carry unless told it may', async () => {
        const sized = image({ src: `oyot-attachment://${HASH}`, alt: `oyot:${HASH}`, width: 320 });
        const { ydoc, deps } = setup(p(t('a')), sized);
        const rewrite = `a\n\n![A cat](oyot-attachment://${HASH})\n`;

        const refused = await editNote('n1', rewrite, await revisionNow(ydoc), false, deps);
        expect(refused).toMatchObject({
            status: 'lossy',
            lossy: [{ index: 1, losses: ["an image's size"] }],
        });
        expect(rootFromYDoc(ydoc).child(1).attrs.width).toBe(320);

        const accepted = await editNote('n1', rewrite, await revisionNow(ydoc), true, deps);
        expect(accepted.status).toBe('changed');
        expect(rootFromYDoc(ydoc).child(1).attrs.alt).toBe('A cat');
    });

    it('refuses to rewrite a note too long to have been read whole', async () => {
        const long = 'x'.repeat(MAX_EDITABLE_BYTES + 1);
        const { ydoc, deps } = setup(p(t(long)));
        const result = await editNote('n1', 'short\n', await revisionNow(ydoc), false, deps);
        expect(result).toEqual({ status: 'too_long', bytes: MAX_EDITABLE_BYTES + 2 });
        expect(markdownOf(ydoc).length).toBe(MAX_EDITABLE_BYTES + 2);
    });
});

describe('replaceInNote', () => {
    it('changes one passage and keeps every other block as the same node', async () => {
        const { ydoc, deps } = setup(p(t('one')), p(t('two apples')), p(t('three')));
        const root = rootFromYDoc(ydoc);
        const [first, third] = [root.child(0), root.child(2)];

        const result = await replaceInNote('n1', 'apples', 'pears', false, false, deps);

        expect(result).toEqual({
            status: 'changed',
            revision: await revisionNow(ydoc),
            blocks: 1,
            replaced: 1,
        });
        expect(markdownOf(ydoc)).toBe('one\n\ntwo pears\n\nthree\n');
        const now = rootFromYDoc(ydoc);
        expect(now.child(0).eq(first)).toBe(true);
        expect(now.child(2).eq(third)).toBe(true);
    });

    it('says when the passage is not in the note, and writes nothing', async () => {
        const { ydoc, deps } = setup(p(t('one')));
        expect(await replaceInNote('n1', 'two', 'x', false, false, deps)).toEqual({
            status: 'not_found',
        });
        expect(markdownOf(ydoc)).toBe('one\n');
    });

    it('refuses a passage that appears more than once unless told to replace all', async () => {
        const { ydoc, deps } = setup(p(t('cat and cat')), p(t('a cat')));
        expect(await replaceInNote('n1', 'cat', 'dog', false, false, deps)).toEqual({
            status: 'ambiguous',
            count: 3,
        });
        expect(markdownOf(ydoc)).toBe('cat and cat\n\na cat\n');

        const all = await replaceInNote('n1', 'cat', 'dog', true, false, deps);
        expect(all).toMatchObject({ status: 'changed', replaced: 3, blocks: 2 });
        expect(markdownOf(ydoc)).toBe('dog and dog\n\na dog\n');
    });

    it('deletes a passage when the replacement is empty', async () => {
        const { ydoc, deps } = setup(p(t('one')), p(t('two')), p(t('three')));
        await replaceInNote('n1', 'two\n\n', '', false, false, deps);
        expect(markdownOf(ydoc)).toBe('one\n\nthree\n');
    });

    it('changes a passage that runs across two blocks', async () => {
        const { ydoc, deps } = setup(p(t('one')), p(t('two')), p(t('three')));
        const result = await replaceInNote('n1', 'one\n\ntwo', 'both', false, false, deps);
        expect(result).toMatchObject({ status: 'changed', replaced: 1 });
        expect(markdownOf(ydoc)).toBe('both\n\nthree\n');
    });

    it('takes the replacement as it is, even with characters replace would read', async () => {
        const { ydoc, deps } = setup(p(t('price: x')));
        await replaceInNote('n1', 'x', '$& $1', false, false, deps);
        expect(markdownOf(ydoc)).toBe('price: $& $1\n');
    });

    it('says when the replacement is what is already there', async () => {
        const { ydoc, deps } = setup(p(t('one')));
        const result = await replaceInNote('n1', 'one', 'one', false, false, deps);
        expect(result).toEqual({
            status: 'unchanged',
            revision: await revisionNow(ydoc),
            replaced: 1,
        });
    });

    it('refuses to change a block Markdown cannot carry unless told it may', async () => {
        const sized = image({ src: `oyot-attachment://${HASH}`, alt: `oyot:${HASH}`, width: 320 });
        const { ydoc, deps } = setup(p(t('a')), sized);
        const alt = `](oyot-attachment://${HASH})`;

        const refused = await replaceInNote('n1', alt, `A cat${alt}`, false, false, deps);
        expect(refused).toMatchObject({
            status: 'lossy',
            lossy: [{ index: 1, losses: ["an image's size"] }],
        });
        expect(rootFromYDoc(ydoc).child(1).attrs.width).toBe(320);

        const accepted = await replaceInNote('n1', alt, `A cat${alt}`, false, true, deps);
        expect(accepted.status).toBe('changed');
        expect(rootFromYDoc(ydoc).child(1).attrs.alt).toBe('A cat');
    });

    it('edits a note too long to rewrite whole', async () => {
        const long = 'x'.repeat(MAX_EDITABLE_BYTES + 1);
        const { ydoc, deps } = setup(p(t('the sentence')), p(t(long)));
        const result = await replaceInNote('n1', 'the sentence', 'a sentence', false, false, deps);
        expect(result).toMatchObject({ status: 'changed', blocks: 1 });
        expect(markdownOf(ydoc).startsWith('a sentence\n\n')).toBe(true);
    });
});

describe('appendToNote', () => {
    it('adds to the end of a note', async () => {
        const { ydoc, deps } = setup(p(t('first')));
        const result = await appendToNote('n1', '- [ ] buy milk\n', deps);
        expect(markdownOf(ydoc)).toBe('first\n\n-   [ ] buy milk\n');
        expect(result).toEqual({ status: 'changed', revision: await revisionNow(ydoc) });
    });

    it('fills a new, empty note rather than leaving a blank line above', async () => {
        const { ydoc, deps } = setup(p());
        await appendToNote('n1', '# Plan\n', deps);
        expect(blocksOf(rootFromYDoc(ydoc))).toEqual([
            { type: 'heading', attrs: { level: 1 }, content: [{ type: 'text', text: 'Plan' }] },
        ]);
    });

    it('changes nothing for nothing', async () => {
        const { deps } = setup(p(t('first')));
        expect((await appendToNote('n1', '   \n', deps)).status).toBe('unchanged');
    });
});

describe('appendUnderHeading', () => {
    const note = () =>
        setup(
            p(t('opening')),
            h(1, 'Plans'),
            p(t('one')),
            p(),
            h(2, 'Ideas'),
            p(t('idea')),
            h(1, 'Ideas'),
            p(t('last')),
        );

    it('adds in the middle of a note, at the end of the section', async () => {
        const { ydoc, deps } = note();
        const result = await appendUnderHeading(
            'n1',
            'two\n',
            { heading: 'plans', occurrence: null },
            deps,
        );
        expect(result).toEqual({ status: 'changed', revision: await revisionNow(ydoc) });
        // After the section's own last words, so it lands below its subsection, and the
        // spacing before the next heading is not pushed down.
        expect(markdownOf(ydoc)).toBe(
            'opening\n\n# Plans\n\none\n\n## Ideas\n\nidea\n\ntwo\n\n# Ideas\n\nlast\n',
        );
    });

    it('adds under the last section, and under a heading by occurrence', async () => {
        const { ydoc, deps } = note();
        await appendUnderHeading('n1', 'end\n', { heading: '# IDEAS', occurrence: 2 }, deps);
        expect(markdownOf(ydoc).endsWith('# Ideas\n\nlast\n\nend\n')).toBe(true);
    });

    it('adds into a section with nothing under its heading', async () => {
        const { ydoc, deps } = setup(h(1, 'Empty'), h(1, 'Next'));
        await appendUnderHeading('n1', 'x\n', { heading: 'Empty', occurrence: null }, deps);
        expect(markdownOf(ydoc)).toBe('# Empty\n\nx\n\n# Next\n');
    });

    it('refuses an unknown or an ambiguous heading and lists the note headings', async () => {
        const { ydoc, deps } = note();
        const before = markdownOf(ydoc);
        const headings = [
            { level: 1, text: 'Plans', occurrence: 1 },
            { level: 2, text: 'Ideas', occurrence: 1 },
            { level: 1, text: 'Ideas', occurrence: 2 },
        ];
        expect(
            await appendUnderHeading('n1', 'x', { heading: 'Nope', occurrence: null }, deps),
        ).toEqual({ status: 'unknown', headings });
        expect(
            await appendUnderHeading('n1', 'x', { heading: 'ideas', occurrence: null }, deps),
        ).toEqual({ status: 'ambiguous', count: 2, headings });
        expect(
            await appendUnderHeading('n1', 'x', { heading: 'plans', occurrence: 2 }, deps),
        ).toEqual({ status: 'occurrence', count: 1, headings });
        expect(markdownOf(ydoc)).toBe(before);
    });

    it('changes nothing when there is nothing to add', async () => {
        const { ydoc, deps } = note();
        const result = await appendUnderHeading(
            'n1',
            '\n',
            { heading: 'Plans', occurrence: null },
            deps,
        );
        expect(result).toEqual({ status: 'unchanged', revision: await revisionNow(ydoc) });
    });
});

describe('toggleTodo', () => {
    it('ticks a task, and gives the tasks as they are when it moved', async () => {
        const { ydoc, deps } = setup(tasks(task('milk'), task('bread')));
        expect(await toggleTodo('n1', 1, 'bread', true, deps)).toEqual({ status: 'changed' });
        expect(markdownOf(ydoc)).toBe('-   [ ] milk\n-   [x] bread\n');
        expect(await toggleTodo('n1', 0, 'bread', true, deps)).toEqual({
            status: 'moved',
            todos: [
                { ordinal: 0, text: 'milk', checked: false, depth: 0 },
                { ordinal: 1, text: 'bread', checked: true, depth: 0 },
            ],
        });
    });
});

describe('createNoteWith', () => {
    it("makes a note through the sidebar's action, then fills it", async () => {
        const { docs, deps, created } = setup(p());
        const { id, revision } = await createNoteWith('Ideas', 'one idea\n', deps);
        expect(created).toEqual(['Ideas']);
        expect(markdownOf(docs.get(id)!)).toBe('one idea\n');
        expect(revision).toBe(await revisionNow(docs.get(id)!));
    });
});
