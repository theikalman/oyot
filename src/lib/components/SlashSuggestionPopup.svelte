<script lang="ts" module>
    export interface PopupItem {
        id: string;
        title: string;
        icon?: string;
        /** A character to show in place of the icon, drawn as text: an emoji. */
        glyph?: string;
        /** A second, quieter line: what the row is, beyond its name. */
        subtitle?: string;
        /**
         * The heading of the group the row is in. A row whose group differs
         * from the row above starts the group under its heading.
         */
        group?: string;
        /** Quieter words on the right: what it inserts, or what typing does the same. */
        hint?: string;
        /** The hint is words, such as a date, rather than something to type. */
        hintIsWords?: boolean;
    }
</script>

<script lang="ts">
    import type { Writable } from 'svelte/store';

    // The list the / menu, the emoji list and the tag and link pickers share:
    // the design's insert menu, on the raised surface, with group headings,
    // hints on the right and, for the / menu, the keys at its foot.
    //
    // Both are stores rather than plain props, so the extension can mount this
    // once and update it, instead of mounting a replacement on every keystroke.
    interface Props {
        items: Writable<PopupItem[]>;
        selectedIndex: Writable<number>;
        onCommand: (id: string) => void;
        /**
         * What to say when there are no rows. The default answers "did my
         * filter match anything"; a caller whose empty list means something
         * else (nothing to list yet, type to make one) says so instead.
         */
        emptyLabel?: string;
        /** The keys that work in it, at its foot. */
        footer?: boolean;
    }

    let {
        items,
        selectedIndex,
        onCommand,
        emptyLabel = 'No results',
        footer = false,
    }: Props = $props();

    let listElement: HTMLUListElement | undefined = $state();

    $effect(() => {
        if (listElement && $selectedIndex >= 0) {
            listElement
                .querySelector(`[data-index="${$selectedIndex}"]`)
                ?.scrollIntoView({ block: 'nearest' });
        }
    });
</script>

<div class="suggestion-popup" class:with-footer={footer}>
    {#if $items.length === 0}
        <div class="suggestion-empty">{emptyLabel}</div>
    {:else}
        <ul class="suggestion-list" role="listbox" bind:this={listElement}>
            {#each $items as item, index (item.id)}
                {#if item.group && item.group !== $items[index - 1]?.group}
                    <li class="group" role="presentation">{item.group}</li>
                {/if}
                <li
                    class="suggestion-item"
                    class:selected={index === $selectedIndex}
                    data-index={index}
                    role="option"
                    aria-selected={index === $selectedIndex}
                    onmouseenter={() => selectedIndex.set(index)}
                    onclick={() => onCommand(item.id)}
                    onkeydown={(e) => {
                        if (e.key === 'Enter') onCommand(item.id);
                    }}
                >
                    {#if item.glyph}
                        <span class="item-icon item-glyph">{item.glyph}</span>
                    {:else}
                        <!--
                        Icons are inline SVG constants declared in
                        src/lib/tiptap/commands/; they never carry user or peer
                        content. Keep it that way: anything data-derived here
                        must be rendered as text, not html.
                      -->
                        <!-- eslint-disable-next-line svelte/no-at-html-tags -->
                        <span class="item-icon">{@html item.icon || '📄'}</span>
                    {/if}
                    <span class="item-content">
                        <span class="item-title">{item.title}</span>
                        {#if item.subtitle}
                            <span class="item-subtitle">{item.subtitle}</span>
                        {/if}
                    </span>
                    {#if item.hint}
                        <!-- What is typed, such as ## or ```, in the keys' type;
                             words, such as a date, in the menu's own. -->
                        <span class="item-hint" class:typed={!item.hintIsWords}>{item.hint}</span>
                    {/if}
                </li>
            {/each}
        </ul>
        {#if footer}
            <div class="foot" aria-hidden="true">
                <span><span class="kbd">↑</span> <span class="kbd">↓</span> choose</span>
                <span><span class="kbd">Enter</span> insert</span>
                <span><span class="kbd">Esc</span> close</span>
            </div>
        {/if}
    {/if}
</div>

<style>
    /* Not positioned itself: the host it is mounted in is, and this sits in
       that host's flow, so a popup placed above the caret grows upwards from
       it. The host also says how tall and how wide it can be (see
       popupPlacement.ts). */
    .suggestion-popup {
        display: flex;
        flex-direction: column;
        min-width: min(304px, var(--popup-max-width, 304px));
        max-width: var(--popup-max-width, 400px);
        max-height: var(--popup-max-height, 360px);
        padding: 6px;
        background: var(--bg-raised);
        border-radius: 14px;
        box-shadow: var(--shadow-pop);
        font-family: var(--font-sans);
    }

    .suggestion-list {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        list-style: none;
        margin: 0;
        padding: 0;
    }

    .group {
        padding: 8px 10px 4px;
        font-size: 11.5px;
        font-weight: 600;
        color: var(--text-muted);
    }

    .group:not(:first-child) {
        margin-top: 6px;
        border-top: 1px solid var(--border-color);
        padding-top: 10px;
    }

    .suggestion-item {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 34px;
        padding: 4px 10px;
        border-radius: var(--radius-md);
        cursor: pointer;
    }

    .suggestion-item.selected {
        background-color: var(--accent-bg);
    }

    .item-icon {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 18px;
        height: 18px;
        flex-shrink: 0;
        color: var(--text-secondary);
    }

    .suggestion-item.selected .item-icon {
        color: var(--info-text);
    }

    .item-glyph {
        font-size: 18px;
        line-height: 1;
    }

    .item-icon :global(svg) {
        width: 18px;
        height: 18px;
    }

    .item-content {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 1px;
        min-width: 0;
    }

    .item-title {
        font-size: 13.5px;
        color: var(--text-primary);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .item-subtitle {
        font-size: 12px;
        color: var(--text-muted);
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .item-hint {
        flex-shrink: 0;
        padding-left: 12px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .item-hint.typed {
        font-family: var(--font-mono);
    }

    .foot {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 14px;
        margin-top: 4px;
        padding: 8px 10px 4px;
        border-top: 1px solid var(--border-color);
        font-size: 12px;
        color: var(--text-muted);
    }

    .suggestion-empty {
        padding: 16px;
        text-align: center;
        color: var(--text-secondary);
        font-size: 14px;
    }

    /* Sized for a finger, and no keys to name at the foot. */
    @media (pointer: coarse) {
        .suggestion-item {
            min-height: 44px;
            gap: 12px;
            font-size: 15px;
        }

        .item-title {
            font-size: 15px;
        }

        .foot {
            display: none;
        }
    }
</style>
