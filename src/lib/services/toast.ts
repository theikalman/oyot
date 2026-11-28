import { get, writable } from 'svelte/store';

/** Something the user can do from a toast, such as Undo. */
export interface ToastAction {
    label: string;
    run: () => unknown;
}

export interface Toast {
    id: string;
    type: 'success' | 'error' | 'info' | 'warning';
    message: string;
    duration: number;
    action?: ToastAction;
}

export interface ToastOptions {
    /** How long it stays, in milliseconds; 0 for until it is closed. */
    duration?: number;
    action?: ToastAction;
}

const MAX_TOASTS = 5;
const DEFAULT_DURATIONS = {
    success: 3000,
    error: 5000,
    info: 3000,
    warning: 4000,
};
/** Long enough to read the words and reach the button. */
const ACTION_DURATION = 6000;

export function createToastStore() {
    const { subscribe, update } = writable<Toast[]>([]);

    function removeToast(id: string) {
        update((toasts) => toasts.filter((t) => t.id !== id));
    }

    function addToast(
        type: Toast['type'],
        message: string,
        options: number | ToastOptions = {},
    ): string {
        const { duration, action } = typeof options === 'number' ? { duration: options } : options;
        const id = crypto.randomUUID();
        const finalDuration = duration ?? (action ? ACTION_DURATION : DEFAULT_DURATIONS[type]);

        update((toasts) => {
            const newToast: Toast = { id, type, message, duration: finalDuration, action };
            const updated = [newToast, ...toasts].slice(0, MAX_TOASTS);
            return updated;
        });

        if (finalDuration > 0) {
            setTimeout(() => removeToast(id), finalDuration);
        }

        return id;
    }

    /**
     * Do what a toast offers and put the toast away. Once: a second press,
     * such as a double click on Undo, finds it gone and does nothing.
     */
    function act(toast: Toast) {
        if (!get({ subscribe }).some((t) => t.id === toast.id)) return;
        removeToast(toast.id);
        void toast.action?.run();
    }

    type Show = (message: string, options?: number | ToastOptions) => string;

    return {
        subscribe,
        success: ((message, options) => addToast('success', message, options)) as Show,
        error: ((message, options) => addToast('error', message, options)) as Show,
        info: ((message, options) => addToast('info', message, options)) as Show,
        warning: ((message, options) => addToast('warning', message, options)) as Show,
        act,
        remove: removeToast,
        clear: () => update(() => []),
    };
}

export const toasts = createToastStore();
