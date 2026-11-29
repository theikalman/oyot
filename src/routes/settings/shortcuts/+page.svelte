<script lang="ts">
    import SettingsShell from '$lib/components/SettingsShell.svelte';
    import { tick } from 'svelte';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import { SHORTCUT_GROUPS, type ChangeableShortcut } from '$lib/keyboard/shortcuts';
    import { toasts } from '$lib/services/toast';
    import { isMobile } from '$lib/utils/platform';
    import { ShortcutRow } from '$lib/settings';
    import { matchesShortcut } from '$lib/keyboard/findShortcut';
    import Icon from '$lib/components/Icon.svelte';

    // Giving shortcuts keys of the user's own (ADR 0035). Each group of the
    // help page's list that has any shortcut that can be changed, with just
    // those; Enter, Tab and the rest keep their keys.

    const command = customShortcuts.command;

    const groups = SHORTCUT_GROUPS.map((group) => ({
        ...group,
        shortcuts: group.shortcuts.filter((s): s is ChangeableShortcut => s.id !== undefined),
    })).filter((group) => group.shortcuts.length > 0);

    // What the Find field holds: rows whose action or keys answer it.
    let query = $state('');
    let shown = $derived(
        groups
            .map((group) => ({
                ...group,
                shortcuts: group.shortcuts.filter((s) =>
                    matchesShortcut(query, s.action, customShortcuts.keysFor(s.id), command),
                ),
            }))
            .filter((group) => group.shortcuts.length > 0),
    );

    // The row being changed. One at a time, so there is only ever one place
    // the keys pressed are going.
    let activeId = $state<string | null>(null);

    let changedCount = $derived(customShortcuts.changedCount);
    let confirmingReset = $state(false);
    // Focus moves between these as the reset is asked about, so the keyboard
    // is never left nowhere when the buttons it was on go away.
    let resetButton = $state<HTMLButtonElement | null>(null);
    let cancelResetButton = $state<HTMLButtonElement | null>(null);

    // What a screen reader is told as shortcuts change, one thing at a time.
    let announcement = $state('');

    // Cancel is where focus goes to ask, since it is the answer that loses
    // nothing.
    async function askReset() {
        if (changedCount === 0) return;
        confirmingReset = true;
        await tick();
        cancelResetButton?.focus();
    }

    async function stopAsking() {
        confirmingReset = false;
        await tick();
        resetButton?.focus();
    }

    async function resetAll() {
        activeId = null;
        try {
            await customShortcuts.resetAll();
            announcement = 'Every shortcut has its own keys again.';
            toasts.success('Every shortcut has its own keys again');
        } catch (error) {
            console.error('Failed to reset the shortcuts:', error);
            toasts.error(`Could not reset the shortcuts: ${message(error)}`);
        }
        await stopAsking();
    }

    // "Anywhere, unless a dialog is open" after the group's name.
    function lowerFirst(text: string): string {
        return text.charAt(0).toLowerCase() + text.slice(1);
    }

    // A Tauri command rejects with a string, not an Error.
    function message(error: unknown): string {
        if (typeof error === 'string') return error;
        return error instanceof Error ? error.message : 'unknown error';
    }
</script>

<SettingsShell
    title="Keyboard shortcuts"
    description="Press Change, then press the keys you want. For this device only."
>
    {#snippet aside()}
        <label class="field find">
            <Icon name="search" size={16} />
            <input
                type="search"
                placeholder="Find a shortcut"
                aria-label="Find a shortcut"
                bind:value={query}
            />
        </label>
    {/snippet}

    <p class="intro">
        A shortcut uses {command ? '⌘ or ⌃' : 'Ctrl'}, so it never types into a note.
        {#if isMobile}On a phone or tablet, shortcuts need a keyboard attached.{/if}
    </p>

    {#each shown as group (group.id)}
        <section aria-labelledby="group-{group.id}">
            <h2 class="set-h" id="group-{group.id}">
                {group.title}<span class="where">{lowerFirst(group.where)}</span>
            </h2>
            <div class="card rows">
                {#each group.shortcuts as shortcut (shortcut.id)}
                    <ShortcutRow
                        {shortcut}
                        active={activeId === shortcut.id}
                        onStart={() => (activeId = shortcut.id)}
                        onEnd={() => {
                            if (activeId === shortcut.id) activeId = null;
                        }}
                        announce={(text) => (announcement = text)}
                    />
                {/each}
            </div>
        </section>
    {:else}
        <p class="none">No shortcut matches "{query.trim()}".</p>
    {/each}

    <section>
        <div class="card">
            <div class="srow wrap">
                <div class="grow">
                    <div class="lbl">Reset all shortcuts</div>
                    <div class="desc">
                        {#if confirmingReset}
                            Give every shortcut its own keys back?
                        {:else if changedCount > 0}
                            {changedCount} changed. Give every shortcut its own keys back.
                        {:else}
                            Every shortcut has its own keys.
                        {/if}
                    </div>
                </div>
                {#if confirmingReset}
                    <div class="reset-buttons">
                        <button class="btn danger" onclick={resetAll}>Reset all</button>
                        <button class="btn" bind:this={cancelResetButton} onclick={stopAsking}>
                            Cancel
                        </button>
                    </div>
                {:else}
                    <!-- aria-disabled rather than disabled, so it keeps focus
                         once the reset it did leaves nothing to reset. -->
                    <button
                        class="btn"
                        bind:this={resetButton}
                        onclick={askReset}
                        aria-disabled={changedCount === 0}
                    >
                        Reset all…
                    </button>
                {/if}
            </div>
        </div>
    </section>

    <p class="visually-hidden" aria-live="polite">{announcement}</p>
</SettingsShell>

<style>
    .find {
        width: 220px;
    }

    .intro {
        margin: -12px 0 20px;
        font-size: 13px;
        color: var(--text-muted);
    }

    .where {
        margin-left: 8px;
        font-size: 12.5px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .rows {
        overflow: hidden;
    }

    .none {
        margin: 0 0 28px;
        font-size: 14px;
        color: var(--text-muted);
    }

    .grow {
        flex: 1 1 200px;
        min-width: 0;
    }

    .srow.wrap {
        flex-wrap: wrap;
    }

    .reset-buttons {
        display: flex;
        gap: 8px;
        margin-left: auto;
    }

    .btn[aria-disabled='true'] {
        cursor: default;
        color: var(--text-muted);
    }

    .visually-hidden {
        position: absolute;
        width: 1px;
        height: 1px;
        margin: -1px;
        padding: 0;
        overflow: hidden;
        clip: rect(0 0 0 0);
        white-space: nowrap;
        border: 0;
    }
</style>
