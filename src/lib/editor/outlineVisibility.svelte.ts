// Whether the outline beside a journal or note is shown, where the window is
// wide enough for it. Kept on this device across restarts: someone who hides
// it for more room to read wants it to stay hidden.

const KEY = 'oyot:outline-shown';

function read(): boolean {
    try {
        return localStorage.getItem(KEY) !== 'false';
    } catch {
        return true;
    }
}

let shown = $state(typeof localStorage === 'undefined' ? true : read());

export const outlinePanel = {
    get shown() {
        return shown;
    },
    toggle(): void {
        shown = !shown;
        try {
            localStorage.setItem(KEY, String(shown));
        } catch {
            // Private mode or no storage: it lasts until the app closes.
        }
    },
};
