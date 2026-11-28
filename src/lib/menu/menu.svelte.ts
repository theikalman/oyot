import type { MenuItem } from './items';

// The one menu on screen, if any. Opened from anywhere, drawn once by
// MenuHost in the layout, so two menus can never be open together and every
// menu closes the same way.

/** A point on screen, for a right-click, or an element to open beside. */
export type MenuAnchor = { x: number; y: number } | HTMLElement;

export interface OpenMenu {
    items: MenuItem[];
    at: MenuAnchor;
    /** What the menu is for, read out to a screen reader. */
    label: string;
    /** As a sheet from the foot of the screen, the touch form of a menu. */
    sheet: boolean;
    /** Where focus goes back to once the menu is closed. */
    returnFocus: HTMLElement | null;
}

let current = $state<OpenMenu | null>(null);

export const menu = {
    get current() {
        return current;
    },

    open(options: { items: MenuItem[]; at: MenuAnchor; label: string; sheet?: boolean }): void {
        const active = document.activeElement;
        current = {
            items: options.items,
            at: options.at,
            label: options.label,
            sheet: options.sheet ?? false,
            returnFocus: active instanceof HTMLElement ? active : null,
        };
    },

    /** Opened from this button, it closes; from anywhere else, it moves here. */
    toggle(button: HTMLElement, items: MenuItem[], label: string): void {
        if (current?.at === button) this.close();
        else this.open({ items, at: button, label });
    },

    isOpenAt(anchor: MenuAnchor | undefined): boolean {
        return anchor !== undefined && current !== null && current.at === anchor;
    },

    close(options: { restoreFocus?: boolean } = {}): void {
        const back = current?.returnFocus;
        current = null;
        if (options.restoreFocus && back?.isConnected) back.focus();
    },
};
