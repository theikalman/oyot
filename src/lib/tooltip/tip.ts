import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
import { tooltip } from './tooltip.svelte';

// `use:tip` names a button, and its keys, after the pointer has rested on it
// for a moment: the design's tooltip, in place of the browser's `title`. Only
// for a pointer that hovers; a touch screen has none, and its buttons carry
// an aria-label for screen readers either way.

const WAIT_MS = 500;

export interface TipOptions {
    label: string;
    /** A shortcut's id, whose keys, as the user has them now, are shown. */
    shortcut?: string;
    /** Keys to show as they are, for a shortcut the user cannot change. */
    keys?: string | null;
}

export function tip(node: HTMLElement, initial: TipOptions) {
    let options = initial;
    let timer: ReturnType<typeof setTimeout> | null = null;
    let showing = false;

    function keysNow(): string | null {
        if (options.shortcut) {
            const changeable = customShortcuts.labelFor(options.shortcut);
            if (changeable) return changeable;
        }
        return options.keys ?? null;
    }

    function show() {
        timer = null;
        if (!node.isConnected) return;
        showing = true;
        tooltip.show({ label: options.label, keys: keysNow(), rect: node.getBoundingClientRect() });
    }

    function enter(event: PointerEvent) {
        if (event.pointerType !== 'mouse') return;
        cancel();
        if (tooltip.warm) show();
        else timer = setTimeout(show, WAIT_MS);
    }

    function cancel() {
        if (timer) clearTimeout(timer);
        timer = null;
        if (showing) {
            showing = false;
            tooltip.hide();
        }
    }

    node.addEventListener('pointerenter', enter);
    node.addEventListener('pointerleave', cancel);
    node.addEventListener('pointerdown', cancel);
    node.addEventListener('wheel', cancel, { passive: true });
    window.addEventListener('keydown', cancel, true);
    window.addEventListener('scroll', cancel, true);

    return {
        update(next: TipOptions) {
            options = next;
            if (showing) show();
        },
        destroy() {
            cancel();
            node.removeEventListener('pointerenter', enter);
            node.removeEventListener('pointerleave', cancel);
            node.removeEventListener('pointerdown', cancel);
            node.removeEventListener('wheel', cancel);
            window.removeEventListener('keydown', cancel, true);
            window.removeEventListener('scroll', cancel, true);
        },
    };
}
