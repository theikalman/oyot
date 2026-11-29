import type { Editor } from '@tiptap/core';

/**
 * Which part of the / menu a command is listed in: what it puts on the line
 * (a todo, a date, a link, a tag, a picture), or what kind of block it makes
 * the line (a heading, a quote, code, a diagram, a table).
 */
export type CommandGroup = 'insert' | 'blocks';

export const GROUP_LABELS: Record<CommandGroup, string> = {
    insert: 'Insert',
    blocks: 'Blocks',
};

const GROUP_ORDER: readonly CommandGroup[] = ['insert', 'blocks'];

export interface CommandSuggestion {
    id: string;
    title: string;
    icon: string;
    group: CommandGroup;
    hint?: string;
    /** The hint is words, such as a date, rather than something to type. */
    hintIsWords?: boolean;
    command: SlashCommand;
}

export interface SlashCommand {
    id: string;
    label: string;
    /** Where the command is offered from a photo library rather than a file. */
    phoneLabel?: string;
    icon: string;
    group: CommandGroup;
    /** Where in its group it is listed; lower first. */
    order: number;
    /**
     * Quieter words on the right of its row: what it inserts ("Sat, Nov
     * 28"), or what typing does the same ("##"). Asked when the menu opens.
     */
    hint?: () => string;
    /** The hint is words, such as a date, rather than something to type. */
    hintIsWords?: boolean;
    /** Other words it is found by: older names, and what people call it. */
    aliases?: readonly string[];
    onSelect: (props: CommandSelectProps) => void;
}

export interface CommandSelectProps {
    editor: Editor;
    range: { from: number; to: number };
    props?: Record<string, unknown>;
}

function matches(command: SlashCommand, query: string): boolean {
    const words = [command.id, command.label, command.phoneLabel ?? '', ...(command.aliases ?? [])];
    return words.some((word) => word.toLowerCase().includes(query));
}

export class CommandRegistry {
    private commands = new Map<string, SlashCommand>();

    register(command: SlashCommand): void {
        this.commands.set(command.id, command);
    }

    getCommand(id: string): SlashCommand | undefined {
        return this.commands.get(id);
    }

    getAllCommands(): SlashCommand[] {
        return Array.from(this.commands.values());
    }

    /**
     * The commands that match what was typed after the slash, in the order
     * the menu lists them: Insert, then Blocks, each in its own order.
     */
    filterCommands(query: string, options: { phone?: boolean } = {}): CommandSuggestion[] {
        const q = query.trim().toLowerCase();
        return this.getAllCommands()
            .filter((cmd) => matches(cmd, q))
            .sort(
                (a, b) =>
                    GROUP_ORDER.indexOf(a.group) - GROUP_ORDER.indexOf(b.group) ||
                    a.order - b.order,
            )
            .map((cmd) => ({
                id: cmd.id,
                title: (options.phone && cmd.phoneLabel) || cmd.label,
                icon: cmd.icon,
                group: cmd.group,
                hint: cmd.hint?.(),
                hintIsWords: cmd.hintIsWords,
                command: cmd,
            }));
    }
}

export const commandRegistry = new CommandRegistry();
