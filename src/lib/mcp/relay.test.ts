import { describe, it, expect, vi } from 'vitest';
import * as Y from 'yjs';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const { handleMcpRequest, parseDataUri } = await import('./relay');
const { doc, fakeDeps, h, HASH, image, p, t, task, tasks, ydocOf } = await import('./testDocs');
type Codec = import('./images').Codec;

const DOT = 'data:image/png;base64,iVBORw0KGgo=';

function depsFor(ydoc: Y.Doc, codec?: Partial<Codec>) {
    const { deps } = fakeDeps(new Map([['n1', ydoc]]));
    return { ...deps, codec: { ...deps.codec, ...codec } };
}

describe('handleMcpRequest', () => {
    const note = ydocOf(
        doc(
            p(t('see the cat')),
            image({ src: `oyot-attachment://${HASH}`, alt: 'A cat' }),
            image({ src: DOT, alt: null }),
        ),
    );

    it('renders a note with its revision and images', async () => {
        const read = (await handleMcpRequest('readNote', { docId: 'n1' }, depsFor(note))) as {
            markdown: string;
            revision: string;
            images: unknown[];
        };
        expect(read.markdown).toBe(
            `see the cat\n\n![A cat](oyot-attachment://${HASH})\n\n![](oyot-inline-image://1)\n`,
        );
        expect(read.revision).toMatch(/^[0-9a-f]{16}$/);
        expect(read.images).toEqual([
            { ref: HASH, kind: 'attachment', alt: 'A cat' },
            { ref: '1', kind: 'inline', alt: null },
        ]);
    });

    it('gives an inline image by its id, and refuses one the note does not have', async () => {
        expect(
            await handleMcpRequest('inlineImage', { docId: 'n1', id: '1' }, depsFor(note)),
        ).toEqual({
            mime: 'image/png',
            base64: 'iVBORw0KGgo=',
        });
        await expect(
            handleMcpRequest('inlineImage', { docId: 'n1', id: '2' }, depsFor(note)),
        ).rejects.toThrow('no inline image 2');
    });

    it('redraws an image to fit, and says why when it cannot', async () => {
        const drawn = await handleMcpRequest(
            'prepareImage',
            { mime: 'image/png', base64: 'AAAA', maxBytes: 700_000 },
            depsFor(note),
        );
        expect(drawn).toEqual({
            ok: true,
            mime: 'image/jpeg',
            base64: 'AQID',
            width: 1568,
            height: 1045,
            scaled: true,
            firstFrameOnly: false,
        });

        const broken = await handleMcpRequest(
            'prepareImage',
            { mime: 'image/png', base64: 'AAAA', maxBytes: 700_000 },
            depsFor(note, { decode: () => Promise.reject(new Error('bad')) }),
        );
        expect(broken).toEqual({ ok: false, reason: 'unsupported_type' });
    });

    it('refuses what it does not know', async () => {
        await expect(handleMcpRequest('deleteNote', {}, depsFor(note))).rejects.toThrow(
            'does not know how to deleteNote',
        );
        await expect(handleMcpRequest('readNote', {}, depsFor(note))).rejects.toThrow(
            'docId is missing',
        );
    });
});

describe('outline and sections', () => {
    const note = ydocOf(
        doc(
            p(t('opening')),
            h(1, 'Trip'),
            p(t('two nights')),
            tasks(task('book'), task('pack', true)),
            h(2, 'Food'),
            image({ src: DOT, alt: null }),
            p(t('ramen')),
            h(1, 'Home'),
            image({ src: `oyot-attachment://${HASH}`, alt: 'A cat' }),
        ),
    );

    it('lists the headings with their open tasks and sizes, and the opening', async () => {
        const out = (await handleMcpRequest('outline', { docId: 'n1' }, depsFor(note))) as {
            revision: string;
            bytes: number;
            opening: unknown;
            headings: { text: string; level: number; occurrence: number; open_tasks: number }[];
        };
        expect(out.revision).toMatch(/^[0-9a-f]{16}$/);
        expect(out.opening).toEqual({ bytes: 'opening\n'.length, open_tasks: 0 });
        expect(out.headings.map((s) => [s.text, s.level, s.occurrence, s.open_tasks])).toEqual([
            ['Trip', 1, 1, 1],
            ['Food', 2, 1, 0],
            ['Home', 1, 1, 0],
        ]);
    });

    it('reads one section with the whole note revision and its own images', async () => {
        const whole = (await handleMcpRequest('readNote', { docId: 'n1' }, depsFor(note))) as {
            revision: string;
        };
        const food = (await handleMcpRequest(
            'readSection',
            { docId: 'n1', heading: 'food' },
            depsFor(note),
        )) as { status: string; markdown: string; revision: string; images: unknown[] };
        expect(food.status).toBe('found');
        expect(food.markdown).toBe('## Food\n\n![](oyot-inline-image://1)\n\nramen\n');
        expect(food.revision).toBe(whole.revision);
        expect(food.images).toEqual([{ ref: '1', kind: 'inline', alt: null }]);

        const home = (await handleMcpRequest(
            'readSection',
            { docId: 'n1', heading: 'Home' },
            depsFor(note),
        )) as { images: unknown[] };
        expect(home.images).toEqual([{ ref: HASH, kind: 'attachment', alt: 'A cat' }]);
    });

    it('answers an unknown heading with the headings there are', async () => {
        const out = await handleMcpRequest(
            'readSection',
            { docId: 'n1', heading: 'Nope' },
            depsFor(note),
        );
        expect(out).toMatchObject({ status: 'unknown', headings: [{ text: 'Trip' }, {}, {}] });
    });

    it('adds under a heading when appendNote is given one', async () => {
        const ydoc = ydocOf(doc(h(1, 'A'), p(t('x')), h(1, 'B')));
        const done = (await handleMcpRequest(
            'appendNote',
            { docId: 'n1', markdown: 'y', underHeading: 'a' },
            depsFor(ydoc),
        )) as { status: string };
        expect(done.status).toBe('changed');
        const read = (await handleMcpRequest('readNote', { docId: 'n1' }, depsFor(ydoc))) as {
            markdown: string;
        };
        expect(read.markdown).toBe('# A\n\nx\n\ny\n\n# B\n');
    });
});

describe('parseDataUri', () => {
    it('takes base64 as it is, and encodes text that is not', () => {
        expect(parseDataUri('data:image/gif;base64,R0lG')).toEqual({
            mime: 'image/gif',
            base64: 'R0lG',
        });
        expect(parseDataUri('data:image/svg+xml;charset=utf-8,%3Csvg%2F%3E')).toEqual({
            mime: 'image/svg+xml',
            base64: btoa('<svg/>'),
        });
        expect(() => parseDataUri('https://example.com/a.png')).toThrow();
    });
});
