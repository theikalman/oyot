<script lang="ts">
    import { documents } from '$lib/stores/app';
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openDocument } from '$lib/services/navigation';
    import { loadTagsByDocument } from '$lib/services/tags';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import { NO_TAGS, tagsOf, type TagsByDocument } from '$lib/tags/documentTags';
    import type { DocumentSummary } from '$lib/types';
    import {
        editedLabel,
        filterNotes,
        nextNoteOrder,
        NOTE_ORDER_LABELS,
        notesOf,
        openTodos,
        pinnedNotes,
        sortNotes,
    } from './noteIndex';
    import { noteOrder } from './noteOrder.svelte';
    import { actions } from '$lib/menu/actions';
    import { documentMenu } from '$lib/menu/documentMenu';
    import { tip } from '$lib/tooltip/tip';
    import Icon from '$lib/components/Icon.svelte';
    import NewNoteDialog from '$lib/components/NewNoteDialog.svelte';
    import RenameNoteDialog from '$lib/components/RenameNoteDialog.svelte';
    import DeleteNoteDialog from '$lib/components/DeleteNoteDialog.svelte';

    // Every note, as a column beside the open one on a tablet: its title, a
    // count, a filter, Sort and New, then the pinned notes and the rest,
    // each a row with its tags and open todos. The open note is marked.
    interface Props {
        /** The note open beside the list. */
        selected?: string | null;
    }

    let { selected = null }: Props = $props();

    let notes = $derived(notesOf($documents));

    let tags = $state<TagsByDocument>(NO_TAGS);
    $effect(() => {
        void $indexRevision;
        let live = true;
        void loadTagsByDocument().then((loaded) => {
            if (live) tags = loaded;
        });
        return () => {
            live = false;
        };
    });

    let filter = $state('');
    let shown = $derived(sortNotes(filterNotes(notes, filter, tags), noteOrder.value));
    let pinned = $derived(pinnedNotes(shown));
    let rest = $derived(shown.filter((note) => !note.pinned));

    let now = $state(new Date());
    $effect(() => {
        const timer = setInterval(() => (now = new Date()), 60_000);
        return () => clearInterval(timer);
    });

    let creating = $state(false);
    let renaming = $state<DocumentSummary | null>(null);
    let deleting = $state<DocumentSummary | null>(null);

    function menuFor(note: DocumentSummary) {
        return documentMenu(note, {
            onRename: (n) => (renaming = n),
            onDelete: (n) => (deleting = n),
        });
    }

    let nextOrder = $derived(nextNoteOrder(noteOrder.value));
</script>

{#snippet row(note: DocumentSummary)}
    {@const noteTags = tagsOf(tags, note.id)}
    {@const open = openTodos(note)}
    <button
        class="tn"
        class:sel={note.id === selected}
        class:empty={!note.has_content}
        aria-current={note.id === selected ? 'page' : undefined}
        onclick={() => openDocument(note.id)}
        use:actions={{ items: () => menuFor(note), label: note.title, longPress: true }}
    >
        <span class="main">
            <span class="t">{note.title}</span>
            <span class="m">
                {#each noteTags.slice(0, 2) as tag (tag)}
                    <span class="tag-pill" style={tagHueStyle(tag)}
                        ><span class="hash">#</span>{tag}</span
                    >
                {:else}
                    <span class="quiet">{editedLabel(note.updated_at, now)}</span>
                {/each}
            </span>
        </span>
        {#if open > 0}<span class="badge todo">{open} open</span>{/if}
    </button>
{/snippet}

<section class="notes-list" aria-label="Notes">
    <div class="head">
        <div class="grow">
            <h2 class="pg-title">Notes</h2>
            <p class="pg-sub">{notes.length} {notes.length === 1 ? 'note' : 'notes'}</p>
        </div>
        <button
            class="icon-btn"
            onclick={() => (noteOrder.value = nextOrder)}
            use:tip={{ label: `Sorted by ${NOTE_ORDER_LABELS[noteOrder.value]}` }}
            aria-label="Sorted by {NOTE_ORDER_LABELS[noteOrder.value]}. Sort by {NOTE_ORDER_LABELS[
                nextOrder
            ]} instead"
        >
            <Icon name="list" />
        </button>
        <button class="btn primary new" onclick={() => (creating = true)}>
            <Icon name="plus" size={16} />New
        </button>
    </div>
    <div class="filter">
        <label class="field">
            <Icon name="search" size={16} />
            <input
                type="search"
                placeholder="Filter by title or #tag"
                bind:value={filter}
                aria-label="Filter notes by title or tag"
            />
        </label>
    </div>
    <div class="rows">
        {#if pinned.length > 0}
            <h3 class="grp-h">Pinned</h3>
            {#each pinned as note (note.id)}{@render row(note)}{/each}
        {/if}
        {#if rest.length > 0}
            {#if pinned.length > 0}<h3 class="grp-h">All notes</h3>{/if}
            {#each rest as note (note.id)}{@render row(note)}{/each}
        {/if}
        {#if shown.length === 0}
            <p class="none">
                {notes.length === 0 ? 'No notes yet.' : `No note matches "${filter.trim()}".`}
            </p>
        {/if}
    </div>
</section>

{#if creating}
    <NewNoteDialog onClose={() => (creating = false)} />
{/if}
{#if renaming}
    <RenameNoteDialog doc={renaming} onClose={() => (renaming = null)} />
{/if}
{#if deleting}
    <DeleteNoteDialog doc={deleting} onClose={() => (deleting = null)} />
{/if}

<style>
    .notes-list {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .head {
        display: flex;
        align-items: center;
        gap: 6px;
        padding: 18px 12px 10px 20px;
    }

    .grow {
        flex: 1;
        min-width: 0;
    }

    .icon-btn {
        display: grid;
        place-items: center;
        width: 40px;
        height: 40px;
        padding: 0;
        border: none;
        border-radius: 10px;
        background: none;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .icon-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .new {
        height: 40px;
        padding: 0 14px;
        font-size: 14px;
    }

    .filter {
        padding: 0 16px 10px;
    }

    .filter .field {
        height: 40px;
        font-size: 15px;
    }

    .rows {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 2px;
        padding: 0 8px 24px;
    }

    .tn {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        min-height: 58px;
        padding: 8px 14px;
        border: none;
        border-radius: 12px;
        background: none;
        color: var(--text-primary);
        text-align: left;
        cursor: pointer;
        -webkit-tap-highlight-color: transparent;
    }

    .tn:hover {
        background: var(--bg-hover);
    }

    .tn.sel {
        background: var(--accent-bg);
        box-shadow: inset 0 0 0 1px var(--accent-color);
    }

    .main {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
    }

    .t {
        font-size: 15px;
        font-weight: 600;
        line-height: 20px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .tn.empty .t {
        color: var(--text-muted);
        font-weight: 500;
    }

    .m {
        display: flex;
        align-items: center;
        gap: 4px;
        margin-top: 4px;
        overflow: hidden;
    }

    .m .tag-pill {
        height: 20px;
        font-size: 11.5px;
        padding: 0 7px 0 6px;
    }

    .quiet {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .none {
        margin: 16px 14px;
        font-size: 14px;
        color: var(--text-muted);
    }
</style>
