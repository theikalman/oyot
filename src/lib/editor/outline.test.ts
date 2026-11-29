import { describe, expect, it } from 'vitest';
import { Schema, type Node as PMNode } from '@tiptap/pm/model';
import { outlineOf, sectionAt } from './outline';

const schema = new Schema({
    nodes: {
        doc: { content: 'block+' },
        paragraph: { group: 'block', content: 'inline*' },
        heading: { group: 'block', content: 'inline*', attrs: { level: { default: 1 } } },
        text: { group: 'inline' },
        documentLink: {
            group: 'inline',
            inline: true,
            atom: true,
            attrs: { targetId: { default: null }, title: { default: null } },
        },
        tag: { group: 'inline', inline: true, atom: true, attrs: { name: { default: null } } },
        taskList: { group: 'block', content: 'taskItem+' },
        taskItem: { content: 'paragraph block*', attrs: { checked: { default: false } } },
    },
});

const t = (s: string) => schema.text(s);
const para = (...content: PMNode[]) => schema.nodes.paragraph.create(null, content);
const h = (level: number, text: string) =>
    schema.nodes.heading.create({ level }, text ? [t(text)] : []);
const doc = (...content: PMNode[]) => schema.nodes.doc.create(null, content);
const tag = (name: string) => schema.nodes.tag.create({ name });
const link = (targetId: string) => schema.nodes.documentLink.create({ targetId, title: 'x' });
const task = (checked: boolean, text: string, ...nested: PMNode[]) =>
    schema.nodes.taskItem.create({ checked }, [para(t(text)), ...nested]);
const tasks = (...items: PMNode[]) => schema.nodes.taskList.create(null, items);

const brief = (d: PMNode) => outlineOf(d).sections.map((s) => [s.title, s.open]);

describe('outlineOf', () => {
    it('counts open todos under each heading, starting at the top of the page', () => {
        const d = doc(
            tasks(task(false, 'insurance')),
            h(2, 'EMR'),
            tasks(task(false, 'data'), task(true, 'done'), task(false, 'beta')),
            h(2, 'Misc'),
            para(t('nothing to do')),
        );
        expect(brief(d)).toEqual([
            [null, 1],
            ['EMR', 2],
            ['Misc', 0],
        ]);
    });

    it('has no top of the page when a heading opens it', () => {
        expect(brief(doc(h(1, 'Plan'), para(t('x'))))).toEqual([['Plan', 0]]);
    });

    it('is the top of the page alone without headings', () => {
        expect(brief(doc(para(t('just words'))))).toEqual([[null, 0]]);
    });

    it('counts nested todos, and leaves out deep and empty headings', () => {
        const d = doc(
            h(1, 'A'),
            tasks(task(false, 'parent', tasks(task(false, 'child')))),
            h(4, 'Too deep'),
            h(2, ''),
            tasks(task(false, 'still A')),
        );
        expect(brief(d)).toEqual([['A', 3]]);
    });

    it('lists tags by how often they appear, and links once each in order', () => {
        const d = doc(
            para(tag('work'), t(' '), tag('ninjaone'), t(' '), link('n2')),
            para(tag('Work'), t(' '), link('n1'), t(' '), link('n2')),
        );
        const o = outlineOf(d);
        expect(o.tags).toEqual([
            { name: 'work', count: 2 },
            { name: 'ninjaone', count: 1 },
        ]);
        expect(o.links).toEqual(['n2', 'n1']);
    });
});

describe('sectionAt', () => {
    it('is the last section that has reached the top', () => {
        expect(sectionAt([0, 300, 900], 0)).toBe(0);
        expect(sectionAt([0, 300, 900], 290)).toBe(1);
        expect(sectionAt([0, 300, 900], 2000)).toBe(2);
    });
});
