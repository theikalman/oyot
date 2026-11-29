import { untrack } from 'svelte';
import type { IconName } from '$lib/components/Icon.svelte';

// What the quick switcher's > commands can do that belongs to a part of the
// app it cannot reach: show or hide the sidebar, which the workspace holds;
// start a note, which the sidebar's dialog does; switch the open document
// between reading and editing, which its page holds. Each part registers
// what it offers while it is on screen, and the switcher lists what is
// there now.

export interface AppCommand {
    id: string;
    label: string;
    icon: IconName;
    /** The shortcut that does the same, whose keys the row names. */
    shortcut?: string;
    run: () => void;
}

let registered = $state<AppCommand[]>([]);

export const appCommands = {
    get list(): readonly AppCommand[] {
        return registered;
    },

    /**
     * Offer a command while the part that runs it is on screen. Returns its
     * withdrawal. The list is read without being followed: this is called
     * from effects, which would otherwise run again on the change it makes.
     */
    register(command: AppCommand): () => void {
        untrack(() => {
            registered = [...registered.filter((c) => c.id !== command.id), command];
        });
        return () =>
            untrack(() => {
                registered = registered.filter((c) => c !== command);
            });
    },
};
