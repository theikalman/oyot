// The one tooltip on screen, if any: a name and the keys that do the same,
// over whatever the pointer rests on. Drawn once by TooltipHost.

export interface ShownTip {
    label: string;
    /** The keys, written the way this keyboard writes them, or null for none. */
    keys: string | null;
    /** Where the thing it names is on screen. */
    rect: DOMRect;
}

let current = $state<ShownTip | null>(null);
let hiddenAt = 0;

export const tooltip = {
    get current() {
        return current;
    },
    show(tip: ShownTip): void {
        current = tip;
    },
    hide(): void {
        if (current) hiddenAt = Date.now();
        current = null;
    },
    /**
     * Whether a tip was on screen a moment ago: moving along a row of
     * buttons, the next one's tip comes at once rather than after the wait.
     */
    get warm(): boolean {
        return current !== null || Date.now() - hiddenAt < 400;
    },
};
