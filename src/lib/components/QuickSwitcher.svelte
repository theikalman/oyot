<script lang="ts">
    import { tick } from 'svelte';
    import { goto } from '$app/navigation';
    import { documents } from '$lib/stores/app';
    import { openDocument, openTag } from '$lib/services/navigation';
    import { openJournal } from '$lib/services/journals';
    import { createNote } from '$lib/services/documentActions';
    import { loadAllTags, loadTagsByDocument } from '$lib/services/tags';
    import { loadPreviews } from '$lib/services/previews';
    import { openNextForEditing } from '$lib/editor/editorMode';
    import { journalTitleFor, longJournalTitle } from '$lib/calendar/calendar';
    import { switcher } from '$lib/switcher/switcher.svelte';
    import { appCommands } from '$lib/switcher/appCommands.svelte';
    import { groupStep, parseQuery } from '$lib/switcher/query';
    import { highlight, rank } from '$lib/switcher/rank';
    import { createSearch } from '$lib/search/searchStore.svelte';
    import { documentResults } from '$lib/search/results';
    import type { SnippetPart } from '$lib/search/snippet';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import { shortcutLabel } from '$lib/keyboard/keys';
    import { toasts } from '$lib/services/toast';
    import { NO_TAGS, tagsOf, type TagsByDocument } from '$lib/tags/documentTags';
    import type { TagSummary } from '$lib/tiptap/tags';
    import type { DocumentSummary } from '$lib/types';
    import Icon, { type IconName } from './Icon.svelte';

    // Jump anywhere by typing: a note by its title, a journal by its day or
    // by what it says, a tag, a place in the app; make a note of the words,
    // or search everything for them. Typing > first lists the commands
    // instead: the places, a new note, the sidebar, reading or editing.

    type Group = 'Go to' | 'Notes' | 'Journals' | 'Tags and actions' | 'Commands';

    interface Item {
        key: string;
        group: Group;
        icon: IconName;
        title: string;
        /** What of the title was typed, marked. Left out, nothing is. */
        mark?: string;
        /** The quieter second line. */
        subtitle?: string;
        /** A second line that is a snippet, with what matched marked. */
        snippet?: SnippetPart[];
        /** Words on the right: how many results, or the keys that do the same. */
        hint?: string;
        keys?: string | null;
        /** Its tile in the accent, for the pinned notes. */
        accent?: boolean;
        run: () => void | Promise<void>;
    }

    const PLACES: { title: string; path: string; icon: IconName; shortcut?: string }[] = [
        { title: 'Journals', path: '/journals', icon: 'journals', shortcut: 'journals' },
        { title: 'Notes', path: '/notes', icon: 'notes', shortcut: 'notes' },
        { title: 'Todos', path: '/todos', icon: 'todos', shortcut: 'todos' },
        { title: 'Tags', path: '/tags', icon: 'tags', shortcut: 'tags' },
        { title: 'Search', path: '/search', icon: 'search', shortcut: 'search' },
        { title: 'Help', path: '/help', icon: 'help', shortcut: 'help' },
        { title: 'Settings', path: '/settings', icon: 'settings', shortcut: 'settings' },
        { title: 'Devices & sync', path: '/settings/sync', icon: 'sync' },
        { title: 'Backup', path: '/settings/backup', icon: 'backup' },
        { title: 'Keyboard shortcuts', path: '/settings/shortcuts', icon: 'keyboard' },
        { title: 'About Oyot', path: '/settings/about', icon: 'info' },
    ];

    let raw = $state('');
    let selected = $state(0);
    let input = $state<HTMLInputElement | null>(null);
    let tags = $state<TagSummary[]>([]);
    let tagsByDoc = $state<TagsByDocument>(NO_TAGS);

    // Opened afresh each time, with the tags read again: they change with
    // every note, and the switcher is not open long enough to watch them.
    $effect(() => {
        if (!switcher.open) return;
        raw = '';
        selected = 0;
        void tick().then(() => input?.focus());
        void loadAllTags().then((loaded) => (tags = loaded));
        void loadTagsByDocument().then((loaded) => (tagsByDoc = loaded));
    });

    let query = $derived(parseQuery(raw));
    let q = $derived(query.text);

    // What the notes and journals say, as well as their titles, asked a
    // moment after the typing stops. Its count is what Search everything
    // would find.
    const search = createSearch();
    $effect(() => {
        if (!switcher.open || query.commands || !q) {
            search.clear();
            return;
        }
        return search.schedule(q, null);
    });

    // A note's opening words, for its second line.
    let previews = $state<Map<string, string>>(new Map());

    function close() {
        switcher.hide();
    }

    function go(path: string) {
        // eslint-disable-next-line svelte/no-navigation-without-resolve -- the app's own paths, resolved
        void goto(path);
    }

    function keysOf(shortcut: string | undefined): string | null {
        return shortcut ? customShortcuts.labelFor(shortcut) : null;
    }

    function plural(n: number, one: string, many: string) {
        return `${n} ${n === 1 ? one : many}`;
    }

    // A note's second line: pinned and what it opens with, or its tags and
    // how many todos are open.
    function noteLine(doc: DocumentSummary): string | undefined {
        const open = Math.max(doc.todo_count - doc.completed_todo_count, 0);
        const docTags = tagsOf(tagsByDoc, doc.id);
        const parts: string[] = [];
        if (doc.pinned) parts.push('Pinned');
        if (doc.pinned && previews.get(doc.id)) parts.push(previews.get(doc.id)!);
        else {
            if (docTags.length > 0) parts.push(docTags.map((t) => `#${t}`).join(' '));
            if (open > 0) parts.push(`${plural(open, 'open todo', 'open todos')}`);
            if (parts.length === 0 && previews.get(doc.id)) parts.push(previews.get(doc.id)!);
        }
        return parts.length > 0 ? parts.join(' · ') : undefined;
    }

    function noteItem(doc: DocumentSummary, mark: string): Item {
        return {
            key: doc.id,
            group: 'Notes',
            icon: 'note',
            title: doc.title,
            mark,
            subtitle: noteLine(doc),
            accent: doc.pinned,
            run: () => openDocument(doc.id),
        };
    }

    function dayOf(doc: DocumentSummary): string {
        return (longJournalTitle(doc.title) ?? doc.title).replace(
            ` ${new Date().getFullYear()}`,
            '',
        );
    }

    async function createFromWords() {
        try {
            const doc = await createNote(q);
            openNextForEditing(doc.id);
            await openDocument(doc.id);
        } catch (error) {
            console.error('[switcher] could not create a note:', error);
            toasts.error('Could not create this note');
        }
    }

    // ── The rows ──

    function commandItems(): Item[] {
        const today = journalTitleFor(new Date());
        const all: Item[] = [
            {
                key: 'go:today',
                group: 'Commands',
                icon: 'today',
                title: "Go to Today's journal",
                keys: keysOf('today'),
                run: () => openJournal(today),
            },
            ...PLACES.map((place): Item => ({
                key: `go:${place.path}`,
                group: 'Commands',
                icon: place.icon,
                title: `Go to ${place.title}`,
                keys: keysOf(place.shortcut),
                run: () => go(place.path),
            })),
            ...appCommands.list.map((cmd): Item => ({
                key: `cmd:${cmd.id}`,
                group: 'Commands',
                icon: cmd.icon,
                title: cmd.label,
                keys: keysOf(cmd.shortcut),
                run: cmd.run,
            })),
        ];
        if (!q) return all;
        return rank(all, q, (item) => item.title, all.length).map((item) => ({
            ...item,
            mark: q,
        }));
    }

    let items = $derived.by((): Item[] => {
        if (query.commands) return commandItems();
        const today = journalTitleFor(new Date());

        if (!q) {
            const out: Item[] = [
                {
                    key: 'today',
                    group: 'Go to',
                    icon: 'today',
                    title: "Today's journal",
                    keys: keysOf('today'),
                    run: () => openJournal(today),
                },
                ...PLACES.slice(0, 4).map((place): Item => ({
                    key: place.path,
                    group: 'Go to',
                    icon: place.icon,
                    title: place.title,
                    keys: keysOf(place.shortcut),
                    run: () => go(place.path),
                })),
            ];
            const recent = [...$documents]
                .filter((d) => d.doc_type === 'note')
                .sort((a, b) => b.updated_at - a.updated_at)
                .slice(0, 5);
            return [...out, ...recent.map((doc) => noteItem(doc, ''))];
        }

        // Notes by title, then those whose words match, below them.
        const byTitle = rank(
            $documents.filter((d) => d.doc_type === 'note'),
            q,
            (d) => d.title,
            6,
        );
        const titled = new Set(byTitle.map((d) => d.id));
        const found = documentResults(search.results).filter((r) => !titled.has(r.docId));
        const notes: Item[] = byTitle.map((doc) => noteItem(doc, q));
        for (const hit of found.filter((r) => r.docType === 'note').slice(0, 2)) {
            const doc = $documents.find((d) => d.id === hit.docId);
            if (!doc) continue;
            notes.push({ ...noteItem(doc, ''), snippet: hit.snippet, subtitle: undefined });
        }

        // Journals by their day, then by what they say.
        const dayText = (title: string) =>
            `${longJournalTitle(title) ?? ''} ${title}${title === today ? ' today' : ''}`;
        const byDay = rank(
            $documents.filter((d) => d.doc_type === 'journal'),
            q,
            (d) => dayText(d.title),
            3,
        );
        const days = new Set(byDay.map((d) => d.id));
        const journals: Item[] = byDay.map((doc) => ({
            key: doc.id,
            group: 'Journals',
            icon: 'journals',
            title: doc.title === today ? 'Today' : dayOf(doc),
            subtitle: doc.title === today ? dayOf(doc) : undefined,
            run: () => openDocument(doc.id),
        }));
        for (const hit of found
            .filter((r) => r.docType === 'journal' && !days.has(r.docId))
            .slice(0, 4 - Math.min(byDay.length, 2))) {
            const doc = $documents.find((d) => d.id === hit.docId);
            if (!doc) continue;
            journals.push({
                key: doc.id,
                group: 'Journals',
                icon: 'journals',
                title: doc.title === today ? 'Today' : dayOf(doc),
                snippet: hit.snippet,
                run: () => openDocument(doc.id),
            });
        }

        // Tags, then what can be done with the words.
        const rest: Item[] = rank(tags, q.replace(/^#/, ''), (t) => t.name, 3).map((tag) => ({
            key: `#${tag.name}`,
            group: 'Tags and actions',
            icon: 'tags',
            title: tag.name,
            mark: q.replace(/^#/, ''),
            subtitle: `Tag · ${plural(tag.documentCount, 'note', 'notes')}`,
            run: () => openTag(tag.name),
        }));
        const places: Item[] = rank(PLACES, q, (p) => p.title, 2).map((place) => ({
            key: place.path,
            group: 'Go to',
            icon: place.icon,
            title: place.title,
            mark: q,
            keys: keysOf(place.shortcut),
            run: () => go(place.path),
        }));
        rest.push(
            {
                key: 'create',
                group: 'Tags and actions',
                icon: 'plus',
                title: `Create a note called “${q}”`,
                keys: shortcutLabel('Mod-Enter', customShortcuts.command),
                run: createFromWords,
            },
            {
                key: 'search',
                group: 'Tags and actions',
                icon: 'search',
                title: `Search everything for “${q}”`,
                hint: search.searching
                    ? 'Searching...'
                    : search.results.length > 0
                      ? `${plural(search.results.length, 'result', 'results')}${search.more ? '+' : ''}`
                      : undefined,
                // eslint-disable-next-line svelte/no-navigation-without-resolve -- a resolved path with a query
                run: () => go(`/search?q=${encodeURIComponent(q)}`),
            },
        );
        return [...notes, ...journals, ...places, ...rest];
    });

    // The opening words of the notes listed, for their second line. Keyed
    // by which notes are listed, not by the rows, which show the words: read
    // from the rows, each answer would ask again.
    let noteIds = $derived(
        items
            .filter((i) => i.group === 'Notes')
            .map((i) => i.key)
            .join(' '),
    );
    $effect(() => {
        const ids = noteIds ? noteIds.split(' ') : [];
        if (ids.length === 0) return;
        let live = true;
        loadPreviews(ids)
            .then((loaded) => {
                if (live) previews = loaded;
            })
            .catch(() => {});
        return () => {
            live = false;
        };
    });

    // New words are a new list, from its top.
    $effect(() => {
        void raw;
        selected = 0;
    });

    async function choose(item: Item | undefined) {
        if (!item) return;
        close();
        await item.run();
    }

    function handleKeydown(event: KeyboardEvent) {
        if (event.isComposing) return;
        const mod = event.ctrlKey || event.metaKey;
        if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            close();
        } else if (event.key === 'ArrowDown') {
            event.preventDefault();
            selected = Math.min(selected + 1, items.length - 1);
        } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            selected = Math.max(selected - 1, 0);
        } else if (event.key === 'Tab') {
            event.preventDefault();
            selected = groupStep(
                items.map((i) => i.group),
                selected,
                event.shiftKey,
            );
        } else if (event.key === 'Enter' && mod) {
            event.preventDefault();
            void choose(items.find((i) => i.key === 'create'));
        } else if (event.key === 'Enter') {
            event.preventDefault();
            void choose(items[selected]);
        }
    }

    $effect(() => {
        void selected;
        void tick().then(() =>
            document.querySelector('.qs-item.selected')?.scrollIntoView({ block: 'nearest' }),
        );
    });
</script>

{#snippet marked(
    text: string,
    mark: string | undefined,
)}{#if mark}{#each highlight(text, mark) as run, r (r)}{#if run.match}<em>{run.text}</em
                >{:else}{run.text}{/if}{/each}{:else}{text}{/if}{/snippet}

{#if switcher.open}
    <div class="qs-scrim" role="presentation" onclick={close}></div>
    <div class="qs" role="dialog" aria-modal="true" aria-label="Quick switcher">
        <label class="qs-field">
            <Icon name={query.commands ? 'enter' : 'search'} size={20} />
            <input
                bind:this={input}
                bind:value={raw}
                onkeydown={handleKeydown}
                placeholder="Search or jump to"
                aria-label="Search or jump to"
                aria-controls="qs-list"
                aria-activedescendant={items[selected] ? `qs-${selected}` : undefined}
                autocomplete="off"
                spellcheck="false"
            />
            <span class="kbd">Esc</span>
        </label>
        <div class="qs-list" id="qs-list" role="listbox">
            {#each items as item, i (item.key)}
                {#if i === 0 || items[i - 1].group !== item.group}
                    <div class="qs-group">{item.group}</div>
                {/if}
                <button
                    id="qs-{i}"
                    class="qs-item"
                    class:selected={i === selected}
                    class:two={item.subtitle || item.snippet}
                    role="option"
                    aria-selected={i === selected}
                    onclick={() => choose(item)}
                    onmousemove={() => (selected = i)}
                >
                    <span class="qs-icon" class:accent={item.accent || i === selected}
                        ><Icon name={item.icon} size={16} /></span
                    >
                    <span class="qs-text">
                        <span class="qs-title">{@render marked(item.title, item.mark)}</span>
                        {#if item.snippet}
                            <span class="qs-sub"
                                >{#each item.snippet as part, p (p)}{#if part.match}<em
                                            >{part.text}</em
                                        >{:else}{part.text}{/if}{/each}</span
                            >
                        {:else if item.subtitle}
                            <span class="qs-sub">{item.subtitle}</span>
                        {/if}
                    </span>
                    {#if item.hint}
                        <span class="qs-hint">{item.hint}</span>
                    {/if}
                    {#if item.keys}
                        <span class="kbd">{item.keys}</span>
                    {:else if i === selected}
                        <span class="qs-hint">Open <span class="kbd">Enter</span></span>
                    {/if}
                </button>
            {/each}
            {#if items.length === 0}
                <p class="qs-none">No command is called that.</p>
            {/if}
        </div>
        <div class="qs-foot">
            <span><span class="kbd">↑</span> <span class="kbd">↓</span> move</span>
            <span><span class="kbd">Enter</span> open</span>
            <span><span class="kbd">Tab</span> next group</span>
            <span class="grow"></span>
            {#if query.commands}
                <span>Type the place or what to do</span>
            {:else}
                <span
                    >Type <span class="kbd">&gt;</span> for commands, like Go to Todos or New note</span
                >
            {/if}
        </div>
    </div>
{/if}

<style>
    .qs-scrim {
        position: fixed;
        inset: 0;
        z-index: 900;
        background: var(--scrim);
    }

    .qs {
        position: fixed;
        z-index: 901;
        top: calc(var(--safe-top) + 12vh);
        left: 50%;
        transform: translateX(-50%);
        width: min(640px, calc(100vw - 32px));
        max-height: calc(100dvh - var(--safe-top) - 16vh);
        display: flex;
        flex-direction: column;
        background: var(--bg-raised);
        border-radius: 16px;
        box-shadow: var(--shadow-pop);
        overflow: hidden;
        animation: qs-in 0.12s ease-out;
    }

    @keyframes qs-in {
        from {
            opacity: 0;
            transform: translateX(-50%) translateY(-6px) scale(0.98);
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .qs {
            animation: none;
        }
    }

    .qs-field {
        display: flex;
        align-items: center;
        gap: 12px;
        height: 60px;
        padding: 0 16px 0 18px;
        border-bottom: 1px solid var(--border-color);
        color: var(--text-muted);
    }

    .qs-field input {
        flex: 1;
        min-width: 0;
        border: none;
        outline: none;
        background: transparent;
        color: var(--text-primary);
        font-size: 18px;
    }

    .qs-field input::placeholder {
        color: var(--text-muted);
    }

    .qs-list {
        flex: 1;
        overflow-y: auto;
        padding: 8px;
    }

    .qs-group {
        padding: 10px 12px 4px;
        font-size: 12.5px;
        font-weight: 600;
        color: var(--text-muted);
    }

    .qs-group:first-child {
        padding-top: 4px;
    }

    .qs-item {
        display: flex;
        align-items: center;
        gap: 12px;
        width: 100%;
        min-height: 44px;
        padding: 0 12px;
        border: none;
        border-radius: 10px;
        background: none;
        color: var(--text-primary);
        text-align: left;
        cursor: pointer;
    }

    .qs-item.two {
        min-height: 50px;
    }

    .qs-item.selected {
        background: var(--accent-bg);
    }

    .qs-icon {
        width: 30px;
        height: 30px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        border-radius: var(--radius-md);
        background: var(--code-bg);
        box-shadow: inset 0 0 0 1px var(--border-color);
        color: var(--text-secondary);
    }

    .qs-icon.accent {
        background: var(--info-bg);
        box-shadow: none;
        color: var(--info-text);
    }

    .qs-text {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
    }

    .qs-title {
        font-size: 14px;
        font-weight: 550;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .qs-sub {
        margin-top: 1px;
        font-size: 12.5px;
        color: var(--text-muted);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .qs-text em {
        font-style: normal;
        color: var(--info-text);
        font-weight: 650;
    }

    .qs-hint {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 6px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .qs-none {
        margin: 16px 12px;
        font-size: 13.5px;
        color: var(--text-muted);
    }

    .qs-foot {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px 14px;
        min-height: 42px;
        padding: 0 18px;
        border-top: 1px solid var(--border-color);
        background: var(--code-bg);
        font-size: 12px;
        color: var(--text-muted);
    }

    .grow {
        flex: 1;
    }

    @media (pointer: coarse) {
        .qs-foot {
            display: none;
        }

        .qs {
            top: calc(var(--safe-top) + 12px);
        }
    }
</style>
