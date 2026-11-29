import { shortcutLabel } from './keys';

// Finding a shortcut on the Keyboard shortcuts page: by what it does, or by
// its keys as the keyboard labels them, so "bold", "ctrl+b" and "⌘B" all
// find Bold.

/**
 * Shortcuts that came with the version running, marked New on the page.
 * Emptied at each release: a shortcut is new for one version.
 */
export const NEW_SHORTCUTS: readonly string[] = [];

function plain(text: string): string {
    return text.toLowerCase().replace(/\s+/g, '');
}

/** Whether a shortcut doing `action` with `keys` answers `query`. */
export function matchesShortcut(
    query: string,
    action: string,
    keys: readonly string[],
    command: boolean,
): boolean {
    const wanted = plain(query);
    if (!wanted) return true;
    if (plain(action).includes(wanted)) return true;
    return keys.some((key) => plain(shortcutLabel(key, command)).includes(wanted));
}
