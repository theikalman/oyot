<script lang="ts">
    import { untrack } from 'svelte';
    import { page } from '$app/state';
    import { currentDocument, appStore } from '$lib/stores/app';
    import { loadDocument } from '$lib/services/documents';
    import { documentView } from '$lib/editor/documentView';
    import { opensForEditing } from '$lib/editor/editorMode';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import Editor from '$lib/editor/Editor.svelte';
    import EditToggle from '$lib/editor/EditToggle.svelte';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import PinToggle from '$lib/components/PinToggle.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import { tip } from '$lib/tooltip/tip';
    import { openEditor } from '$lib/editor/openEditor.svelte';
    import { swipe } from '$lib/gestures/swipe';
    import { openJournal } from '$lib/services/journals';
    import { toasts } from '$lib/services/toast';
    import {
        addDays,
        isoWeek,
        journalDateOf,
        journalTitleFor,
        longJournalTitle,
        monthLabel,
    } from '$lib/calendar/calendar';
    import { documents } from '$lib/stores/app';
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { loadTagsByDocument } from '$lib/services/tags';
    import { NO_TAGS, tagsOf, type TagsByDocument } from '$lib/tags/documentTags';
    import { viewport } from '$lib/utils/viewport.svelte';
    import PhoneSyncDot from '$lib/components/PhoneSyncDot.svelte';
    import WeekStrip from '$lib/components/WeekStrip.svelte';
    import RenameNoteDialog from '$lib/components/RenameNoteDialog.svelte';
    import DeleteNoteDialog from '$lib/components/DeleteNoteDialog.svelte';
    import { resolve } from '$app/paths';
    import { menu } from '$lib/menu/menu.svelte';
    import { documentMenu } from '$lib/menu/documentMenu';
    import { editedAgo } from '$lib/notes/noteIndex';
    import { outlinePanel } from '$lib/editor/outlineVisibility.svelte';
    import OutlinePanel from '$lib/editor/OutlinePanel.svelte';
    import JournalCalendar from '$lib/components/JournalCalendar.svelte';
    import NotesList from '$lib/notes/NotesList.svelte';
    import { goto } from '$app/navigation';
    import { appCommands } from '$lib/switcher/appCommands.svelte';
    import type { DocumentSummary } from '$lib/types';

    let activeDocument = $derived($currentDocument);

    // The URL is what says which document is open, so opening one is a
    // navigation and the back button works. Before this the only record was a
    // store, so there were no deep links, no history, and Android's hardware
    // back key exited the app from the only route there was.
    let routeId = $derived(page.params.id);

    // `?todo=` says which task item to put the cursor on, set by the todo
    // index when one of its rows is clicked. In the URL rather than in a
    // store so the jump survives a reload and the back button undoes it.
    let focusTodo = $derived.by(() => {
        const raw = page.url.searchParams.get('todo');
        if (raw === null) return null;
        const ordinal = Number(raw);
        return Number.isInteger(ordinal) && ordinal >= 0 ? ordinal : null;
    });
    let loadFailed = $state(false);

    // The last document this page had open. A document removed while open,
    // deleted here or by a paired device, leaves nothing open while the URL
    // still names it, and this is what tells that apart from a document that
    // has not arrived yet.
    let shownId = $state<string | null>(null);

    // Which document, if any, is being edited. Every open starts out
    // reading, notes and journals alike, and Edit is a choice made each time,
    // so looking something up cannot also change it by a stray tap. A note
    // just created is the exception, see $lib/editor/editorMode. Held here,
    // not in the editor, because this is what knows when a document is
    // opened, and opening is what sets it back.
    //
    // An id rather than a flag, so the choice belongs to one document. The
    // one being left stays on screen until the next has loaded, and a flag
    // set for a new note would have made that one editable in the meantime.
    let editingId = $state<string | null>(null);
    let editing = $derived(editingId !== null && editingId === activeDocument?.id);

    // Loads when the URL names a document that is not open. Only a change of
    // URL is a reason to, so the open document is read without subscribing to
    // it: it going away is not one. That is a document removed while it was
    // open, and loading it again can only fail. It used to, with an error
    // toast, every time a note was deleted while on screen.
    $effect(() => {
        const id = routeId;
        loadFailed = false;
        if (!id) return;
        editingId = opensForEditing(id) ? id : null;
        if (id === untrack(() => $currentDocument?.id)) {
            shownId = id;
            return;
        }

        let cancelled = false;
        void loadDocument(id)
            .then((doc) => {
                if (cancelled) return;
                appStore.setCurrentDocument(doc);
                shownId = doc.id;
            })
            .catch(() => {
                // loadDocument has already reported it. A bad id in the URL
                // is a dead end rather than an error state to recover from.
                if (!cancelled) loadFailed = true;
            });

        // A quick switch must not let the slower load win and show the
        // document the user has already navigated away from.
        return () => {
            cancelled = true;
        };
    });

    let view = $derived(documentView({ routeId, openId: activeDocument?.id, shownId, loadFailed }));

    // A journal is headed by its day written out, "Saturday, 24 October
    // 2026", rather than the YYYY-MM-DD it is stored under.
    let journalDate = $derived(
        activeDocument?.doc_type === 'journal' ? journalDateOf(activeDocument.title) : null,
    );
    let heading = $derived(
        activeDocument
            ? ((journalDate && longJournalTitle(activeDocument.title)) ?? activeDocument.title)
            : null,
    );
    let isToday = $derived(
        journalDate !== null && activeDocument?.title === journalTitleFor(new Date()),
    );

    // The arrows beside a journal's day, which do what the day before and
    // day after keys do.
    async function stepDay(delta: number) {
        if (!journalDate) return;
        const title = journalTitleFor(addDays(journalDate, delta));
        try {
            await openJournal(title);
        } catch (error) {
            console.error('[journal] could not open', title, error);
            toasts.error('Could not open that day');
        }
    }

    // ── On a phone ──
    // The header names the month, which opens the month in place of the
    // week; the journal itself is headed in the page by its day.
    let monthOpen = $state(false);
    let phoneJournal = $derived(viewport.phone && journalDate !== null);

    let journals = $derived($documents.filter((d) => d.doc_type === 'journal'));
    let summary = $derived($documents.find((d) => d.id === activeDocument?.id));
    let openTodos = $derived(
        summary ? Math.max(summary.todo_count - summary.completed_todo_count, 0) : 0,
    );

    // For the count in the document's head, at every size.
    let tags = $state<TagsByDocument>(NO_TAGS);
    $effect(() => {
        if (!activeDocument) return;
        void $indexRevision;
        let live = true;
        void loadTagsByDocument().then((loaded) => {
            if (live) tags = loaded;
        });
        return () => {
            live = false;
        };
    });
    let tagCount = $derived(activeDocument ? tagsOf(tags, activeDocument.id).length : 0);

    // "Saturday, 24 October", with the year only when it is not this one.
    let dayHeading = $derived.by(() => {
        if (!journalDate || !activeDocument) return '';
        const long = longJournalTitle(activeDocument.title) ?? '';
        return journalDate.getFullYear() === new Date().getFullYear()
            ? long.replace(/ \d{4}$/, '')
            : long;
    });

    // "Edited 2 minutes ago", counted on as the minutes pass.
    let now = $state(new Date());
    $effect(() => {
        const timer = setInterval(() => (now = new Date()), 30_000);
        return () => clearInterval(timer);
    });
    let edited = $derived(summary ? editedAgo(summary.updated_at, now) : '');

    // A note's head is in the page at every size but a phone's, whose bar
    // already names it; a journal's day heads it everywhere.
    let showHead = $derived(journalDate !== null || !viewport.phone);

    // A phone's Undo and Redo, on the bar while writing: the editor's own,
    // greyed when there is nothing to step to. Read after every change, a
    // microtask late, as the toolbar reads them (the redo stack is filled
    // only once an undo has been announced).
    let canUndo = $state(false);
    let canRedo = $state(false);
    $effect(() => {
        const ed = openEditor.editor;
        if (!ed) return;
        const read = () =>
            queueMicrotask(() => {
                if (ed.isDestroyed) return;
                canUndo = ed.can().undo();
                canRedo = ed.can().redo();
            });
        read();
        ed.on('transaction', read);
        return () => {
            ed.off('transaction', read);
        };
    });
    const history = {
        get canUndo() {
            return canUndo;
        },
        get canRedo() {
            return canRedo;
        },
        undo: () => canUndo && openEditor.editor?.chain().focus().undo().run(),
        redo: () => canRedo && openEditor.editor?.chain().focus().redo().run(),
    };

    // A tip the first times a journal is read on a phone, until a swipe
    // between days has been made, or the tip tapped away. Kept on this
    // device: it is about this phone's hands.
    const TIP_KEY = 'oyot:swipe-tip-seen';
    let tipSeen = $state(
        (() => {
            try {
                return localStorage.getItem(TIP_KEY) === 'true';
            } catch {
                return false;
            }
        })(),
    );
    const swipeTip = {
        learned() {
            if (tipSeen) return;
            tipSeen = true;
            try {
                localStorage.setItem(TIP_KEY, 'true');
            } catch {
                // Shown again next time, which is harmless.
            }
        },
    };

    // The header's More: what can be done to the open document.
    let renaming = $state<DocumentSummary | null>(null);
    let deleting = $state<DocumentSummary | null>(null);
    function showMore(button: HTMLElement) {
        if (!summary) return;
        menu.toggle(
            button,
            documentMenu(summary, {
                open: false,
                onRename: (doc) => (renaming = doc),
                onDelete: (doc) => (deleting = doc),
            }),
            summary.title,
        );
    }
    let moreButton = $state<HTMLButtonElement | null>(null);

    // The outline beside the page, where the window has room for it. On a
    // tablet, beside a journal, it is the month and the day's sections.
    let outlineShown = $derived(viewport.wide && outlinePanel.shown);
    let tabletPanel = $derived(viewport.tablet && journalDate !== null);

    function openYear() {
        // eslint-disable-next-line svelte/no-navigation-without-resolve -- resolved, with a query added
        void goto(`${resolve('/journals')}?view=year`);
    }

    async function pickDay(title: string) {
        try {
            await openJournal(title);
        } catch (error) {
            console.error('[journal] could not open', title, error);
            toasts.error('Could not open that day');
        }
    }

    function toggleEditing() {
        editingId = editing ? null : (activeDocument?.id ?? null);
    }

    // The quick switcher's > for the open document.
    $effect(() => {
        if (view !== 'editor') return;
        return appCommands.register({
            id: 'edit',
            label: editing ? 'Stop editing and read' : 'Edit this page',
            icon: editing ? 'read' : 'edit',
            shortcut: 'edit',
            run: toggleEditing,
        });
    });

    // The Edit button's shortcut, taken wherever focus is on the page, so it
    // works from the document while editing and from nowhere in particular
    // while reading, when the document cannot take focus.
    function handleKeydown(event: KeyboardEvent) {
        if (view !== 'editor' || !customShortcuts.matches('edit', event)) return;
        event.preventDefault();
        toggleEditing();
    }
</script>

<svelte:window onkeydown={handleKeydown} />

{#snippet docHead()}
    <header class="doc-head" class:phone={viewport.phone} class:writing={viewport.phone && editing}>
        <div class="eyebrow">
            {#if journalDate}
                {#if isToday}<span class="badge accent">Today</span>{/if}
                <span>Week {isoWeek(journalDate)}</span>
            {:else}
                <span class="badge">Note</span>
                {#if activeDocument?.pinned}<span>Pinned</span>{/if}
            {/if}
        </div>
        <h1>{journalDate ? dayHeading : activeDocument?.title}</h1>
        <div class="meta">
            {#if openTodos > 0}<span class="badge todo">{openTodos} open</span>{/if}
            {#if tagCount > 0}<span class="badge">{tagCount} {tagCount === 1 ? 'tag' : 'tags'}</span
                >{/if}
            {#if !viewport.phone && edited}
                <span class="edited">{editing ? 'Writing' : edited}</span>
            {/if}
        </div>
    </header>
{/snippet}

<!-- While writing on a phone, Undo and Redo take the menu's place:
     the drawer is not what is wanted with the keyboard up. -->
{#snippet writingLead()}
    <button
        class="m-btn"
        onclick={() => history.undo()}
        aria-label="Undo"
        aria-disabled={!history.canUndo || undefined}
        onmousedown={(e) => e.preventDefault()}><Icon name="undo" size={22} /></button
    >
    <button
        class="m-btn"
        onclick={() => history.redo()}
        aria-label="Redo"
        aria-disabled={!history.canRedo || undefined}
        onmousedown={(e) => e.preventDefault()}><Icon name="redo" size={22} /></button
    >
{/snippet}

<!-- A tablet's month beside the journal, sized for a finger. Pinching in
     on it opens the year on Journals. -->
{#snippet monthBeside()}
    <JournalCalendar
        {journals}
        currentJournalTitle={activeDocument?.title ?? null}
        today={new Date()}
        onPick={pickDay}
        touch
        onPinchIn={openYear}
    />
{/snippet}

<!-- On a tablet, a note is read beside the list of notes, which marks it:
     the URL still says which note is open (ADR 0015, ADR 0047). -->
{#snippet notesColumn()}
    <NotesList selected={activeDocument?.id ?? null} />
{/snippet}

<WorkspaceShell
    split={viewport.tablet && activeDocument?.doc_type === 'note' ? notesColumn : undefined}
    phoneLead={viewport.phone && editing ? writingLead : undefined}
    title={heading}
    crumb={journalDate
        ? { label: 'Journals', href: resolve('/journals') }
        : activeDocument?.doc_type === 'note'
          ? { label: 'Notes', href: resolve('/notes') }
          : null}
>
    {#snippet phoneBar()}
        {#if view === 'editor' && editing}
            <span
                class="saved middle"
                class:failed={openEditor.saveState === 'failed'}
                role="status"
            >
                {#if openEditor.saveState === 'saving'}
                    Saving...
                {:else if openEditor.saveState === 'failed'}
                    Not saved
                {:else}
                    <Icon name="check" size={14} />Saved
                {/if}
            </span>
            <button class="m-pill" onclick={toggleEditing}>Done</button>
        {:else}
            {#if journalDate}
                <button
                    class="month-btn"
                    onclick={() => (monthOpen = !monthOpen)}
                    aria-expanded={monthOpen}
                >
                    {monthLabel(journalDate)}
                    <span class="chev" class:up={monthOpen}
                        ><Icon name="chevron-down" size={16} /></span
                    >
                </button>
            {:else}
                <span class="phone-title">{activeDocument?.title ?? ''}</span>
                {#if activeDocument?.doc_type === 'note'}
                    <PinToggle docId={activeDocument.id} pinned={activeDocument.pinned} />
                {/if}
            {/if}
            <PhoneSyncDot />
            {#if view === 'editor'}
                <button class="m-btn" onclick={toggleEditing} aria-label="Edit">
                    <Icon name="edit" size={22} />
                </button>
            {/if}
        {/if}
    {/snippet}
    <!-- The day arrows, before the breadcrumb: what the day before and
         day after keys do. -->
    {#snippet lead()}
        {#if journalDate}
            <button
                class="day-step"
                onclick={() => stepDay(-1)}
                use:tip={{ label: 'The day before', shortcut: 'previousDay' }}
                aria-label="The day before"><Icon name="chevron-left" /></button
            >
            <button
                class="day-step"
                onclick={() => stepDay(1)}
                use:tip={{ label: 'The day after', shortcut: 'nextDay' }}
                aria-label="The day after"><Icon name="chevron-right" /></button
            >
        {/if}
    {/snippet}
    {#snippet tools()}
        {#if view === 'editor'}
            {#if editing}
                <span class="saved" class:failed={openEditor.saveState === 'failed'} role="status">
                    {#if openEditor.saveState === 'saving'}
                        Saving...
                    {:else if openEditor.saveState === 'failed'}
                        Not saved
                    {:else}
                        <Icon name="check" size={14} />Saved
                    {/if}
                </span>
            {/if}
            <EditToggle {editing} onToggle={toggleEditing} />
            <!-- Reading a note is when deciding to keep it at hand usually
                 happens. Only a note: a journal is reached by its day. The
                 pin is kept current on the open document by every path that
                 changes it, a peer's included. -->
            {#if activeDocument?.doc_type === 'note'}
                <PinToggle docId={activeDocument.id} pinned={activeDocument.pinned} />
            {/if}
            <button
                class="day-step"
                bind:this={moreButton}
                onclick={(e) => showMore(e.currentTarget)}
                use:tip={{ label: 'More' }}
                aria-label="More"
                aria-haspopup="menu"
                aria-expanded={menu.isOpenAt(moreButton ?? undefined)}><Icon name="more" /></button
            >
            {#if viewport.wide}
                <button
                    class="day-step"
                    class:on={outlinePanel.shown}
                    onclick={() => outlinePanel.toggle()}
                    use:tip={{ label: outlinePanel.shown ? 'Hide outline' : 'Show outline' }}
                    aria-label="Outline"
                    aria-pressed={outlinePanel.shown}><Icon name="panel-right" /></button
                >
            {/if}
        {/if}
    {/snippet}
    {#if view === 'editor'}
        <!-- On a touch screen, swiping a journal sideways while reading
             turns to the day before or after, as the arrows do. -->
        <div class="doc-body">
            <div
                class="swipe-area"
                use:swipe={{
                    // The week strip swipes its own weeks.
                    accept: (e) =>
                        journalDate !== null &&
                        !editing &&
                        !(e.target instanceof Element && e.target.closest('.week-strip')),
                    onSwipe: (direction) => {
                        swipeTip.learned();
                        void stepDay(direction === 'left' ? 1 : -1);
                    },
                }}
            >
                {#if phoneJournal && journalDate && !editing}
                    <WeekStrip
                        date={journalDate}
                        today={new Date()}
                        {journals}
                        bind:expanded={monthOpen}
                        onPick={pickDay}
                    />
                {/if}
                <Editor
                    {focusTodo}
                    editable={editing}
                    head={showHead ? docHead : undefined}
                    backlinks={!outlineShown}
                />
            </div>
            {#if outlineShown && activeDocument}
                <OutlinePanel docId={activeDocument.id} />
            {:else if tabletPanel && activeDocument}
                <OutlinePanel docId={activeDocument.id} calendar={monthBeside} />
            {/if}
            {#if viewport.phone && journalDate && !editing && !tipSeen}
                <button class="swipe-tip" onclick={() => swipeTip.learned()}>
                    <Icon name="chevron-left" size={16} />Swipe for the day before or after<Icon
                        name="chevron-right"
                        size={16}
                    />
                </button>
            {/if}
        </div>
    {:else if view === 'gone'}
        <div class="empty-state">
            <p>That note no longer exists.</p>
        </div>
    {:else}
        <div class="empty-state">
            <p>Loading...</p>
        </div>
    {/if}
</WorkspaceShell>

{#if renaming}
    <RenameNoteDialog doc={renaming} onClose={() => (renaming = null)} />
{/if}

{#if deleting}
    <DeleteNoteDialog doc={deleting} onClose={() => (deleting = null)} />
{/if}

<style>
    .month-btn {
        flex: 1;
        min-width: 0;
        height: 44px;
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 4px;
        border: none;
        background: none;
        color: var(--text-primary);
        font-size: 16px;
        font-weight: 600;
        -webkit-tap-highlight-color: transparent;
    }

    .chev {
        display: grid;
        color: var(--text-muted);
        transition: transform 0.15s;
    }

    .chev.up {
        transform: rotate(180deg);
    }

    .phone-title {
        flex: 1;
        min-width: 0;
        padding: 0 6px;
        font-size: 16px;
        font-weight: 600;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .saved {
        display: inline-flex;
        align-items: center;
        gap: 4px;
        margin: 0 8px;
        font-size: 13px;
        color: var(--text-muted);
    }

    /* In the middle of the bar, between Redo and Done. */
    .saved.middle {
        flex: 1;
        justify-content: center;
    }

    .saved :global(.icon) {
        color: var(--status-ok);
    }

    .saved.failed {
        color: var(--error-text);
    }

    /* The document's head, at the top of the page: what kind of page it
       is, its title large, and how it stands. */
    .doc-head {
        max-width: 680px;
        margin: 0 auto 26px;
    }

    .eyebrow {
        display: flex;
        align-items: center;
        gap: 8px;
        font-size: 13px;
        font-weight: 500;
        color: var(--text-muted);
    }

    .doc-head h1 {
        margin: 8px 0 12px;
        font-size: 32px;
        line-height: 40px;
        font-weight: 650;
        letter-spacing: -0.028em;
        overflow-wrap: anywhere;
    }

    .meta {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 6px;
    }

    .meta:empty {
        display: none;
    }

    .edited {
        margin-left: 4px;
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .doc-head.phone {
        margin-bottom: 18px;
    }

    /* Writing on a phone: only the title, smaller, so the lines being
       written have the room above the keyboard. */
    .doc-head.writing {
        margin-bottom: 14px;
    }

    .doc-head.writing .eyebrow,
    .doc-head.writing .meta {
        display: none;
    }

    .doc-head.writing h1 {
        margin: 0;
        font-size: 24px;
        line-height: 30px;
    }

    .doc-head.phone:not(.writing) h1 {
        margin: 8px 0 10px;
        font-size: 28px;
        line-height: 34px;
        font-weight: 680;
    }

    /* The page, and the outline beside it on a wide window. */
    .doc-body {
        flex: 1;
        min-height: 0;
        display: flex;
    }

    .swipe-area {
        min-width: 0;
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .day-step {
        width: 32px;
        height: 32px;
        display: grid;
        place-items: center;
        padding: 0;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .day-step:hover,
    .day-step[aria-expanded='true'] {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .day-step.on {
        color: var(--text-primary);
    }

    /* A phone swipes between days instead, and needs the room for the day. */
    @media (max-width: 480px) {
        .day-step {
            display: none;
        }
    }

    .empty-state {
        flex: 1;
        display: flex;
        align-items: center;
        justify-content: center;
        color: var(--text-muted);
    }

    /* Over the foot of the page, above the tab bar, until learned. */
    .swipe-tip {
        position: fixed;
        z-index: 101;
        left: 50%;
        bottom: calc(var(--safe-bottom) + 96px);
        transform: translateX(-50%);
        display: inline-flex;
        align-items: center;
        gap: 6px;
        height: 36px;
        padding: 0 14px;
        border: none;
        border-radius: 999px;
        background: var(--tip-bg);
        color: var(--tip-text);
        font-size: 13px;
        font-weight: 550;
        white-space: nowrap;
        box-shadow: 0 8px 20px -6px rgba(0, 0, 0, 0.35);
        animation: tip-in 0.3s ease-out 0.6s backwards;
    }

    @keyframes tip-in {
        from {
            opacity: 0;
            transform: translateX(-50%) translateY(6px);
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .swipe-tip {
            animation: none;
        }
    }
</style>
