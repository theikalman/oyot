import type { IconName } from '$lib/components/Icon.svelte';

// What a menu holds, wherever it opens: from a More button, a right-click,
// or a long-press on touch, where the same rows are a sheet. One list for
// all three, so the ways in cannot drift apart.

export interface MenuAction {
    kind?: 'action';
    label: string;
    icon?: IconName;
    /** Quieter words on the right: keys, or what the row will insert. */
    hint?: string;
    /** Removes something: drawn in the danger colour. */
    danger?: boolean;
    disabled?: boolean;
    run: () => unknown;
}

export interface MenuSeparator {
    kind: 'separator';
}

export interface MenuHeading {
    kind: 'heading';
    label: string;
}

export type MenuItem = MenuAction | MenuSeparator | MenuHeading;

export function isAction(item: MenuItem): item is MenuAction {
    return item.kind === undefined || item.kind === 'action';
}

/**
 * The items with no separator at either end or two in a row, so a list
 * built from optional parts never draws a stray line.
 */
export function tidy(items: readonly MenuItem[]): MenuItem[] {
    const out: MenuItem[] = [];
    for (const item of items) {
        if (item.kind === 'separator') {
            const last = out[out.length - 1];
            if (!last || last.kind === 'separator') continue;
        }
        out.push(item);
    }
    while (out.length > 0 && out[out.length - 1].kind === 'separator') out.pop();
    return out;
}
