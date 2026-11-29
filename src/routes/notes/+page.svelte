<script lang="ts">
    import { documents } from '$lib/stores/app';
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openDocument, openTag } from '$lib/services/navigation';
    import { loadTagsByDocument } from '$lib/services/tags';
    import { noteImport } from '$lib/import';
    import { onDestroy } from 'svelte';
    import {
        editedLabel,
        filterNotes,
        NOTE_ORDER_LABELS,
        NOTE_ORDERS,
        notesOf,
        openTodos,
        pinnedNotes,
        sortNotes,
    } from '$lib/notes/noteIndex';
    import { notesView } from '$lib/notes/notesView.svelte';
    import { tip } from '$lib/tooltip/tip';
    import { noteOrder } from '$lib/notes/noteOrder.svelte';
    import { NO_TAGS, tagsOf, type TagsByDocument } from '$lib/tags/documentTags';
    import type { DocumentSummary } from '$lib/types';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import PinToggle from '$lib/components/PinToggle.svelte';
    import NewNoteDialog from '$lib/components/NewNoteDialog.svelte';
    import RenameNoteDialog from '$lib/components/RenameNoteDialog.svelte';
    import DeleteNoteDialog from '$lib/components/DeleteNoteDialog.svelte';
    import TagPill from '$lib/components/TagPill.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';
    import { actions } from '$lib/menu/actions';
    import Select from '$lib/components/Select.svelte';
    import PageHead from '$lib/components/PageHead.svelte';
    import { menu } from '$lib/menu/menu.svelte';
    import { documentMenu } from '$lib/menu/documentMenu';
    import type { MenuItem } from '$lib/menu/items';
    import PhoneNotes from './PhoneNotes.svelte';
    import NotesList from '$lib/notes/NotesList.svelte';

    // Every note, on one page, with what can be done to one: open it, pin it
    // to the sidebar, rename it, delete it.
    //
    // Read from the document store rather than queried, as the journal index
    // is. All a row shows but its tags is kept current there by the save,
    // merge and pin paths, so a peer's rename or pin moves this page as well.
    let notes = $derived(notesOf($documents));
    let pinnedCount = $derived(notes.filter((note: DocumentSummary) => note.pinned).length);
    let notesSummary = $derived(
        `${notes.length} ${notes.length === 1 ? 'note' : 'notes'}` +
            (pinnedCount > 0 ? ` · ${pinnedCount} pinned` : ''),
    );

    // What each note is tagged with, and the one thing here SQL has to
    // answer: a tag lives in the note's content, so the store knows nothing
    // about one. The derived rows are what make the chips cover notes this
    // device has only ever received.
    //
    // Reloaded on every change to any document's derived rows, which a tag
    // being added, renamed or removed is, here or on a paired device. One
    // query answers every row.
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

    // Filtered here rather than by querying: the whole list is already in
    // hand, tags included, and one person's notes are not a corpus worth
    // paging. A note's tags find it as well as its title does, since both
    // are there on its row.
    let filter = $state('');
    let shown = $derived(sortNotes(filterNotes(notes, filter, tags), noteOrder.value));

    // Pinned notes as cards at the top, in the order they have in the
    // sidebar, and every other note under them, as the design draws it.
    let pinnedShown = $derived(pinnedNotes(shown));
    let rest = $derived(shown.filter((note) => !note.pinned));

    // "Edited yesterday", counted from now, which moves on at midnight.
    let now = $state(new Date());
    $effect(() => {
        const timer = setInterval(() => (now = new Date()), 60_000);
        return () => clearInterval(timer);
    });

    let creating = $state(false);
    let renaming = $state<DocumentSummary | null>(null);
    let deleting = $state<DocumentSummary | null>(null);

    // Each row's ⋮ button, to light the one whose menu is open.
    let rowButtons = $state<Record<string, HTMLButtonElement>>({});

    const sortOptions = NOTE_ORDERS.map((order) => ({
        value: order,
        label: NOTE_ORDER_LABELS[order],
    }));

    // A row's menu, from its ⋮ button or by right-clicking the row.
    function noteMenu(note: DocumentSummary): MenuItem[] {
        return documentMenu(note, {
            onRename: (n) => (renaming = n),
            onDelete: (n) => (deleting = n),
        });
    }

    // The phone header's own menu, for what has no room on its bar.
    function phoneMenu(): MenuItem[] {
        return [
            {
                label: noteImport.label,
                icon: 'download',
                disabled: noteImport.running,
                run: handleImport,
            },
        ];
    }

    // Markdown and HTML files in, a note each. The notes join this list as they are
    // made; one on its own opens, as a new note does, since that is what there
    // is to look at, unless the user has gone elsewhere since.
    // Whether an import is running, and how far it has got, is shared with
    // Settings, which can start one too.
    let here = true;
    onDestroy(() => (here = false));

    async function handleImport() {
        const result = await noteImport.start();
        if (here && result?.notes.length === 1) await openDocument(result.notes[0].id);
    }
</script>

{#snippet phoneBar()}
    <span class="phone-spacer"></span>
    <button
        class="m-btn"
        onclick={(e) => menu.toggle(e.currentTarget, phoneMenu(), 'Notes')}
        aria-label="More"
        aria-haspopup="menu"
    >
        <Icon name="more" size={22} />
    </button>
    <button class="m-btn accent" onclick={() => (creating = true)} aria-label="New note">
        <Icon name="compose" size={22} />
    </button>
{/snippet}

{#snippet more(note: DocumentSummary)}
    <button
        class="row-menu-btn"
        onclick={(e) => menu.toggle(e.currentTarget, noteMenu(note), note.title)}
        use:tip={{ label: 'More' }}
        aria-label="Options for {note.title}"
        aria-haspopup="menu"
        aria-expanded={menu.isOpenAt(rowButtons[note.id])}
        bind:this={rowButtons[note.id]}
    >
        <Icon name="more" size={16} />
    </button>
{/snippet}

<!-- A note as a card: pinned ones always, and every note in the Cards view. -->
{#snippet card(note: DocumentSummary)}
    {@const noteTags = tagsOf(tags, note.id)}
    {@const open = openTodos(note)}
    <div
        class="ncard"
        class:empty={!note.has_content}
        use:actions={{ items: () => noteMenu(note), label: note.title }}
    >
        <button class="card-open" onclick={() => openDocument(note.id)}>
            <span class="icon-tile accent card-icon"><Icon name="note" size={16} /></span>
            <span class="card-title">{note.title}</span>
        </button>
        {#if noteTags.length > 0}
            <span class="card-tags">
                {#each noteTags.slice(0, 2) as tag (tag)}
                    <TagPill name={tag} onclick={() => openTag(tag)} />
                {/each}
            </span>
        {/if}
        <span class="card-foot">
            {#if open > 0}
                <span class="badge todo">{open} open</span>
            {:else}
                <span class="quiet">Edited {editedLabel(note.updated_at, now).toLowerCase()}</span>
            {/if}
            <span class="card-more">{@render more(note)}</span>
        </span>
    </div>
{/snippet}

<!-- On a tablet, the list as a column, with the note to open beside it:
     the split a note's page has (see doc/[id]). -->
{#snippet notesColumn()}
    <NotesList />
{/snippet}

<WorkspaceShell title="Notes" headless {phoneBar} split={viewport.tablet ? notesColumn : undefined}>
    {#if viewport.phone}
        <PhoneNotes
            {notes}
            {shown}
            {tags}
            bind:filter
            onRename={(note) => (renaming = note)}
            onDelete={(note) => (deleting = note)}
        />
    {:else if viewport.tablet}
        <p class="pick">Pick a note to read it here.</p>
    {:else}
        <PageHead title="Notes" sub={notesSummary}>
            {#snippet tools()}
                {#if notes.length > 0}
                    <label class="field filter">
                        <Icon name="search" size={16} />
                        <input
                            type="search"
                            placeholder="Filter by title or #tag"
                            bind:value={filter}
                            aria-label="Filter notes by title or tag"
                        />
                    </label>
                    <Select
                        bind:value={noteOrder.value}
                        options={sortOptions}
                        label="Sort notes by"
                    />
                    <div class="seg" role="group" aria-label="View">
                        <button
                            class:on={notesView.value === 'list'}
                            aria-pressed={notesView.value === 'list'}
                            onclick={() => (notesView.value = 'list')}
                            use:tip={{ label: 'List' }}
                            aria-label="List"><Icon name="list" size={16} /></button
                        >
                        <button
                            class:on={notesView.value === 'cards'}
                            aria-pressed={notesView.value === 'cards'}
                            onclick={() => (notesView.value = 'cards')}
                            use:tip={{ label: 'Cards' }}
                            aria-label="Cards"><Icon name="grid" size={16} /></button
                        >
                    </div>
                {/if}
                <button
                    class="btn"
                    onclick={handleImport}
                    disabled={noteImport.running}
                    use:tip={{ label: 'Make a note of each Markdown or HTML file you pick' }}
                >
                    {noteImport.label}
                </button>
                <button class="btn primary" onclick={() => (creating = true)}>
                    <Icon name="plus" size={16} />New note
                </button>
            {/snippet}
        </PageHead>
        <div class="notes page-body">
            {#if notes.length === 0}
                <p class="note">
                    No notes yet. Press New note to start one, or Import to bring in Markdown or
                    HTML files.
                </p>
            {:else if shown.length === 0}
                <p class="note">No note matches "{filter.trim()}".</p>
            {:else}
                {#if pinnedShown.length > 0}
                    <h2 class="grp-h"><Icon name="pin" size={14} />Pinned</h2>
                    <div class="cards">
                        {#each pinnedShown as note (note.id)}
                            {@render card(note)}
                        {/each}
                    </div>
                {/if}
                {#if rest.length > 0}
                    {#if pinnedShown.length > 0}
                        <h2 class="grp-h all">All notes</h2>
                    {/if}
                    {#if notesView.value === 'cards'}
                        <div class="cards">
                            {#each rest as note (note.id)}
                                {@render card(note)}
                            {/each}
                        </div>
                    {:else}
                        <div class="table" role="table" aria-label="Notes">
                            <div class="trow head" role="row">
                                <span role="columnheader">Title</span>
                                <span role="columnheader" class="col-tags">Tags</span>
                                <span role="columnheader">Todos</span>
                                <span role="columnheader">Edited</span>
                                <span role="columnheader"><span class="sr-only">Actions</span></span
                                >
                            </div>
                            {#each rest as note (note.id)}
                                {@const noteTags = tagsOf(tags, note.id)}
                                {@const open = openTodos(note)}
                                <!-- The row is the container, not the button: the
                                     tags, the pin and the menu are buttons of their
                                     own, and one button cannot hold another. -->
                                <div
                                    class="trow"
                                    class:empty={!note.has_content}
                                    role="row"
                                    use:actions={{ items: () => noteMenu(note), label: note.title }}
                                >
                                    <span role="cell" class="cell-title">
                                        <button
                                            class="note-open"
                                            onclick={() => openDocument(note.id)}
                                        >
                                            <span class="note-title">{note.title}</span>
                                        </button>
                                    </span>
                                    <span class="note-tags col-tags" role="cell">
                                        {#each noteTags as tag (tag)}
                                            <TagPill name={tag} onclick={() => openTag(tag)} />
                                        {/each}
                                    </span>
                                    <span role="cell">
                                        {#if open > 0}
                                            <span class="badge todo">{open} open</span>
                                        {:else if note.todo_count > 0}
                                            <span class="badge ok"
                                                ><Icon name="check" size={12} />All done</span
                                            >
                                        {:else}
                                            <span class="quiet">None</span>
                                        {/if}
                                    </span>
                                    <span class="quiet" role="cell"
                                        >{editedLabel(note.updated_at, now)}</span
                                    >
                                    <span class="row-actions" role="cell">
                                        <PinToggle docId={note.id} pinned={note.pinned} />
                                        {@render more(note)}
                                    </span>
                                </div>
                            {/each}
                        </div>
                    {/if}
                {/if}
            {/if}
        </div>
    {/if}
</WorkspaceShell>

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
    .pick {
        flex: 1;
        display: grid;
        place-items: center;
        margin: 0;
        padding: 24px;
        font-size: 14px;
        color: var(--text-muted);
    }

    .filter {
        width: 250px;
    }

    .phone-spacer {
        flex: 1;
    }

    .note {
        margin: 24px 0;
        font-size: 14px;
        color: var(--text-muted);
        line-height: 1.6;
    }

    .grp-h {
        padding-left: 2px;
    }

    .grp-h :global(.icon) {
        color: var(--text-muted);
    }

    .grp-h.all {
        margin-top: 18px;
    }

    /* ── Cards ── */
    .cards {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
        gap: 12px;
        margin-top: 4px;
    }

    .ncard {
        position: relative;
        min-width: 0;
        min-height: 150px;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 14px 14px 10px;
        border-radius: var(--radius-lg);
        background: var(--bg-raised);
        box-shadow:
            0 0 0 1px var(--border-color),
            0 1px 2px rgba(0, 0, 0, 0.03);
    }

    .ncard:hover {
        box-shadow:
            0 0 0 1px var(--border-light),
            0 4px 12px -6px rgba(0, 0, 0, 0.15);
    }

    /* The whole card opens the note: the button's box covers the card, under
       the tags and the menu, which are buttons of their own. */
    .card-open {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 8px;
        padding: 0;
        border: none;
        background: none;
        color: var(--text-primary);
        text-align: left;
        cursor: pointer;
    }

    .card-open::after {
        content: '';
        position: absolute;
        inset: 0;
        border-radius: inherit;
    }

    .card-icon {
        width: 30px;
        height: 30px;
        border-radius: var(--radius-md);
    }

    .card-title {
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
        font-size: 14px;
        font-weight: 600;
        line-height: 19px;
    }

    .ncard.empty .card-title {
        color: var(--text-muted);
        font-weight: 500;
    }

    .card-tags {
        position: relative;
        display: flex;
        gap: 4px;
        overflow: hidden;
    }

    .card-foot {
        position: relative;
        display: flex;
        align-items: center;
        gap: 6px;
        margin-top: auto;
        min-height: 30px;
    }

    .card-more {
        margin-left: auto;
    }

    .quiet {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    /* ── The table ── */
    .table {
        --cols: minmax(0, 1fr) 230px 110px 110px 72px;
        margin: 4px -12px 0;
    }

    .trow {
        display: grid;
        grid-template-columns: var(--cols);
        align-items: center;
        gap: 12px;
        min-height: 44px;
        padding: 0 12px;
        border-radius: 10px;
    }

    .trow.head {
        min-height: 34px;
        margin-bottom: 4px;
        border-radius: 0;
        border-bottom: 1px solid var(--border-color);
        font-size: 12px;
        font-weight: 550;
        color: var(--text-muted);
    }

    .trow:not(.head):hover {
        background: var(--bg-hover);
    }

    .cell-title {
        min-width: 0;
    }

    .note-open {
        display: flex;
        align-items: center;
        width: 100%;
        min-width: 0;
        height: 44px;
        padding: 0;
        border: none;
        background: transparent;
        color: var(--text-primary);
        font-size: 14px;
        text-align: left;
        cursor: pointer;
    }

    .note-title {
        min-width: 0;
        font-weight: 550;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .trow.empty .note-title {
        color: var(--text-muted);
        font-weight: 450;
    }

    .note-tags {
        display: flex;
        gap: 4px;
        overflow: hidden;
    }

    .row-actions {
        display: flex;
        justify-content: flex-end;
        gap: 2px;
    }

    .row-menu-btn {
        position: relative;
        display: grid;
        place-items: center;
        width: 30px;
        height: 30px;
        padding: 0;
        border: none;
        border-radius: var(--radius-md);
        background: transparent;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .row-menu-btn:hover,
    .row-menu-btn[aria-expanded='true'] {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    /* With a pointer, a row's pin (unless pinned) and menu wait for it, so
       the list reads as titles. A touch screen keeps them. */
    @media (hover: hover) {
        .trow .row-menu-btn:not([aria-expanded='true']),
        .trow :global(.pin-toggle:not(.pinned)),
        .ncard .row-menu-btn:not([aria-expanded='true']) {
            opacity: 0;
        }

        .trow:hover .row-menu-btn,
        .trow:hover :global(.pin-toggle),
        .ncard:hover .row-menu-btn,
        .trow :global(:focus-visible),
        .ncard :global(:focus-visible) {
            opacity: 1;
        }
    }

    /* A tablet's width: the tags give their column to the title. */
    @media (max-width: 1099px) {
        .table {
            --cols: minmax(0, 1fr) 100px 100px 72px;
        }

        .col-tags {
            display: none;
        }
    }

    .sr-only {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip-path: inset(50%);
        white-space: nowrap;
    }
</style>
