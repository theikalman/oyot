import type { MenuItem } from './items';
import { menu } from './menu.svelte';

// Right-clicking something opens its menu at the pointer, and holding a
// finger on it opens the same rows as a sheet. The items are asked for when
// it opens, so they say how things are at that moment (Pin or Unpin).

const HOLD_MS = 500;
const SLOP_PX = 10;

export interface ActionsOptions {
    items: () => MenuItem[];
    label: string;
    /**
     * Whether a long-press opens the sheet. Off where holding a row already
     * means something else, such as picking it up to reorder.
     */
    longPress?: boolean;
}

export function actions(node: HTMLElement, initial: ActionsOptions) {
    let options = initial;
    let lastPointer: string | null = null;
    let timer: ReturnType<typeof setTimeout> | null = null;
    let start: { x: number; y: number } | null = null;
    let fired = false;

    function show(at: { x: number; y: number }, sheet: boolean) {
        const items = options.items();
        if (items.length === 0) return;
        menu.open({ items, at, label: options.label, sheet });
    }

    function pointerdown(event: PointerEvent) {
        lastPointer = event.pointerType;
    }

    function contextmenu(event: MouseEvent) {
        // A long-press on touch also ends in a contextmenu event. That one
        // belongs to the long-press below, or to whatever else holds the row.
        if (lastPointer === 'touch' || fired || timer) {
            event.preventDefault();
            return;
        }
        event.preventDefault();
        show({ x: event.clientX, y: event.clientY }, false);
    }

    function cancel() {
        if (timer) clearTimeout(timer);
        timer = null;
        start = null;
    }

    function touchstart(event: TouchEvent) {
        if (!options.longPress || event.touches.length !== 1) return cancel();
        fired = false;
        const t = event.touches[0];
        start = { x: t.clientX, y: t.clientY };
        timer = setTimeout(() => {
            timer = null;
            fired = true;
            navigator.vibrate?.(10);
            show({ x: t.clientX, y: t.clientY }, true);
        }, HOLD_MS);
    }

    function touchmove(event: TouchEvent) {
        if (!start) return;
        const t = event.touches[0];
        if (Math.hypot(t.clientX - start.x, t.clientY - start.y) > SLOP_PX) cancel();
    }

    // The tap that ends a long-press is not also a click on the row.
    function click(event: MouseEvent) {
        if (!fired) return;
        fired = false;
        event.preventDefault();
        event.stopPropagation();
    }

    node.addEventListener('pointerdown', pointerdown);
    node.addEventListener('contextmenu', contextmenu);
    node.addEventListener('touchstart', touchstart, { passive: true });
    node.addEventListener('touchmove', touchmove, { passive: true });
    node.addEventListener('touchend', cancel);
    node.addEventListener('touchcancel', cancel);
    node.addEventListener('click', click, true);

    return {
        update(next: ActionsOptions) {
            options = next;
        },
        destroy() {
            cancel();
            node.removeEventListener('pointerdown', pointerdown);
            node.removeEventListener('contextmenu', contextmenu);
            node.removeEventListener('touchstart', touchstart);
            node.removeEventListener('touchmove', touchmove);
            node.removeEventListener('touchend', cancel);
            node.removeEventListener('touchcancel', cancel);
            node.removeEventListener('click', click, true);
        },
    };
}
