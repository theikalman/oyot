import { isActive, type Editor } from '@tiptap/core';
import type { EditorState } from '@tiptap/pm/state';
import { insertImageFromFile } from '$lib/tiptap/commands/ImageCommand';
import { commandRegistry } from '$lib/tiptap/CommandRegistry';

// The editing toolbar's tools, in the order it shows them. Described as data
// rather than written out as markup, so every button is drawn the one way and
// what each does can be read in one place.

/** One button on the editing toolbar. */
export interface Tool {
    /**
     * Unique across the toolbar. A tool with a keyboard shortcut shares its
     * id with the shortcut in $lib/keyboard/shortcuts, which is how its
     * tooltip names the keys, whichever the user has given it.
     */
    id: string;
    /** What pressing it does: its tooltip, and the name a screen reader reads. */
    label: string;
    /**
     * Path data for its icon, on a 24-unit square. The toolbar strokes every
     * icon the same way, so these carry the shape and nothing else.
     */
    icon: readonly string[];
    /**
     * The node or mark the tool turns on and off, for a tool that does. The
     * button shows as pressed while the selection is in one. A tool that
     * inserts something has nothing to show and leaves this out.
     */
    toggles?: { name: string; attributes?: Record<string, unknown> };
    /**
     * The keys that do the same, in the editor's notation, for a tool whose
     * keys cannot be changed: Tab, which does something different in a list
     * or a table. A tool with a shortcut of its own leaves this out, and its
     * tooltip names the shortcut's keys instead.
     */
    keys?: string;
    /** Whether pressing it now would do anything. Left out, it always would. */
    canRun?: (editor: Editor) => boolean;
    run: (editor: Editor) => void;
}

// The letter H the three heading icons share, each with its own digit.
const H = ['M4 6v12', 'M12 6v12', 'M4 12h8'];

// A rounded frame, the one the image icon has, so the two insert tools that
// sit side by side are the same size.
const FRAME =
    'M6.8 21h10.4c1.68 0 2.52 0 3.162-.327a3 3 0 0 0 1.311-1.311C22 18.72 22 17.88 22 16.2V7.8c0-1.68 0-2.52-.327-3.162a3 3 0 0 0-1.311-1.311C19.72 3 18.88 3 17.2 3H6.8c-1.68 0-2.52 0-3.162.327a3 3 0 0 0-1.311 1.311C2 5.28 2 6.12 2 7.8v8.4c0 1.68 0 2.52.327 3.162a3 3 0 0 0 1.311 1.311C4.28 21 5.12 21 6.8 21';

// The lines of text the two indent icons share, the middle two moved in, with
// room on the left for an arrow saying which way.
const INDENTED = ['M4 5h16', 'M11 10h9', 'M11 14h9', 'M4 19h16'];

/** Changing how text looks and what kind of block it is, in groups. */
export const FORMATTING: readonly (readonly Tool[])[] = [
    [
        {
            id: 'bold',
            label: 'Bold',
            toggles: { name: 'bold' },
            icon: ['M7 5h5.5a3.5 3.5 0 0 1 0 7H7z', 'M7 12h6.5a3.5 3.5 0 0 1 0 7H7z'],
            run: (editor) => editor.chain().focus().toggleBold().run(),
        },
        {
            id: 'italic',
            label: 'Italic',
            toggles: { name: 'italic' },
            icon: ['M11 5h7', 'M6 19h7', 'M14.5 5l-5 14'],
            run: (editor) => editor.chain().focus().toggleItalic().run(),
        },
        {
            id: 'strike',
            label: 'Strikethrough',
            toggles: { name: 'strike' },
            icon: [
                'M4 12h16',
                'M16.3 7.2C15.7 5.6 14 4.5 12 4.5c-2.5 0-4.3 1.5-4.3 3.4 0 1.5 1 2.6 2.8 3.2',
                'M15.2 13.4c.8.6 1.2 1.4 1.2 2.4 0 2.1-1.9 3.7-4.4 3.7-2.2 0-4-1.1-4.6-2.8',
            ],
            run: (editor) => editor.chain().focus().toggleStrike().run(),
        },
    ],
    [
        {
            id: 'heading1',
            label: 'Heading 1',
            toggles: { name: 'heading', attributes: { level: 1 } },
            icon: [...H, 'M16.5 11.5 19 10v8'],
            run: (editor) => editor.chain().focus().toggleHeading({ level: 1 }).run(),
        },
        {
            id: 'heading2',
            label: 'Heading 2',
            toggles: { name: 'heading', attributes: { level: 2 } },
            icon: [...H, 'M16.5 12a2.25 2.25 0 1 1 3.9 1.5L16.5 18h4.5'],
            run: (editor) => editor.chain().focus().toggleHeading({ level: 2 }).run(),
        },
        {
            id: 'heading3',
            label: 'Heading 3',
            toggles: { name: 'heading', attributes: { level: 3 } },
            icon: [...H, 'M16.5 10h4l-1.9 3.2a2.4 2.4 0 1 1-2.08 3.6'],
            run: (editor) => editor.chain().focus().toggleHeading({ level: 3 }).run(),
        },
    ],
    [
        {
            id: 'bulletList',
            label: 'Bulleted list',
            toggles: { name: 'bulletList' },
            icon: [
                'M9 6h11',
                'M9 12h11',
                'M9 18h11',
                'M4 5.25a.75.75 0 1 0 0 1.5.75.75 0 1 0 0-1.5',
                'M4 11.25a.75.75 0 1 0 0 1.5.75.75 0 1 0 0-1.5',
                'M4 17.25a.75.75 0 1 0 0 1.5.75.75 0 1 0 0-1.5',
            ],
            run: (editor) => editor.chain().focus().toggleBulletList().run(),
        },
        {
            id: 'orderedList',
            label: 'Numbered list',
            toggles: { name: 'orderedList' },
            icon: [
                'M10 6h10',
                'M10 12h10',
                'M10 18h10',
                'M4 5 5.5 4v5',
                'M4 9h3',
                'M4.2 15a1.4 1.4 0 0 1 2.7.5c0 1-2.9 2-2.9 3.5h3',
            ],
            run: (editor) => editor.chain().focus().toggleOrderedList().run(),
        },
        {
            id: 'taskList',
            label: 'Task list',
            toggles: { name: 'taskList' },
            icon: [
                'm3.5 6.5 1.75 1.75L8.5 5',
                'M4.5 14.5h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z',
                'M12 7h8',
                'M12 17h8',
            ],
            run: (editor) => editor.chain().focus().toggleTaskList().run(),
        },
    ],
    [
        {
            id: 'outdent',
            label: 'Decrease indent',
            keys: 'Shift-Tab',
            icon: [...INDENTED, 'm6.5 9.5-2.5 2.5 2.5 2.5'],
            // Shift-Tab's own command, so the two always do the same.
            canRun: (editor) => editor.can().decreaseIndent(),
            run: (editor) => editor.chain().focus().decreaseIndent().run(),
        },
        {
            id: 'indent',
            label: 'Increase indent',
            keys: 'Tab',
            icon: [...INDENTED, 'm4 9.5 2.5 2.5L4 14.5'],
            // Tab's own command, so the two always do the same.
            canRun: (editor) => editor.can().increaseIndent(),
            run: (editor) => editor.chain().focus().increaseIndent().run(),
        },
    ],
    [
        {
            id: 'blockquote',
            label: 'Quote',
            toggles: { name: 'blockquote' },
            icon: [
                'M10 11H6a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v5c0 3-1.5 5-4.5 6',
                'M19 11h-4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v5c0 3-1.5 5-4.5 6',
            ],
            run: (editor) => editor.chain().focus().toggleBlockquote().run(),
        },
        {
            id: 'codeBlock',
            label: 'Code block',
            toggles: { name: 'codeBlock' },
            icon: ['m8 8-4 4 4 4', 'm16 8 4 4-4 4', 'm13.5 6-3 12'],
            run: (editor) => editor.chain().focus().toggleCodeBlock().run(),
        },
        {
            id: 'table',
            label: 'Insert table',
            icon: [FRAME, 'M2 9h20', 'M2 15h20', 'M9 9v12'],
            run: (editor) => editor.chain().focus().insertTable({ rows: 3, cols: 3 }).run(),
        },
        {
            id: 'image',
            label: 'Insert image',
            // The slash menu's image icon, so the two ways in look alike.
            icon: [
                'm4.272 20.728 6.597-6.597c.396-.396.594-.594.822-.668a1 1 0 0 1 .618 0c.228.074.426.272.822.668l6.553 6.553M14 15l2.869-2.869c.396-.396.594-.594.822-.668a1 1 0 0 1 .618 0c.228.074.426.272.822.668L22 15M10 9a2 2 0 1 1-4 0 2 2 0 0 1 4 0',
                FRAME,
            ],
            run: (editor) => void insertImageFromFile(editor),
        },
    ],
];

/** Stepping back and forward through the changes made here. */
export const HISTORY: readonly Tool[] = [
    {
        id: 'undo',
        label: 'Undo',
        canRun: (editor) => editor.can().undo(),
        icon: ['M4 9h11a5 5 0 0 1 0 10h-3', 'M8 5 4 9l4 4'],
        run: (editor) => editor.chain().focus().undo().run(),
    },
    {
        id: 'redo',
        label: 'Redo',
        canRun: (editor) => editor.can().redo(),
        icon: ['M20 9H9a5 5 0 0 0 0 10h3', 'm16 5 4 4-4 4'],
        run: (editor) => editor.chain().focus().redo().run(),
    },
];

/** Every tool, in toolbar order. */
export const TOOLS: readonly Tool[] = [...FORMATTING.flat(), ...HISTORY];

function byId(id: string): Tool {
    const tool = TOOLS.find((t) => t.id === id);
    if (!tool) throw new Error(`no toolbar tool ${id}`);
    return tool;
}

/** Run a / menu command at the caret, as if it had been chosen there. */
function runCommand(editor: Editor, id: string): void {
    const at = editor.state.selection.from;
    commandRegistry.getCommand(id)?.onSelect({ editor, range: { from: at, to: at } });
}

/**
 * The heading the line steps to next: plain text, then a heading of each
 * size from the largest, then back to plain text.
 */
export function nextHeadingLevel(current: number | null): 1 | 2 | 3 | null {
    if (current === null) return 1;
    if (current < 3) return (current + 1) as 2 | 3;
    return null;
}

/**
 * The toolbar above a phone's keyboard: what is used most while writing
 * there, in the order the design gives it. Undo and Redo are on the bar at
 * the top of the screen instead, and one heading button steps through the
 * sizes.
 */
export const PHONE_TOOLS: readonly Tool[] = [
    byId('taskList'),
    byId('bulletList'),
    {
        id: 'heading',
        label: 'Heading',
        toggles: { name: 'heading' },
        icon: H,
        run: (editor) => {
            const level = editor.isActive('heading')
                ? Number(editor.getAttributes('heading').level) || 1
                : null;
            const next = nextHeadingLevel(level);
            const chain = editor.chain().focus();
            if (next === null) chain.setParagraph().run();
            else chain.setHeading({ level: next }).run();
        },
    },
    byId('bold'),
    byId('italic'),
    {
        id: 'addTag',
        label: 'Add a tag',
        icon: [
            'M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z',
            'M7.5 7.5h.01',
        ],
        run: (editor) => runCommand(editor, 'tag'),
    },
    {
        id: 'linkNote',
        label: 'Link to a note',
        icon: [
            'M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71',
            'M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71',
        ],
        run: (editor) => runCommand(editor, 'document'),
    },
];

/** Puts a phone's keyboard away, ending the typing but not the editing. */
export const HIDE_KEYBOARD: Tool = {
    id: 'hideKeyboard',
    label: 'Hide the keyboard',
    icon: [
        'M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01',
        'M2 4h20v12H2z',
        'm9 20 3 2 3-2',
    ],
    run: (editor) => editor.commands.blur(),
};

/**
 * The tools whose formatting the selection in `state` already has, which the
 * toolbar shows as pressed. A mark counts only when all of a selection has
 * it, and at a bare caret when the next thing typed would have it.
 */
export function pressedTools(state: EditorState, tools: readonly Tool[] = TOOLS): Set<string> {
    const pressed = new Set<string>();
    for (const tool of tools) {
        if (tool.toggles && isActive(state, tool.toggles.name, tool.toggles.attributes)) {
            pressed.add(tool.id);
        }
    }
    return pressed;
}
