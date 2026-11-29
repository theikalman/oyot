<script lang="ts">
    import { tick } from 'svelte';
    import { menu, type MenuAnchor } from '$lib/menu/menu.svelte';
    import { isAction, tidy, type MenuAction } from '$lib/menu/items';
    import ActionSheet from './ActionSheet.svelte';
    import Icon from './Icon.svelte';

    // The one menu on screen, drawn here for the whole app: beside a More
    // button, at the pointer after a right-click, or as a sheet after a
    // long-press on touch. See $lib/menu.

    const GAP = 4;
    const EDGE = 8;

    let open = $derived(menu.current);
    let items = $derived(open ? tidy(open.items) : []);
    // Rows without an icon keep its room when others have one, so the words
    // line up: a choice with a tick beside the chosen one.
    let withIcons = $derived(items.some((item) => isAction(item) && item.icon));
    let box = $state<HTMLDivElement | null>(null);
    let position = $state({ left: -9999, top: -9999 });

    // Placed once it has a size: below its button, its right edge on the
    // button's, or at the pointer; moved back on screen when it would run off
    // an edge, and above the button when there is no room below.
    function place(at: MenuAnchor, el: HTMLElement) {
        const { width, height } = el.getBoundingClientRect();
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        let left: number;
        let top: number;
        if (at instanceof HTMLElement) {
            const r = at.getBoundingClientRect();
            left = r.right - width;
            top = r.bottom + GAP;
            if (top + height > vh - EDGE && r.top - GAP - height >= EDGE)
                top = r.top - GAP - height;
        } else {
            left = at.x;
            top = at.y;
            if (left + width > vw - EDGE) left = at.x - width;
            if (top + height > vh - EDGE) top = at.y - height;
        }
        position = {
            left: Math.max(EDGE, Math.min(left, vw - EDGE - width)),
            top: Math.max(EDGE, Math.min(top, vh - EDGE - height)),
        };
    }

    $effect(() => {
        const current = open;
        const el = box;
        if (!current || current.sheet || !el) return;
        position = { left: -9999, top: -9999 };
        void tick().then(() => {
            place(current.at, el);
            buttons()[0]?.focus();
        });
    });

    function buttons(): HTMLButtonElement[] {
        return box ? [...box.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')] : [];
    }

    function choose(item: MenuAction) {
        if (item.disabled) return;
        menu.close({ restoreFocus: true });
        void item.run();
    }

    function handleKeydown(event: KeyboardEvent) {
        if (!open || open.sheet) return;
        const list = buttons();
        const at = list.indexOf(document.activeElement as HTMLButtonElement);
        let next: number | null = null;
        if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            menu.close({ restoreFocus: true });
            return;
        } else if (event.key === 'Tab') {
            menu.close();
            return;
        } else if (event.key === 'ArrowDown') next = at < 0 ? 0 : (at + 1) % list.length;
        else if (event.key === 'ArrowUp') next = at <= 0 ? list.length - 1 : at - 1;
        else if (event.key === 'Home') next = 0;
        else if (event.key === 'End') next = list.length - 1;
        if (next === null) return;
        event.preventDefault();
        list[next]?.focus();
    }

    // A press anywhere else closes it. The press that opened it, on its own
    // button, is that button's to answer, so it can toggle.
    function handlePointerDown(event: PointerEvent) {
        if (!open || open.sheet) return;
        const target = event.target as Node;
        if (box?.contains(target)) return;
        if (open.at instanceof HTMLElement && open.at.contains(target)) return;
        menu.close();
    }

    function handleScroll(event: Event) {
        if (!open || open.sheet) return;
        if (box?.contains(event.target as Node)) return;
        menu.close();
    }
</script>

<svelte:window
    onkeydowncapture={handleKeydown}
    onpointerdowncapture={handlePointerDown}
    onscrollcapture={handleScroll}
    onresize={() => menu.close()}
    onblur={() => menu.close()}
/>

{#if open && open.sheet}
    <ActionSheet label={open.label} onClose={() => menu.close()}>
        <div class="sheet-title">{open.label}</div>
        <div class="sheet-rows">
            {#each items as item, i (i)}
                {#if isAction(item)}
                    <button
                        class="sa"
                        class:danger={item.danger}
                        disabled={item.disabled}
                        onclick={() => choose(item)}
                    >
                        {#if item.icon}<Icon name={item.icon} size={20} />{/if}
                        {item.label}
                    </button>
                {:else if item.kind === 'separator'}
                    <div class="sheet-sep"></div>
                {/if}
            {/each}
        </div>
    </ActionSheet>
{:else if open}
    <div
        class="menu host"
        role="menu"
        aria-label={open.label}
        tabindex="-1"
        bind:this={box}
        style:left="{position.left}px"
        style:top="{position.top}px"
    >
        {#each items as item, i (i)}
            {#if isAction(item)}
                <button
                    class="menu-item"
                    class:danger={item.danger}
                    role="menuitem"
                    disabled={item.disabled}
                    onclick={() => choose(item)}
                >
                    {#if item.icon}<Icon name={item.icon} size={16} />{:else if withIcons}<span
                            class="icon-space"
                        ></span>{/if}
                    <span class="label">{item.label}</span>
                    {#if item.hint}<span class="hint">{item.hint}</span>{/if}
                </button>
            {:else if item.kind === 'separator'}
                <div class="menu-sep" role="separator"></div>
            {:else}
                <div class="menu-h" role="presentation">{item.label}</div>
            {/if}
        {/each}
    </div>
{/if}

<style>
    .menu.host {
        position: fixed;
        top: auto;
        right: auto;
        z-index: 960;
        min-width: 220px;
        max-width: min(320px, calc(100vw - 16px));
        max-height: calc(100dvh - 16px);
        overflow-y: auto;
    }

    .icon-space {
        width: 16px;
        flex-shrink: 0;
    }

    .label {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .sheet-title {
        padding: 0 20px 12px;
        font-size: 17px;
        font-weight: 650;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .sheet-rows {
        margin: 0 16px;
        overflow: hidden;
        border-radius: 16px;
        background: var(--code-bg);
        box-shadow: inset 0 0 0 1px var(--border-color);
    }

    .sa {
        display: flex;
        align-items: center;
        gap: 14px;
        width: 100%;
        height: 52px;
        padding: 0 20px;
        border: none;
        background: none;
        color: var(--text-primary);
        font-size: 16px;
        -webkit-tap-highlight-color: transparent;
    }

    .sa + .sa {
        box-shadow: 0 -1px 0 var(--border-color);
    }

    .sa :global(.icon) {
        color: var(--text-secondary);
    }

    .sa.danger,
    .sa.danger :global(.icon) {
        color: var(--error-text);
    }

    .sa:disabled {
        color: var(--text-muted);
    }

    .sheet-sep {
        height: 6px;
        background: var(--bg-raised);
    }
</style>
