<script lang="ts">
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { documents } from '$lib/stores/app';
    import { page } from '$app/state';
    import { goto } from '$app/navigation';
    import { resolve } from '$app/paths';
    import { openDocument, openDocumentAtTodo } from '$lib/services/navigation';
    import {
        formatJournalTitle,
        journalDateOf,
        journalTitleFor,
        longJournalTitle,
        relativeDay,
    } from '$lib/calendar/calendar';
    import {
        filterSections,
        groupByTag,
        openByDocument,
        tagChips,
        type PlacedTodo,
    } from '$lib/todos/filters';
    import { createTicker } from '$lib/todos/ticker.svelte';
    import { toasts } from '$lib/services/toast';
    import Select from '$lib/components/Select.svelte';
    import { menu } from '$lib/menu/menu.svelte';
    import { actions } from '$lib/menu/actions';
    import type { MenuItem } from '$lib/menu/items';
    import { tip } from '$lib/tooltip/tip';
    import { createTodoIndex } from '$lib/todos/todoStore.svelte';
    import { countAll, countOpen, type TodoGroup, type TodoHit } from '$lib/todos/grouping';
    import { findTerms, searchSections, searchTerms } from '$lib/todos/todoSearch';
    import { markSegments, todoSegments, type MarkedRun } from '$lib/todos/todoText';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import type { Snapshot } from './$types';
    import Icon from '$lib/components/Icon.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';
    import PageHead from '$lib/components/PageHead.svelte';
    import PhoneTodos from './PhoneTodos.svelte';

    // Every task item in every note and journal, on one page.
    //
    // The rows come from SQL, not from the documents: content lives in the
    // CRDT, and the indexer records each task item as it is written or merged
    // (see src/lib/editor/documentIndex.ts). That is what makes this page
    // cover documents this device has only ever received, and what makes a
    // peer ticking something off show up here.
    const todos = createTodoIndex();

    // Reloaded on every change to any document's derived rows: an edit here,
    // an edit on another route, a rename, a delete, a peer's edit arriving
    // while this page is open. Cheap enough to redo wholesale, and the
    // alternative is a second copy of the indexer's rules living here.
    $effect(() => {
        void $indexRevision;
        void todos.load();
        ticker.caughtUp();
    });

    // Ticks a todo where it is, on a phone or a desktop, with Undo.
    const ticker = createTicker();

    // On by default: the page is for what is still to do, and an unticked
    // box would bury it under everything already finished. The checkbox is
    // right there for anyone who wants the full history back.
    let hideCompleted = $state(true);

    // Finds a todo by the words in it (see $lib/todos/todoSearch). Filtered
    // here rather than queried, as the Notes and Tags pages filter theirs:
    // every todo is already in hand.
    let query = $state('');
    let terms = $derived(searchTerms(query));
    let searching = $derived(terms.length > 0);

    // What the search finds, finished todos included, which Hide completed
    // then takes out. Everything, while nothing is being searched for.
    let found = $derived(searchSections(todos.sections, terms));
    let foundCount = $derived(countAll(found));

    // Narrowed to one tag, or to one note or journal ("Show its todos"). In
    // the URL, so the Tags page's Its todos and a document's menu can link
    // here, and Back undoes a filter.
    let tag = $derived(page.url.searchParams.get('tag'));
    let docFilter = $derived(page.url.searchParams.get('doc'));

    function setFilter(next: { tag?: string | null; doc?: string | null }) {
        // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a copy to build the next URL from, not state
        const params = new URLSearchParams(page.url.searchParams);
        for (const [name, value] of Object.entries(next)) {
            if (value) params.set(name, value);
            else params.delete(name);
        }
        const q = params.toString();
        // eslint-disable-next-line svelte/no-navigation-without-resolve -- resolved, with a query added
        void goto(resolve('/todos') + (q ? `?${q}` : ''), { keepFocus: true, noScroll: true });
    }

    let narrowed = $derived(filterSections(found, { tag, docId: docFilter }));
    let docTitle = $derived.by(() => {
        const doc = docFilter ? $documents.find((d) => d.id === docFilter) : undefined;
        if (!doc) return null;
        return doc.doc_type === 'journal' ? (longJournalTitle(doc.title) ?? doc.title) : doc.title;
    });

    // The tags to narrow by: the most used as chips, the rest under More.
    const CHIPS = 8;
    let chips = $derived(tagChips(found));
    function moreTags(): MenuItem[] {
        return chips.slice(CHIPS).map((chip) => ({
            label: `#${chip.name}`,
            hint: String(chip.count),
            run: () => setFilter({ tag: chip.name }),
        }));
    }

    // Under each day or note, or under each tag.
    type GroupBy = 'document' | 'tag';
    let groupBy = $state<GroupBy>('document');
    const GROUP_OPTIONS = [
        { value: 'document', label: 'By day or note' },
        { value: 'tag', label: 'By tag' },
    ] as const;

    // Where the open todos are, beside the list: a click narrows to one.
    let where = $derived(openByDocument(filterSections(found, { tag })));
    let mostOpen = $derived(
        Math.max(1, ...where.journals.map((r) => r.open), ...where.notes.map((r) => r.open)),
    );

    // A ticked todo stays put until the list itself changes.
    $effect(() => {
        void [query, tag, docFilter, groupBy, hideCompleted];
        ticker.letGo();
    });

    // Under the title: how many are open, and how many are done.
    let todosSummary = $derived.by(() => {
        if (todos.loading && todos.isEmpty) return 'Collecting your todos...';
        if (todos.failed) return '';
        if (searching) return `${countOpen(found)} open of ${foundCount} matching`;
        const done = todos.totalCount - todos.openCount;
        return (
            `${todos.openCount} open of ${todos.totalCount}` + (done > 0 ? ` · ${done} done` : '')
        );
    });

    // Escape empties the box, as it does on the Search page.
    function handleSearchKeydown(event: KeyboardEvent) {
        if (event.key === 'Escape') query = '';
    }

    // Back from a todo this page opened, it is as it was left: the same
    // search over the same rows, rather than the whole list again and the
    // words to type a second time. SvelteKit keeps this for each entry in
    // the history, so opening the page from the sidebar, which is a new
    // entry, starts afresh.
    export const snapshot: Snapshot<{ query: string; hideCompleted: boolean }> = {
        capture: () => ({ query, hideCompleted }),
        restore: (saved) => {
            query = saved.query;
            hideCompleted = saved.hideCompleted;
        },
    };

    // Held in state rather than read at render time, so a page left open
    // overnight stops calling yesterday's journal "Today".
    let today = $state(new Date());

    $effect(() => {
        const refresh = () => {
            const now = new Date();
            if (now.toDateString() !== today.toDateString()) today = now;
        };
        const timer = setInterval(refresh, 60_000);
        document.addEventListener('visibilitychange', refresh);
        return () => {
            clearInterval(timer);
            document.removeEventListener('visibilitychange', refresh);
        };
    });

    function visible(group: TodoGroup): TodoHit[] {
        return hideCompleted
            ? group.todos.filter((todo) => !todo.checked || ticker.stays(todo))
            : group.todos;
    }

    // A group whose every item is done disappears with them, rather than
    // leaving a heading with nothing under it.
    function shown(groups: TodoGroup[]): TodoGroup[] {
        return groups.filter((group) => visible(group).length > 0);
    }

    // A day by name, "Monday, 30 November", or Today or Yesterday, which
    // then have the date beside them (see whenOf).
    function dayName(title: string): string {
        const short = formatJournalTitle(title, today);
        if (short === 'Today' || short === 'Yesterday') return short;
        return (longJournalTitle(title) ?? title).replace(` ${today.getFullYear()}`, '');
    }

    function heading(group: TodoGroup): string {
        return group.docType === 'journal' ? dayName(group.title) : group.title;
    }

    // Today's journal is where the eye should land first, so its heading is
    // drawn in the accent colour, as the calendar draws today's cell.
    function isToday(group: TodoGroup): boolean {
        return group.docType === 'journal' && group.title === journalTitleFor(today);
    }

    // A row's text as it is drawn: its chips, with what the search found
    // marked, so a todo found by part of a word shows which part.
    function drawn(todo: TodoHit, group: TodoGroup) {
        return markSegments(todoSegments(todo.text, group.tags), findTerms(todo.text, terms) ?? []);
    }

    function open(todo: TodoHit) {
        void openDocumentAtTodo(todo.document_id, todo.ordinal);
    }

    let journals = $derived(shown(narrowed.journals));
    let notes = $derived(shown(narrowed.notes));
    let nothingToShow = $derived(journals.length === 0 && notes.length === 0);

    let byTag = $derived(
        groupBy === 'tag'
            ? groupByTag(narrowed)
                  .map((g) => ({
                      ...g,
                      items: g.items.filter(
                          (item) => !hideCompleted || !item.todo.checked || ticker.stays(item.todo),
                      ),
                  }))
                  .filter((g) => g.items.length > 0)
            : [],
    );

    // A day's card says how far it is from today: "In 2 days".
    function whenOf(group: TodoGroup): string | null {
        if (group.docType !== 'journal') return null;
        const date = journalDateOf(group.title);
        if (!date) return null;
        const short = formatJournalTitle(group.title, today);
        // Today and Yesterday head the card; the date goes beside them.
        if (short === 'Today' || short === 'Yesterday') {
            return (longJournalTitle(group.title) ?? '').replace(` ${today.getFullYear()}`, '');
        }
        return relativeDay(date, today) || null;
    }

    function where_(group: TodoGroup): string {
        return group.docType === 'journal' ? 'journal' : 'note';
    }

    function todoMenu(todo: TodoHit, group: TodoGroup): MenuItem[] {
        return [
            {
                label: `Show in ${where_(group)}`,
                icon: 'open',
                run: () => open(todo),
            },
            {
                label: 'Copy text',
                icon: 'note',
                run: async () => {
                    try {
                        await navigator.clipboard.writeText(todo.text);
                        toasts.success('Copied');
                    } catch {
                        toasts.error('Could not copy');
                    }
                },
            },
        ];
    }

    // On a phone the search field waits behind a button in the header.
    let phoneSearch = $state(false);
</script>

<!-- Some of a todo's words, with the ones the search found marked. All on
     one line: a space between two runs would land inside a word. -->
{#snippet marked(runs: MarkedRun[])}{#each runs as run, r (r)}{#if run.match}<mark>{run.text}</mark
            >{:else}{run.text}{/if}{/each}{/snippet}

{#snippet phoneBar()}
    <span class="phone-spacer"></span>
    <button
        class="m-btn"
        onclick={() => (hideCompleted = !hideCompleted)}
        aria-label={hideCompleted ? 'Show done todos' : 'Hide done todos'}
        aria-pressed={!hideCompleted}
    >
        <Icon name={hideCompleted ? 'eye' : 'eye-off'} size={22} />
    </button>
    <button
        class="m-btn"
        class:accent={phoneSearch}
        onclick={() => {
            phoneSearch = !phoneSearch;
            if (!phoneSearch) query = '';
        }}
        aria-label="Find a todo"
        aria-expanded={phoneSearch}
    >
        <Icon name="search" size={22} />
    </button>
{/snippet}

<!-- One todo: its box ticks it where it is, its words open it in its note
     or journal. Grouped by tag, it says which one it is in. -->
{#snippet row(item: PlacedTodo, showWhere: boolean)}
    {@const todo = item.todo}
    {@const group = item.group}
    {@const checked = ticker.isChecked(todo)}
    <div
        class="td"
        class:done={checked}
        style:padding-left="{16 + todo.depth * 22}px"
        use:actions={{ items: () => todoMenu(todo, group), label: todo.text }}
    >
        <button
            class="cb"
            class:done={checked}
            role="checkbox"
            aria-checked={checked}
            aria-label={checked ? 'Mark as not done' : 'Mark as done'}
            onclick={() => ticker.tick(todo, !checked)}
        >
            {#if checked}<Icon name="check" size={12} />{/if}
        </button>
        <button class="x" class:empty={!todo.text} onclick={() => open(todo)}>
            {#if todo.text}
                {#each drawn(todo, group) as segment, i (i)}
                    {#if segment.kind === 'tag'}
                        <span class="tag-chip" style={tagHueStyle(segment.name)}
                            >{@render marked(segment.runs)}</span
                        >
                    {:else}
                        {@render marked(segment.runs)}
                    {/if}
                {/each}
            {:else}
                Empty item
            {/if}
        </button>
        <span class="side">
            {#if showWhere}<span class="quiet">{heading(group)}</span>{/if}
            {#if checked && ticker.stays(todo)}<span class="quiet">Just now</span>{/if}
            <span class="hover-only">
                <button class="btn ghost small" onclick={() => open(todo)}
                    >Show in {where_(group)}</button
                >
                <button
                    class="icon-btn"
                    onclick={(e) => menu.toggle(e.currentTarget, todoMenu(todo, group), todo.text)}
                    use:tip={{ label: 'More' }}
                    aria-label="More for this todo"
                    aria-haspopup="menu"><Icon name="more" size={16} /></button
                >
            </span>
        </span>
    </div>
{/snippet}

<WorkspaceShell title="Todos" headless {phoneBar}>
    {#if viewport.phone}
        <div class="phone-todos">
            {#if phoneSearch}
                <label class="phone-search">
                    <Icon name="search" size={16} />
                    <!-- svelte-ignore a11y_autofocus -->
                    <input
                        type="search"
                        placeholder="Search todos"
                        bind:value={query}
                        onkeydown={handleSearchKeydown}
                        aria-label="Search todos"
                        autofocus
                    />
                </label>
            {/if}
            {#if todos.failed}
                <p class="note error">
                    Could not read your todos right now. They are still in your notes.
                </p>
            {:else if todos.loading && todos.isEmpty}
                <p class="note">Loading...</p>
            {:else}
                <PhoneTodos
                    found={filterSections(found, { docId: docFilter })}
                    {hideCompleted}
                    {searching}
                    openCount={todos.openCount}
                    totalCount={todos.totalCount}
                    {today}
                    {ticker}
                    {tag}
                    onTag={(next) => setFilter({ tag: next })}
                />
            {/if}
        </div>
    {:else}
        <PageHead title="Todos" sub={todosSummary} live>
            {#snippet tools()}
                {#if !todos.isEmpty}
                    <label class="field find">
                        <Icon name="search" size={16} />
                        <input
                            type="search"
                            placeholder="Find a todo"
                            bind:value={query}
                            onkeydown={handleSearchKeydown}
                            aria-label="Find a todo"
                        />
                    </label>
                {/if}
                <Select bind:value={groupBy} options={GROUP_OPTIONS} label="Group todos" />
                <label class="hide-done">
                    Hide done
                    <button
                        class="switch"
                        class:on={hideCompleted}
                        role="switch"
                        aria-checked={hideCompleted}
                        aria-label="Hide done todos"
                        onclick={() => (hideCompleted = !hideCompleted)}
                    ></button>
                </label>
            {/snippet}
        </PageHead>
        {#if chips.length > 0 || docTitle}
            <div class="chips" role="group" aria-label="Filter by tag">
                {#if docTitle}
                    <button class="chip on doc" onclick={() => setFilter({ doc: null })}>
                        In {docTitle}<Icon name="x" size={14} />
                    </button>
                {/if}
                <button
                    class="chip"
                    class:on={!tag}
                    aria-pressed={!tag}
                    onclick={() => setFilter({ tag: null })}>All tags</button
                >
                {#each chips.slice(0, CHIPS) as chip (chip.name)}
                    <button
                        class="chip"
                        class:on={tag === chip.name}
                        style={tagHueStyle(chip.name)}
                        aria-pressed={tag === chip.name}
                        onclick={() => setFilter({ tag: tag === chip.name ? null : chip.name })}
                        ><b>#</b>{chip.name}</button
                    >
                {/each}
                {#if tag && !chips.slice(0, CHIPS).some((chip) => chip.name === tag)}
                    <button
                        class="chip on"
                        style={tagHueStyle(tag)}
                        aria-pressed="true"
                        onclick={() => setFilter({ tag: null })}><b>#</b>{tag}</button
                    >
                {/if}
                {#if chips.length > CHIPS}
                    <button
                        class="chip"
                        aria-haspopup="menu"
                        onclick={(e) => menu.toggle(e.currentTarget, moreTags(), 'More tags')}
                        >More<Icon name="chevron-down" size={14} /></button
                    >
                {/if}
            </div>
        {/if}
        <div class="todos page-body">
            <div class="columns">
                <div class="list">
                    {#if todos.failed}
                        <p class="note error">
                            Could not read your todos right now. They are still in your notes.
                        </p>
                    {:else if todos.loading && todos.isEmpty}
                        <p class="note">Loading...</p>
                    {:else if todos.isEmpty}
                        <p class="note">
                            Nothing yet. Type <code>/todo</code> in any note or journal and it will show
                            up here.
                        </p>
                    {:else if searching && nothingToShow}
                        <!-- Everything the search found can be finished and hidden, and
                             "no match" would then send someone looking for a todo that
                             is right there behind the checkbox. -->
                        <p class="note">
                            {#if foundCount === 0}
                                No todo matches "{query.trim()}".
                            {:else if foundCount === 1}
                                Only a completed todo matches "{query.trim()}". Turn off Hide done
                                to see it.
                            {:else}
                                Only completed todos match "{query.trim()}". Turn off Hide done to
                                see them.
                            {/if}
                        </p>
                    {:else if nothingToShow}
                        <p class="note">
                            {tag || docFilter ? 'Nothing open here.' : 'Everything here is done.'}
                        </p>
                    {:else if groupBy === 'tag'}
                        {#each byTag as g (g.tag ?? '')}
                            {@const open = g.items.filter((i) => !ticker.isChecked(i.todo)).length}
                            <section class="card tg">
                                <div class="tg-h">
                                    {#if g.tag}
                                        <span class="n" style={tagHueStyle(g.tag)}
                                            ><b class="hash">#</b>{g.tag}</span
                                        >
                                    {:else}
                                        <span class="n">No tag</span>
                                    {/if}
                                    <span class="grow"></span>
                                    {#if open > 0}<span class="badge todo">{open} open</span>{/if}
                                </div>
                                {#each g.items as item (`${item.group.docId}:${item.todo.ordinal}`)}
                                    {@render row(item, true)}
                                {/each}
                            </section>
                        {/each}
                    {:else}
                        {#each [...journals, ...notes] as group (group.docId)}
                            {@const items = visible(group).map((todo) => ({ todo, group }))}
                            {@const open = items.filter((i) => !ticker.isChecked(i.todo)).length}
                            {@const when = whenOf(group)}
                            <section class="card tg">
                                <div class="tg-h">
                                    <span class="n" class:today={isToday(group)}
                                        >{heading(group)}</span
                                    >
                                    {#if when}<span class="when">{when}</span>{/if}
                                    <span class="grow"></span>
                                    {#if open > 0}<span class="badge todo">{open} open</span>{/if}
                                    <button
                                        class="btn ghost small"
                                        onclick={() => openDocument(group.docId)}
                                        >Open {where_(group)}<Icon
                                            name="chevron-right"
                                            size={14}
                                        /></button
                                    >
                                </div>
                                {#each items as item (item.todo.ordinal)}
                                    {@render row(item, false)}
                                {/each}
                            </section>
                        {/each}
                    {/if}
                </div>

                {#if where.journals.length > 0 || where.notes.length > 0}
                    <aside class="where" aria-label="Where the open todos are">
                        {#each [{ label: 'Journals', rows: where.journals }, { label: 'Notes', rows: where.notes }] as side (side.label)}
                            {#if side.rows.length > 0}
                                <h2 class="set-h">
                                    {side.label}
                                    <span class="quiet"
                                        >· {side.rows.reduce((n, r) => n + r.open, 0)} open</span
                                    >
                                </h2>
                                {#each side.rows as r (r.docId)}
                                    <button
                                        class="src"
                                        class:on={docFilter === r.docId}
                                        aria-pressed={docFilter === r.docId}
                                        onclick={() =>
                                            setFilter({
                                                doc: docFilter === r.docId ? null : r.docId,
                                            })}
                                    >
                                        <span class="src-name">
                                            {side.label === 'Journals' ? dayName(r.title) : r.title}
                                        </span>
                                        <span class="bar"
                                            ><i
                                                style:width="{Math.max(
                                                    4,
                                                    (r.open / mostOpen) * 100,
                                                )}%"
                                            ></i></span
                                        >
                                        <span class="c">{r.open}</span>
                                    </button>
                                {/each}
                            {/if}
                        {/each}
                    </aside>
                {/if}
            </div>
        </div>
    {/if}
</WorkspaceShell>

<style>
    .find {
        width: 240px;
    }

    .hide-done {
        display: flex;
        align-items: center;
        gap: 10px;
        margin-left: 6px;
        font-size: 13px;
        color: var(--text-secondary);
    }

    .phone-spacer {
        flex: 1;
    }

    .phone-todos {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        /* Clear of the tab bar floating over the foot of the screen. */
        padding-bottom: 104px;
    }

    .phone-todos .note {
        margin: 24px 20px;
    }

    .phone-search {
        display: flex;
        align-items: center;
        gap: 8px;
        height: 40px;
        margin: 0 16px 10px;
        padding: 0 12px;
        border-radius: 12px;
        background: var(--bg-secondary);
        box-shadow: inset 0 0 0 1px var(--border-color);
        color: var(--text-muted);
    }

    .phone-search input {
        flex: 1;
        min-width: 0;
        border: none;
        outline: none;
        background: none;
        color: var(--text-primary);
        font-size: 15px;
    }

    .note {
        margin: 24px 0;
        font-size: 14px;
        color: var(--text-muted);
        line-height: 1.6;
    }

    .note.error {
        color: var(--status-error);
    }

    .note code {
        background: var(--code-bg);
        color: var(--text-primary);
        font-family: var(--font-mono);
        padding: 1px 5px;
        border-radius: var(--radius-sm);
    }

    /* ── Tag chips ── */
    .chips {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        padding: 0 40px 14px;
        flex-shrink: 0;
    }

    .chip {
        display: inline-flex;
        align-items: center;
        gap: 2px;
        height: 26px;
        padding: 0 10px 0 9px;
        border: none;
        border-radius: 999px;
        background: var(--code-bg);
        box-shadow: inset 0 0 0 1px var(--border-color);
        color: var(--text-secondary);
        font-size: 13px;
        font-weight: 500;
        cursor: pointer;
    }

    .chip b {
        color: var(--tag-hue, var(--tag-1));
        font-weight: 650;
    }

    .chip.on {
        background: var(--accent-bg);
        box-shadow: inset 0 0 0 1px var(--accent-color);
        color: var(--text-primary);
    }

    .chip.doc {
        gap: 6px;
    }

    /* The cards start right under the chips. */
    .chips + .page-body {
        padding-top: 0;
    }

    /* ── The list, and where the open todos are beside it ── */
    .columns {
        display: flex;
        align-items: flex-start;
        gap: 28px;
    }

    .list {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 14px;
    }

    .tg {
        overflow: hidden;
    }

    .tg-h {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 46px;
        padding: 0 10px 0 16px;
        border-bottom: 1px solid var(--border-color);
    }

    .tg-h .n {
        font-size: 14px;
        font-weight: 600;
    }

    .tg-h .n.today {
        color: var(--info-text);
    }

    .tg-h .hash {
        color: var(--tag-hue, var(--tag-1));
    }

    .when,
    .quiet {
        font-size: 12.5px;
        font-weight: 400;
        color: var(--text-muted);
    }

    .grow {
        flex: 1;
    }

    .btn.small {
        height: 28px;
        padding: 0 8px;
        font-size: 12.5px;
    }

    .td {
        position: relative;
        display: flex;
        align-items: flex-start;
        gap: 12px;
        padding: 10px 12px 10px 16px;
        font-size: 14px;
        line-height: 21px;
    }

    .td + .td {
        border-top: 1px solid var(--border-color);
    }

    .td:hover {
        background: var(--bg-hover);
    }

    .td .cb {
        margin-top: 2px;
    }

    .x {
        flex: 1;
        min-width: 0;
        padding: 0;
        border: none;
        background: none;
        color: var(--text-primary);
        font: inherit;
        text-align: left;
        cursor: pointer;
    }

    .td.done .x {
        color: var(--text-muted);
        text-decoration: line-through;
        text-decoration-color: var(--control-line);
    }

    .x.empty {
        color: var(--text-muted);
        font-style: italic;
    }

    .side {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 6px;
        min-height: 21px;
        padding-left: 12px;
    }

    .hover-only {
        display: flex;
        align-items: center;
        gap: 2px;
        margin: -3px 0;
    }

    .icon-btn {
        display: grid;
        place-items: center;
        width: 26px;
        height: 26px;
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

    @media (hover: hover) {
        .hover-only {
            display: none;
        }

        .td:hover .hover-only,
        .td:focus-within .hover-only {
            display: flex;
        }
    }

    .where {
        position: sticky;
        top: 0;
        width: 280px;
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 4px;
    }

    .where .set-h {
        margin: 0 0 4px 10px;
    }

    .where .set-h + .src {
        margin-top: 0;
    }

    .where .src + .set-h {
        margin-top: 18px;
    }

    .src {
        display: flex;
        align-items: center;
        gap: 10px;
        height: 32px;
        padding: 0 10px;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-secondary);
        font-size: 13.5px;
        text-align: left;
        cursor: pointer;
    }

    .src:hover {
        background: var(--bg-hover);
    }

    .src.on {
        background: var(--accent-bg);
        color: var(--text-primary);
    }

    .src-name {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .bar {
        width: 56px;
        height: 5px;
        flex-shrink: 0;
        border-radius: 3px;
        background: var(--code-bg);
        overflow: hidden;
    }

    .bar i {
        display: block;
        height: 100%;
        border-radius: inherit;
        background: var(--todo-open);
    }

    .c {
        width: 24px;
        text-align: right;
        font-size: 12px;
        font-variant-numeric: tabular-nums;
        color: var(--text-muted);
    }

    /* A tablet keeps the list to itself. */
    @media (max-width: 1199px) {
        .where {
            display: none;
        }
    }

    /* The editor's tag chip (EditorInstance.svelte), so a tag reads here the
       way it does in the note it came from, its # in the tag's own hue. */
    .tag-chip {
        display: inline-block;
        line-height: 20px;
        background-color: var(--code-bg);
        color: var(--text-secondary);
        padding: 1px 8px 1px 7px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--border-color);
        font-size: 12.5px;
        font-weight: 500;
        white-space: nowrap;
    }

    .tag-chip::first-letter {
        color: var(--tag-hue, var(--tag-1));
        font-weight: 650;
    }

    /* Finished with the rest of the line. */
    .td.done .tag-chip {
        color: var(--text-muted);
    }

    /* What the search found, in the Search page's highlight, and in the
       colour of the words around it, which is muted on a finished row. No
       padding, which would nudge the letters sideways as marks come and go
       with each key pressed. */
    mark {
        background: var(--warn-bg);
        color: inherit;
        border-radius: 2px;
    }
</style>
