import { commandRegistry, type CommandSelectProps, type SlashCommand } from '../CommandRegistry';

// The / menu's Blocks: what kind of block the line becomes. Each does what
// its button in the formatting toolbar does (see toolbarTools.ts), and the
// hint says what typing at the start of a line does the same.

function svg(paths: string): string {
    return `<svg width="20" height="20" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${paths}</svg>`;
}

const HEADING_ICON = svg('<path d="M6 12h12M6 20V4M18 20V4"/>');
const QUOTE_ICON = svg(
    '<path d="M16 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/><path d="M5 3a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2 1 1 0 0 1 1 1v1a2 2 0 0 1-2 2 1 1 0 0 0-1 1v2a1 1 0 0 0 1 1 6 6 0 0 0 6-6V5a2 2 0 0 0-2-2z"/>',
);
const CODE_ICON = svg('<path d="m16 18 6-6-6-6M8 6l-6 6 6 6"/>');
const DIAGRAM_ICON = svg(
    '<rect width="8" height="6" x="3" y="3" rx="1.5"/><rect width="8" height="6" x="13" y="15" rx="1.5"/><path d="M7 9v3a2 2 0 0 0 2 2h4a2 2 0 0 1 2 2"/>',
);
const TABLE_ICON = svg(
    '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18M3 15h18M12 3v18"/>',
);

/** The slash and what was typed after it go, then `run` makes the block. */
function block(
    command: Omit<SlashCommand, 'onSelect' | 'group'> & {
        run: (props: CommandSelectProps) => void;
    },
): SlashCommand {
    const { run, ...rest } = command;
    return { ...rest, group: 'blocks', onSelect: run };
}

export function registerBlockCommands(): void {
    commandRegistry.register(
        block({
            id: 'heading',
            label: 'Heading',
            icon: HEADING_ICON,
            order: 1,
            hint: () => '##',
            aliases: ['title', 'h2'],
            run: ({ editor, range }) =>
                editor.chain().focus().deleteRange(range).setHeading({ level: 2 }).run(),
        }),
    );
    commandRegistry.register(
        block({
            id: 'quote',
            label: 'Quote',
            icon: QUOTE_ICON,
            order: 2,
            hint: () => '>',
            aliases: ['blockquote'],
            run: ({ editor, range }) =>
                editor.chain().focus().deleteRange(range).setBlockquote().run(),
        }),
    );
    commandRegistry.register(
        block({
            id: 'code',
            label: 'Code block',
            icon: CODE_ICON,
            order: 3,
            hint: () => '```',
            aliases: ['codeblock', 'pre'],
            run: ({ editor, range }) =>
                editor.chain().focus().deleteRange(range).setCodeBlock().run(),
        }),
    );
    commandRegistry.register(
        block({
            id: 'mermaid',
            label: 'Mermaid diagram',
            icon: DIAGRAM_ICON,
            order: 4,
            hint: () => '```mermaid',
            aliases: ['diagram', 'chart', 'flowchart'],
            run: ({ editor, range }) =>
                editor
                    .chain()
                    .focus()
                    .deleteRange(range)
                    .setCodeBlock({ language: 'mermaid' })
                    .run(),
        }),
    );
    commandRegistry.register(
        block({
            id: 'table',
            label: 'Table',
            icon: TABLE_ICON,
            order: 5,
            aliases: ['grid'],
            run: ({ editor, range }) =>
                editor
                    .chain()
                    .focus()
                    .deleteRange(range)
                    .insertTable({ rows: 3, cols: 3, withHeaderRow: true })
                    .run(),
        }),
    );
}
