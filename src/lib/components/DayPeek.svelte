<script lang="ts">
    import { tick } from 'svelte';
    import { invoke } from '@tauri-apps/api/core';
    import { journalTitleFor, longJournalTitle, relativeDay } from '$lib/calendar/calendar';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import { log } from '$lib/log';
    import type { DocumentSummary } from '$lib/types';

    // What a day holds, while the pointer rests on it in the calendar: its
    // date and how far off it is, its first open todos, and its tags, so a
    // day can be looked into before it is opened.
    interface Props {
        date: Date;
        /** The day's journal, if it has one. */
        journal: DocumentSummary | undefined;
        today: Date;
        /** Where the day is on screen, to open under. */
        rect: DOMRect;
        /** Where the card's left edge goes: the calendar's, so it stays over the sidebar. */
        left: number;
    }

    let { date, journal, today, rect, left }: Props = $props();

    interface Peek {
        open_todos: string[];
        open_count: number;
        tags: string[];
        preview: string | null;
    }

    let peek = $state<Peek | null>(null);
    let failed = $state(false);

    $effect(() => {
        const id = journal?.id;
        peek = null;
        failed = false;
        if (!id) return;
        let live = true;
        invoke<Peek>('document_peek', { docId: id })
            .then((loaded) => {
                if (live) peek = loaded;
            })
            .catch((error) => {
                log.warn('[DayPeek] could not read the day:', error);
                if (live) failed = true;
            });
        return () => {
            live = false;
        };
    });

    // "Saturday, 28 November", as the journal is headed, with the year only
    // when it is another one.
    let heading = $derived.by(() => {
        const long = longJournalTitle(journalTitleFor(date)) ?? '';
        return date.getFullYear() === today.getFullYear() ? long.replace(/ \d{4}$/, '') : long;
    });
    let when = $derived(relativeDay(date, today));
    let more = $derived(peek ? peek.open_count - peek.open_todos.length : 0);
    let empty = $derived(
        !journal ||
            !journal.has_content ||
            (peek !== null &&
                peek.open_count === 0 &&
                peek.tags.length === 0 &&
                peek.preview === null),
    );

    // Under the day, from the calendar's left edge, and kept on screen;
    // above the day when there is no room below.
    let box = $state<HTMLDivElement | null>(null);
    let position = $state({ left: -9999, top: -9999 });
    $effect(() => {
        void peek;
        const el = box;
        if (!el) return;
        void tick().then(() => {
            const { width, height } = el.getBoundingClientRect();
            let top = rect.bottom + 8;
            if (top + height > window.innerHeight - 8) top = rect.top - 8 - height;
            const x = Math.min(left, window.innerWidth - 8 - width);
            position = { left: Math.max(8, x), top: Math.max(8, top) };
        });
    });
</script>

<div
    class="peek"
    role="tooltip"
    bind:this={box}
    style:left="{position.left}px"
    style:top="{position.top}px"
>
    <div class="head">
        <span class="date">{heading}</span>
        {#if when}<span class="when">{when}</span>{/if}
    </div>
    {#if empty}
        <p class="quiet">Nothing written</p>
    {:else if failed}
        <p class="quiet">Open the day to see what it holds</p>
    {:else if peek}
        {#each peek.open_todos as todo, i (i)}
            <div class="todo"><span class="cb" aria-hidden="true"></span><span>{todo}</span></div>
        {/each}
        {#if more > 0}
            <p class="quiet">and {more} more</p>
        {/if}
        {#if peek.open_count === 0 && peek.preview}
            <p class="preview">{peek.preview}</p>
        {/if}
        {#if peek.open_count > 0 || peek.tags.length > 0}
            <div class="chips">
                {#if peek.open_count > 0}
                    <span class="badge todo">{peek.open_count} open</span>
                {/if}
                {#each peek.tags.slice(0, 4) as tag (tag)}
                    <span class="tag-pill" style={tagHueStyle(tag)}
                        ><span class="hash">#</span>{tag}</span
                    >
                {/each}
                {#if peek.tags.length > 4}<span class="tag-pill">+{peek.tags.length - 4}</span>{/if}
            </div>
        {/if}
    {/if}
</div>

<style>
    .peek {
        position: fixed;
        z-index: 970;
        width: 260px;
        padding: 12px 14px;
        border-radius: var(--radius-lg);
        background: var(--bg-raised);
        box-shadow: var(--shadow-pop);
        pointer-events: none;
        font-size: 13px;
        line-height: 18px;
        color: var(--text-primary);
    }

    .head {
        display: flex;
        align-items: baseline;
        gap: 8px;
    }

    .date {
        font-weight: 600;
        font-size: 13.5px;
    }

    .when {
        font-size: 12px;
        color: var(--text-muted);
    }

    .todo {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        margin-top: 10px;
    }

    .todo + .todo {
        margin-top: 6px;
    }

    .todo .cb {
        width: 15px;
        height: 15px;
        margin-top: 2px;
        border-radius: 4px;
        cursor: default;
    }

    .todo span:last-child {
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }

    .quiet,
    .preview {
        margin: 8px 0 0;
        color: var(--text-muted);
    }

    .preview {
        display: -webkit-box;
        -webkit-line-clamp: 3;
        line-clamp: 3;
        -webkit-box-orient: vertical;
        overflow: hidden;
        color: var(--text-secondary);
    }

    .chips {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        margin-top: 10px;
    }
</style>
