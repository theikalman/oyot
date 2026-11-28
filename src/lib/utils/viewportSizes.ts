// Where a phone ends and a tablet ends, apart from the reactive values in
// viewport.svelte.ts so plain code and tests can use them.

/** The widest a phone is, in CSS pixels. */
export const PHONE_MAX = 699;
/** The widest a tablet is. */
export const TABLET_MAX = 1199;
/** The narrowest window with room for a panel beside the page. */
export const WIDE_MIN = 1360;

export type ViewportSize = 'phone' | 'tablet' | 'desktop';

/** The size a window of this width is drawn at. */
export function sizeFor(width: number): ViewportSize {
    if (width <= PHONE_MAX) return 'phone';
    if (width <= TABLET_MAX) return 'tablet';
    return 'desktop';
}
