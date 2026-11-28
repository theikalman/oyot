// How big the window is, as one reactive value every component can read, so
// none of them keeps its own media query with its own idea of where a phone
// ends.
//
// The layout follows the window, not the device: a phone below 700px, a
// tablet from 700 to 1199px, a desktop from 1200px. From 1360px a desktop
// has room for a panel beside the page as well.
//
// CSS cannot read these, so a stylesheet writes the same numbers in its
// media queries: `(max-width: 699px)` for a phone, `(max-width: 1199px)` for
// a phone or a tablet, `(min-width: 1360px)` for wide. Change them here and
// there together.

import { PHONE_MAX, TABLET_MAX, WIDE_MIN, type ViewportSize } from './viewportSizes';

export { PHONE_MAX, TABLET_MAX, WIDE_MIN, sizeFor, type ViewportSize } from './viewportSizes';

export const PHONE_QUERY = `(max-width: ${PHONE_MAX}px)`;
const TABLET_QUERY = `(max-width: ${TABLET_MAX}px)`;
const WIDE_QUERY = `(min-width: ${WIDE_MIN}px)`;

function watch(query: string, set: (matches: boolean) => void): boolean {
    if (typeof window === 'undefined') return false;
    const mq = window.matchMedia(query);
    mq.addEventListener('change', (e) => set(e.matches));
    return mq.matches;
}

let phone = $state(false);
let tabletOrPhone = $state(false);
let wide = $state(false);

phone = watch(PHONE_QUERY, (m) => (phone = m));
tabletOrPhone = watch(TABLET_QUERY, (m) => (tabletOrPhone = m));
wide = watch(WIDE_QUERY, (m) => (wide = m));

export const viewport = {
    /** Phone-sized: the sidebar is a drawer and the tab bar is shown. */
    get phone() {
        return phone;
    },
    get tablet() {
        return tabletOrPhone && !phone;
    },
    get desktop() {
        return !tabletOrPhone;
    },
    get size(): ViewportSize {
        return phone ? 'phone' : tabletOrPhone ? 'tablet' : 'desktop';
    },
    /** Room for a panel beside the page. */
    get wide() {
        return wide;
    },
};

/** Phone-sized right now, for code that runs once rather than reacting. */
export function isPhone(): boolean {
    return typeof window !== 'undefined' && window.matchMedia(PHONE_QUERY).matches;
}

/** Phone- or tablet-sized right now: where the sidebar folds away. */
export function isFolded(): boolean {
    return typeof window !== 'undefined' && window.matchMedia(TABLET_QUERY).matches;
}
