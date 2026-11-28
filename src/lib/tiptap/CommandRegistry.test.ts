import { describe, expect, it } from 'vitest';
import { CommandRegistry, type SlashCommand } from './CommandRegistry';

function command(over: Partial<SlashCommand> & Pick<SlashCommand, 'id' | 'label'>): SlashCommand {
    return { icon: '', group: 'insert', order: 0, onSelect: () => {}, ...over };
}

function registry(): CommandRegistry {
    const r = new CommandRegistry();
    r.register(command({ id: 'heading', label: 'Heading', group: 'blocks', order: 1 }));
    r.register(
        command({ id: 'document', label: 'Link to a note', order: 3, aliases: ['link document'] }),
    );
    r.register(command({ id: 'todo', label: 'Todo', order: 1, hint: () => '[ ]' }));
    r.register(command({ id: 'image', label: 'Image', phoneLabel: 'Image from photos', order: 5 }));
    return r;
}

describe('filterCommands', () => {
    it('lists Insert before Blocks, each in its own order', () => {
        expect(
            registry()
                .filterCommands('')
                .map((c) => [c.group, c.id]),
        ).toEqual([
            ['insert', 'todo'],
            ['insert', 'document'],
            ['insert', 'image'],
            ['blocks', 'heading'],
        ]);
    });

    it('finds a command by an older name', () => {
        expect(
            registry()
                .filterCommands('link doc')
                .map((c) => c.id),
        ).toEqual(['document']);
    });

    it('carries the hint', () => {
        expect(registry().filterCommands('todo')[0].hint).toBe('[ ]');
    });

    it('names a command for a phone where it has a name for one', () => {
        expect(registry().filterCommands('image', { phone: true })[0].title).toBe(
            'Image from photos',
        );
        expect(registry().filterCommands('photos')[0].title).toBe('Image');
    });
});
