<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';
    import type { Editor } from '@tiptap/core';
    import EditorInstance from '$lib/editor/EditorInstance.svelte';
    import { findState, setFindQuery, stepFind } from '$lib/editor/findInDocument';
    import { longJournalTitle } from '$lib/calendar/calendar';
    import { tip } from '$lib/tooltip/tip';
    import Icon from '$lib/components/Icon.svelte';
    import type { Document } from '$lib/types';
    import { log } from '$lib/log';

    // The chosen result on the Search page, shown beside the results: the
    // document itself with every place the words are marked, a step from one
    // to the next, and Open.
    //
    // Only to look at. Nothing pressed in it reaches the document: no tick
    // box ticks and no link is followed, because nothing here saves, and a
    // change made in it would be lost. Open is the way in.
    interface Props {
        docId: string | null;
        query: string;
        pinned?: boolean;
        onOpen: () => void;
    }

    let { docId, query, pinned = false, onOpen }: Props = $props();

    // Loaded a moment after the choice settles, so arrowing down a list does
    // not open every document on the way.
    let doc = $state<Document | null>(null);
    let failed = $state(false);
    $effect(() => {
        const id = docId;
        failed = false;
        if (!id) {
            doc = null;
            return;
        }
        let live = true;
        const timer = setTimeout(() => {
            invoke<Document>('get_document', { docId: id })
                .then((loaded) => {
                    if (live) doc = loaded;
                })
                .catch((error) => {
                    log.warn('[SearchPreview] could not load', id, error);
                    if (live) failed = true;
                });
        }, 150);
        return () => {
            live = false;
            clearTimeout(timer);
        };
    });

    let editor = $state.raw<Editor | null>(null);
    let matches = $state(0);
    let current = $state(-1);

    // The words, marked; the first place they are, in view.
    $effect(() => {
        const ed = editor;
        const words = query.trim();
        if (!ed || ed.isDestroyed) return;
        setFindQuery(ed.view, words);
        const read = () => {
            const found = findState(ed.state);
            matches = found.matches.length;
            current = found.current;
        };
        read();
        reveal();
        ed.on('transaction', read);
        return () => {
            ed.off('transaction', read);
        };
    });

    let body = $state<HTMLDivElement | null>(null);

    function reveal() {
        requestAnimationFrame(() =>
            body?.querySelector('.find-match.current')?.scrollIntoView({ block: 'center' }),
        );
    }

    function step(by: number) {
        if (!editor || matches === 0) return;
        stepFind(editor.view, by);
        reveal();
    }

    // Kept from the document: what would change it, or leave the page.
    function hold(event: Event) {
        event.preventDefault();
        event.stopPropagation();
    }

    function holdKeys(event: KeyboardEvent) {
        if (event.key === ' ' || event.key === 'Enter') hold(event);
    }

    let title = $derived(
        doc
            ? doc.doc_type === 'journal'
                ? (longJournalTitle(doc.title) ?? doc.title)
                : doc.title
            : '',
    );
</script>

<section class="preview" aria-label="Preview">
    {#if docId}
        <div class="bar">
            <span class="badge accent">{doc?.doc_type === 'journal' ? 'Journal' : 'Note'}</span>
            <span class="meta">
                {[
                    pinned ? 'Pinned' : '',
                    matches > 0 ? `${matches} ${matches === 1 ? 'match' : 'matches'}` : '',
                ]
                    .filter(Boolean)
                    .join(' · ')}
            </span>
            <span class="grow"></span>
            {#if matches > 1}
                <button
                    class="icon-btn"
                    onclick={() => step(-1)}
                    use:tip={{ label: 'Previous match' }}
                    aria-label="Previous match"><Icon name="chevron-up" /></button
                >
                <button
                    class="icon-btn"
                    onclick={() => step(1)}
                    use:tip={{ label: 'Next match' }}
                    aria-label="Next match"><Icon name="chevron-down" /></button
                >
                <span class="where">{current + 1} of {matches}</span>
            {/if}
            <button class="btn" onclick={onOpen}>Open<span class="kbd">Enter</span></button>
        </div>
        {#if failed}
            <p class="quiet">This one could not be shown. Open it to read it.</p>
        {:else if doc}
            <div
                class="body"
                bind:this={body}
                onclickcapture={hold}
                onmousedowncapture={hold}
                onkeydowncapture={holdKeys}
                onchangecapture={hold}
            >
                {#key doc.id}
                    <EditorInstance
                        document={doc}
                        editable={false}
                        onEditorReady={(ed) => (editor = ed)}
                        head={heading}
                    />
                {/key}
            </div>
        {/if}
    {:else}
        <p class="quiet">Choose a result to see it here.</p>
    {/if}
</section>

{#snippet heading()}
    <h1 class="title">{title}</h1>
{/snippet}

<style>
    .preview {
        flex: 1;
        min-width: 0;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .bar {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 8px;
        padding: 12px 20px 12px 24px;
        border-bottom: 1px solid var(--border-color);
    }

    .meta,
    .where {
        font-size: 12.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .grow {
        flex: 1;
    }

    .btn .kbd {
        margin-left: 2px;
    }

    .icon-btn {
        display: grid;
        place-items: center;
        width: 32px;
        height: 32px;
        padding: 0;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .body {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    /* Nothing in it can be pressed, so nothing looks as if it could. */
    .body :global(.tiptap *) {
        cursor: default !important;
    }

    .title {
        max-width: 680px;
        margin: 0 auto 18px;
        font-size: 32px;
        line-height: 40px;
        font-weight: 650;
        letter-spacing: -0.028em;
    }

    .quiet {
        margin: auto;
        padding: 24px;
        font-size: 14px;
        color: var(--text-muted);
        text-align: center;
    }
</style>
