<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';
    import type { Snippet } from 'svelte';
    import { documents } from '$lib/stores/app';
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openDocument, openTag } from '$lib/services/navigation';
    import { longJournalTitle } from '$lib/calendar/calendar';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import { log } from '$lib/log';
    import type { DocumentSummary } from '$lib/types';
    import Icon from '$lib/components/Icon.svelte';
    import { openEditor } from './openEditor.svelte';
    import { outlineOf, sectionAt, type Outline } from './outline';

    // Beside a long journal or note, on a wide window: its sections with the
    // todos still open in each, the tags it carries, and the notes it links
    // to and is linked from. Read from the editor as the user types.
    interface Props {
        docId: string;
        /**
         * A tablet's form, beside a journal: the month at its head, sized
         * for a finger, then the page's sections, and nothing else.
         */
        calendar?: Snippet;
    }

    let { docId, calendar }: Props = $props();
    let tablet = $derived(calendar !== undefined);

    const EMPTY: Outline = { sections: [], tags: [], links: [] };
    let outline = $state<Outline>(EMPTY);
    let current = $state(0);

    // Read again a moment after the document stops changing, not on every
    // key: a walk of a long journal is cheap, but not free.
    $effect(() => {
        const editor = openEditor.editor;
        if (!editor) {
            outline = EMPTY;
            return;
        }
        let timer: ReturnType<typeof setTimeout> | null = null;
        const read = () => {
            timer = null;
            if (!editor.isDestroyed) outline = outlineOf(editor.state.doc);
        };
        const schedule = () => {
            if (timer) clearTimeout(timer);
            timer = setTimeout(read, 200);
        };
        read();
        editor.on('update', schedule);
        return () => {
            if (timer) clearTimeout(timer);
            editor.off('update', schedule);
        };
    });

    function scroller(): HTMLElement | null {
        return openEditor.editor?.view.dom.closest<HTMLElement>('.editor-content') ?? null;
    }

    // Each section's distance from the top of what scrolls.
    function tops(box: HTMLElement): number[] {
        const editor = openEditor.editor;
        if (!editor) return [];
        const origin = box.getBoundingClientRect().top - box.scrollTop;
        return outline.sections.map((section) => {
            if (section.title === null) return 0;
            const el = editor.view.nodeDOM(section.pos);
            return el instanceof HTMLElement ? el.getBoundingClientRect().top - origin : 0;
        });
    }

    // Which section is in view, as the page scrolls.
    $effect(() => {
        void outline;
        const box = scroller();
        if (!box) return;
        let frame = 0;
        const update = () => {
            frame = 0;
            current = sectionAt(tops(box), box.scrollTop);
        };
        const onScroll = () => {
            if (!frame) frame = requestAnimationFrame(update);
        };
        update();
        box.addEventListener('scroll', onScroll, { passive: true });
        return () => {
            box.removeEventListener('scroll', onScroll);
            if (frame) cancelAnimationFrame(frame);
        };
    });

    function goTo(index: number) {
        const box = scroller();
        if (!box) return;
        const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        box.scrollTo({
            top: Math.max(tops(box)[index] - 16, 0),
            behavior: reduce ? 'auto' : 'smooth',
        });
    }

    function nameOf(doc: DocumentSummary): string {
        return doc.doc_type === 'journal' ? (longJournalTitle(doc.title) ?? doc.title) : doc.title;
    }

    let linksTo = $derived(
        outline.links
            .map((id) => $documents.find((d) => d.id === id))
            .filter((d): d is DocumentSummary => d !== undefined),
    );

    // What links here, asked again whenever any document's links change.
    let linkedFrom = $state<DocumentSummary[]>([]);
    $effect(() => {
        const id = docId;
        void $indexRevision;
        let live = true;
        invoke<DocumentSummary[]>('get_backlinks', { docId: id })
            .then((rows) => {
                if (live) linkedFrom = rows ?? [];
            })
            .catch((err) => {
                log.warn('[OutlinePanel] could not read backlinks:', err);
                if (live) linkedFrom = [];
            });
        return () => {
            live = false;
        };
    });
</script>

<aside class="outline" class:tablet aria-label="About this page">
    {#if calendar}
        <section class="cal">{@render calendar()}</section>
    {/if}
    {#if outline.sections.length > 0}
        <section>
            <h2 class="set-h">On this page</h2>
            <nav class="rows">
                {#each outline.sections as section, i (section.pos)}
                    <button
                        class="row"
                        class:sel={i === current}
                        class:sub={section.level > 2}
                        aria-current={i === current ? 'location' : undefined}
                        onclick={() => goTo(i)}
                    >
                        <span class="name">{section.title ?? 'Top of the page'}</span>
                        {#if section.open > 0}
                            <span class="open" aria-label="{section.open} open">{section.open}</span
                            >
                        {/if}
                    </button>
                {/each}
            </nav>
        </section>
    {/if}

    {#if outline.tags.length > 0 && !tablet}
        <section>
            <h2 class="set-h">Tags here</h2>
            <div class="tags">
                {#each outline.tags as tag (tag.name)}
                    <button
                        class="tag-pill"
                        style={tagHueStyle(tag.name)}
                        onclick={() => openTag(tag.name)}
                    >
                        <span class="hash">#</span>{tag.name}<span class="count">{tag.count}</span>
                    </button>
                {/each}
            </div>
        </section>
    {/if}

    {#if !tablet}
        <section>
            {#if linksTo.length > 0}
                <h2 class="set-h">Links to</h2>
                {#each linksTo as doc (doc.id)}
                    <button class="row link" onclick={() => openDocument(doc.id)}>
                        <Icon name={doc.doc_type === 'journal' ? 'journals' : 'note'} size={16} />
                        <span class="name">{nameOf(doc)}</span>
                    </button>
                {/each}
            {/if}
            <h2 class="set-h" class:gap={linksTo.length > 0}>Linked from</h2>
            {#if linkedFrom.length > 0}
                {#each linkedFrom as doc (doc.id)}
                    <button class="row link" onclick={() => openDocument(doc.id)}>
                        <Icon name={doc.doc_type === 'journal' ? 'journals' : 'note'} size={16} />
                        <span class="name">{nameOf(doc)}</span>
                    </button>
                {/each}
            {:else}
                <p class="none">No note links here yet.</p>
            {/if}
        </section>
    {/if}
</aside>

<style>
    .outline {
        width: 272px;
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 26px;
        padding: 22px 16px;
        overflow-y: auto;
        border-left: 1px solid var(--border-color);
    }

    .set-h {
        margin-left: 10px;
    }

    .set-h.gap {
        margin-top: 16px;
    }

    .rows {
        display: flex;
        flex-direction: column;
        gap: 1px;
    }

    .row {
        display: flex;
        align-items: center;
        gap: 10px;
        width: 100%;
        min-height: 32px;
        padding: 0 10px;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-primary);
        font-size: 13.5px;
        text-align: left;
        cursor: pointer;
    }

    .row:hover {
        background: var(--bg-hover);
    }

    .row.sel {
        background: var(--accent-bg);
    }

    .row.sub {
        padding-left: 22px;
    }

    /* A tablet's: wider, for the month, with rows for a finger. Left out
       where the page would be too narrow to read beside it. */
    .outline.tablet {
        width: 330px;
        gap: 40px;
        padding: 20px 18px;
    }

    .outline.tablet .row {
        min-height: 44px;
        font-size: 15px;
    }

    .outline.tablet .open {
        font-size: 13px;
    }

    @media (max-width: 999px) {
        .outline.tablet {
            display: none;
        }
    }

    .row.link {
        min-height: 36px;
    }

    .row.link :global(.icon) {
        flex-shrink: 0;
        color: var(--text-muted);
    }

    .name {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .open {
        margin-left: auto;
        font-size: 12px;
        font-weight: 550;
        font-variant-numeric: tabular-nums;
        color: var(--todo-text);
    }

    .tags {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        padding: 0 10px;
    }

    .tags .tag-pill {
        border: none;
        cursor: pointer;
    }

    .count {
        margin-left: 5px;
        color: var(--text-muted);
    }

    .none {
        margin: 0;
        padding: 0 10px;
        font-size: 13px;
        color: var(--text-muted);
    }
</style>
