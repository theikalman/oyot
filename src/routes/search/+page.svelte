<script lang="ts">
    import { tick, untrack } from 'svelte';
    import { afterNavigate } from '$app/navigation';
    import { page } from '$app/state';
    import { documents } from '$lib/stores/app';
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openDocument, openDocumentAtTodo, openHome } from '$lib/services/navigation';
    import {
        formatJournalTitle,
        journalDateOf,
        journalTitleFor,
        longJournalTitle,
        relativeDay,
    } from '$lib/calendar/calendar';
    import { viewport } from '$lib/utils/viewport.svelte';
    import SearchPreview from '$lib/search/SearchPreview.svelte';
    import Icon, { type IconName } from '$lib/components/Icon.svelte';
    import { createSearch } from '$lib/search/searchStore.svelte';
    import { createTodoIndex } from '$lib/todos/todoStore.svelte';
    import { createDocumentTags } from '$lib/tags/tagStore.svelte';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import { searchTerms } from '$lib/todos/todoSearch';
    import {
        SCOPES,
        documentTypeFor,
        isScope,
        isTextScope,
        scopeInfo,
        type SearchScope,
    } from '$lib/search/scopes';
    import {
        documentResults,
        taggedResults,
        tagTerms,
        todoResults,
        type SearchResult,
    } from '$lib/search/results';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import type { Snapshot } from './$types';

    // Every way of finding something, on one page: the words in every note
    // and journal, or in the notes alone, the journals alone, the todos, or
    // the tags. Each is answered where its rows already are (see
    // $lib/search/results), and listed the same way, a row that opens what it
    // names.

    // A search handed over by the quick switcher arrives as ?q=.
    let query = $state(page.url.searchParams.get('q') ?? '');
    let scope = $state<SearchScope>('all');
    let info = $derived(scopeInfo(scope));

    // A touch screen's keyboard covers half of it, so some of what suits a
    // keyboard is left out there. Asked once: a device does not change.
    const touch = typeof window !== 'undefined' && window.matchMedia('(pointer: coarse)').matches;

    // Titles and text, from the full-text index, the one search that has to
    // ask Rust as the user types. Asked again whenever any document's indexed
    // words change, here or arriving from a peer, so a hit never names a
    // note that has been deleted since.
    const search = createSearch();

    $effect(() => {
        void $indexRevision;
        if (!isTextScope(scope)) {
            search.clear();
            return;
        }
        return search.schedule(query.trim(), documentTypeFor(scope));
    });

    // Todos and tags are filtered here, as the Todos and Notes pages filter
    // theirs: every row is already in hand once read. Read when they are
    // the choice, and again on every change to the derived rows.
    const todos = createTodoIndex();
    const documentTags = createDocumentTags();

    $effect(() => {
        void $indexRevision;
        if (scope === 'todos') void todos.load();
    });

    $effect(() => {
        void $indexRevision;
        if (scope === 'tags') void documentTags.load();
    });

    // What there is to look for. A hash on its own is nothing yet to a
    // search by tag.
    let asked = $derived((scope === 'tags' ? tagTerms(query) : searchTerms(query)).length > 0);

    let results = $derived.by((): SearchResult[] => {
        if (scope === 'todos') return todoResults(todos.sections, searchTerms(query));
        if (scope === 'tags') return taggedResults($documents, documentTags.tags, tagTerms(query));
        return documentResults(search.results);
    });

    // Where the answer is. Rows already found stay up while the next answer
    // is on its way, so the list does not blink at every key.
    let status = $derived.by((): 'idle' | 'loading' | 'failed' | 'ready' => {
        if (!asked) return 'idle';
        if (scope === 'todos') {
            if (todos.failed) return 'failed';
            return todos.loading && todos.isEmpty ? 'loading' : 'ready';
        }
        if (scope === 'tags') {
            if (documentTags.failed) return 'failed';
            return documentTags.loading && documentTags.tags.size === 0 ? 'loading' : 'ready';
        }
        if (search.failed) return 'failed';
        return search.searching && search.results.length === 0 ? 'loading' : 'ready';
    });

    let summary = $derived.by(() => {
        if (status === 'loading') return 'Searching...';
        if (status !== 'ready' || results.length === 0) return '';
        const count = results.length;
        if (isTextScope(scope) && search.more) {
            return `More than ${count} results, the best first. Another word narrows them down.`;
        }
        const said = `${count} ${count === 1 ? 'result' : 'results'}`;
        return viewport.phone && isTextScope(scope) ? `${said}, titles first` : said;
    });

    // A phone's Cancel: back to where Search was opened from, or to today's
    // journal when it was the first page.
    function cancel() {
        if (history.length > 1) history.back();
        else void openHome();
    }

    // How many each choice finds, for the words as they are: the counts
    // beside All, Notes and Journals. All answers for the other two; a
    // choice made answers for itself. Forgotten when the words change.
    let counts = $state<Partial<Record<SearchScope, string>>>({});
    let countedFor = '';
    $effect(() => {
        const words = query.trim();
        if (status !== 'ready' && words === countedFor) return;
        const before = words === countedFor ? untrack(() => counts) : {};
        countedFor = words;
        if (status !== 'ready') {
            counts = {};
            return;
        }
        const capped = isTextScope(scope) && search.more;
        const n = (k: number) => `${k}${capped ? '+' : ''}`;
        if (scope === 'all') {
            counts = {
                ...before,
                all: n(results.length),
                ...(capped
                    ? {}
                    : {
                          notes: String(results.filter((r) => r.docType === 'note').length),
                          journals: String(results.filter((r) => r.docType === 'journal').length),
                      }),
            };
        } else {
            counts = { ...before, [scope]: n(results.length) };
        }
    });

    // A choice made with the pointer sends the keys back to the box, so the
    // words can be changed straight away. One made with the keyboard leaves
    // them on the choices, and a touch screen is left alone, where the box
    // would bring the keyboard back up over the rows.
    function chooseScope(next: SearchScope, event: MouseEvent) {
        if (scope === next) return;
        scope = next;
        restart();
        const button = event.currentTarget as HTMLElement;
        if (!touch && !button.matches(':focus-visible')) box?.focus();
    }

    function iconOf(result: SearchResult): IconName {
        if (result.kind === 'todo') return 'todos';
        return result.docType === 'journal' ? 'journals' : 'note';
    }

    // When a result is from: a note says Note; a day says how far off it
    // is, or its date once that is too far to count.
    function whenOf(result: SearchResult): string {
        if (result.docType !== 'journal') return 'Note';
        const date = journalDateOf(result.title);
        if (!date) return 'Journal';
        return (
            relativeDay(date, today) ||
            date.toLocaleDateString(undefined, {
                month: 'short',
                day: 'numeric',
                year: date.getFullYear() === today.getFullYear() ? undefined : 'numeric',
            })
        );
    }

    // The kind of each document is worth a word only where the rows mix
    // them.
    let showKind = $derived(scope === 'all' || scope === 'todos' || scope === 'tags');

    // ── The keyboard ──
    //
    // The arrow keys move through the rows and Enter opens one, so a search
    // can be finished without leaving the keyboard. Which row they are on is
    // held by its key, not its place, so rows read afresh keep it.

    let scroller = $state<HTMLDivElement | null>(null);
    let box = $state<HTMLInputElement | null>(null);
    let list = $state<HTMLUListElement | null>(null);
    // The box and the choices stay at the top while the rows scroll under
    // them, so a row brought into view has to clear them.
    let barHeight = $state(0);
    let boxFocused = $state(false);
    let selectedKey = $state<string | null>(null);
    // Whether the arrow keys have been used on these rows, which on a touch
    // screen is a keyboard attached.
    let arrowed = $state(false);

    let selectedIndex = $derived(
        Math.max(
            results.findIndex((result) => result.key === selectedKey),
            0,
        ),
    );

    // The row Enter opens, outlined while the box has the keys. On a touch
    // screen Enter is the keyboard's search key, which opens nothing, so
    // nothing is outlined there until the arrow keys are used.
    let showSelection = $derived(boxFocused && (!touch || arrowed));

    // New words or a new choice are new rows: back to the first, and to the
    // top. Left where it was, a list shorter than the last would open at its
    // end.
    function restart() {
        selectedKey = null;
        arrowed = false;
        scroller?.scrollTo({ top: 0 });
    }

    function move(delta: number) {
        const count = results.length;
        selectedKey = results[(selectedIndex + delta + count) % count].key;
        arrowed = true;
        void tick().then(() => reveal('nearest'));
    }

    function reveal(block: 'nearest' | 'center') {
        list?.children[selectedIndex]?.scrollIntoView({ block });
    }

    function handleKeydown(event: KeyboardEvent) {
        // Still choosing a word in an input method; the keys are its.
        if (event.isComposing) return;
        if (event.key === 'Escape') {
            query = '';
            restart();
            return;
        }
        if (results.length === 0) return;

        if (event.key === 'ArrowDown') {
            event.preventDefault();
            move(1);
        } else if (event.key === 'ArrowUp') {
            event.preventDefault();
            move(-1);
        } else if (event.key === 'Enter') {
            event.preventDefault();
            // The search key of a touch screen's keyboard means "done
            // typing": put the keyboard away so the rows can be seen.
            if (touch && !arrowed) {
                box?.blur();
                return;
            }
            open(results[selectedIndex]);
        }
    }

    // The row opened is the one the keys are on when the page comes back.
    function open(result: SearchResult) {
        selectedKey = result.key;
        if (result.kind === 'todo') void openDocumentAtTodo(result.docId, result.ordinal);
        else void openDocument(result.docId);
    }

    // Opening Search puts the cursor in the box. Coming back to it does too,
    // so the arrow keys carry on from the row that was opened, except on a
    // touch screen, where the keyboard would cover the rows that were left.
    afterNavigate(({ type }) => {
        if (type === 'popstate' && touch) return;
        box?.focus();
    });

    // So do Search's own keys, pressed here, where the layout has nowhere to
    // take them, with the words chosen so the next ones typed replace them.
    // Not under a dialog, which keeps the keys while it is up.
    function handleWindowKeydown(event: KeyboardEvent) {
        if (!customShortcuts.matches('search', event)) return;
        if (document.querySelector('[aria-modal="true"]')) return;
        event.preventDefault();
        box?.focus();
        box?.select();
    }

    // Back from a row this page opened, it is as it was left: the same words,
    // the same choice, and the row that was opened, scrolled to once it is
    // listed again. SvelteKit keeps this for each entry in the history, so
    // opening the page from the sidebar, a new entry, starts afresh.
    let revealing = $state(false);

    export const snapshot: Snapshot<{ query: string; scope: string; selected: string | null }> = {
        capture: () => ({ query, scope, selected: selectedKey }),
        restore: (saved) => {
            query = typeof saved.query === 'string' ? saved.query : '';
            scope = isScope(saved.scope) ? saved.scope : 'all';
            selectedKey = typeof saved.selected === 'string' ? saved.selected : null;
            revealing = selectedKey !== null;
        },
    };

    $effect(() => {
        if (!revealing || status !== 'ready') return;
        revealing = false;
        if (results.some((result) => result.key === selectedKey)) {
            void tick().then(() => reveal('center'));
        }
    });

    // Beside the results on a desktop: the chosen one, to read before it is
    // opened. There a click chooses a row, and Enter, a double click or Open
    // opens it; on a narrower screen a click opens it, as before.
    let twoPanes = $derived(viewport.desktop);
    let chosen = $derived(results.length > 0 ? results[selectedIndex] : null);
    let chosenDoc = $derived(chosen ? $documents.find((d) => d.id === chosen.docId) : undefined);

    function press(result: SearchResult) {
        if (twoPanes) {
            selectedKey = result.key;
            box?.focus();
        } else open(result);
    }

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

    // A journal by its day, as the Todos page heads one, and today's in the
    // accent colour, as everywhere a day is listed.
    function heading(result: SearchResult): string {
        if (result.docType !== 'journal') return result.title;
        const short = formatJournalTitle(result.title, today);
        if (short === 'Today' || short === 'Yesterday') return short;
        return (longJournalTitle(result.title) ?? result.title).replace(
            ` ${today.getFullYear()}`,
            '',
        );
    }

    function isToday(result: SearchResult): boolean {
        return result.docType === 'journal' && result.title === journalTitleFor(today);
    }
</script>

<!-- Some words, with what the search found marked. All on one line: a space
     between two runs would land inside a word. -->
{#snippet marked(
    runs: { text: string; match: boolean }[],
)}{#each runs as run, r (r)}{#if run.match}<mark>{run.text}</mark
            >{:else}{run.text}{/if}{/each}{/snippet}

<svelte:window onkeydown={handleWindowKeydown} />

<!-- The box: at the top of the page, or on a phone the whole of its bar,
     with Cancel beside it, as the design's phone Search has it. -->
{#snippet searchField()}
    <label class="field lg" class:phone={viewport.phone}>
        <Icon name="search" size={18} />
        <input
            bind:this={box}
            bind:value={query}
            type="search"
            placeholder={info.placeholder}
            aria-label={info.placeholder}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            enterkeyhint="search"
            oninput={restart}
            onkeydown={handleKeydown}
            onfocus={() => (boxFocused = true)}
            onblur={() => (boxFocused = false)}
        />
        {#if query}
            <button
                class="clear"
                onclick={() => {
                    query = '';
                    restart();
                    box?.focus();
                }}
                aria-label="Clear"><Icon name="x" size={16} /></button
            >
        {/if}
    </label>
{/snippet}

{#snippet phoneField()}
    {@render searchField()}
{/snippet}

{#snippet phoneCancel()}
    <button class="cancel" onclick={cancel}>Cancel</button>
{/snippet}

<WorkspaceShell title="Search" phoneLead={phoneField} phoneBar={phoneCancel}>
    {#snippet tools()}
        {#if twoPanes}<span class="hint">Titles first, then everything else</span>{/if}
    {/snippet}
    <div class="search-split" class:two={twoPanes}>
        <section class="results-pane" aria-label="Results">
            <div class="search-page" bind:this={scroller}>
                <div class="search-bar" bind:clientHeight={barHeight}>
                    {#if !viewport.phone}{@render searchField()}{/if}

                    <div class="seg scopes" role="group" aria-label="What to search">
                        {#each SCOPES as option (option.id)}
                            <button
                                class:on={scope === option.id}
                                aria-pressed={scope === option.id}
                                onclick={(e) => chooseScope(option.id, e)}
                            >
                                {option.label}
                                {#if asked && counts[option.id] !== undefined}
                                    <span class="n">{counts[option.id]}</span>
                                {/if}
                            </button>
                        {/each}
                    </div>

                    <!-- Read out as it changes, so a search says how much it found
                         to someone who cannot see the rows come and go. -->
                    <p class="summary" aria-live="polite">{summary}</p>
                </div>

                {#if status === 'idle'}
                    <p class="note">{info.hint}</p>
                {:else if status === 'failed'}
                    <p class="note error">{info.failure}</p>
                {:else if status === 'ready' && results.length === 0}
                    <p class="note">No {info.noun} matches "{query.trim()}".</p>
                {:else if results.length > 0}
                    <ul class="results" bind:this={list} style:--bar-height="{barHeight}px">
                        {#each results as result, i (result.key)}
                            <li>
                                <button
                                    class="sr"
                                    class:selected={(twoPanes || showSelection) &&
                                        i === selectedIndex}
                                    aria-current={twoPanes && i === selectedIndex
                                        ? 'true'
                                        : undefined}
                                    onclick={() => press(result)}
                                    ondblclick={() => open(result)}
                                >
                                    <span class="k" aria-hidden="true"
                                        ><Icon name={iconOf(result)} size={16} /></span
                                    >
                                    <span class="sr-main">
                                        {#if result.kind === 'todo'}
                                            <span class="t todo-text" class:done={result.checked}>
                                                {#each result.text as segment, s (s)}
                                                    {#if segment.kind === 'tag'}
                                                        <span class="tag-chip"
                                                            >{@render marked(segment.runs)}</span
                                                        >
                                                    {:else}
                                                        {@render marked(segment.runs)}
                                                    {/if}
                                                {/each}
                                            </span>
                                            <span class="s" class:today={isToday(result)}
                                                >{heading(result)}</span
                                            >
                                        {:else}
                                            <span class="t" class:today={isToday(result)}>
                                                <!-- A journal's stored title is its
                                                     date, which its day stands for,
                                                     so there is nothing to mark in
                                                     what is shown. -->
                                                {#if result.kind === 'document' && result.docType !== 'journal'}
                                                    {@render marked(result.titleParts)}
                                                {:else}
                                                    {heading(result)}
                                                {/if}
                                            </span>
                                            {#if result.kind === 'document'}
                                                {#if result.inEmail !== null}
                                                    <span class="s"
                                                        >In an attached email: {result.inEmail}</span
                                                    >
                                                {/if}
                                                {#if result.snippet.length > 0}
                                                    <span class="s snippet"
                                                        >{@render marked(result.snippet)}</span
                                                    >
                                                {/if}
                                            {:else}
                                                <span class="s tags">
                                                    {#each result.tags as tag (tag.name)}
                                                        <span class="tag-chip"
                                                            >{@render marked(tag.runs)}</span
                                                        >
                                                    {/each}
                                                </span>
                                            {/if}
                                        {/if}
                                    </span>
                                    {#if showKind || result.docType === 'journal'}
                                        <span class="when">{whenOf(result)}</span>
                                    {/if}
                                </button>
                            </li>
                        {/each}
                    </ul>
                {/if}
            </div>
            {#if twoPanes && results.length > 0}
                <div class="keys-foot">
                    <span><span class="kbd">↑</span> <span class="kbd">↓</span> move</span>
                    <span><span class="kbd">Enter</span> open</span>
                    <span><span class="kbd">Esc</span> clear</span>
                </div>
            {/if}
        </section>
        {#if twoPanes}
            <SearchPreview
                docId={chosen?.docId ?? null}
                query={scope === 'tags' ? '' : query}
                pinned={chosenDoc?.pinned ?? false}
                onOpen={() => chosen && open(chosen)}
            />
        {/if}
    </div>
</WorkspaceShell>

<style>
    .hint {
        font-size: 12.5px;
        color: var(--text-muted);
    }

    .search-split {
        flex: 1;
        min-height: 0;
        display: flex;
    }

    .results-pane {
        flex: 1;
        min-width: 0;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .two .results-pane {
        flex: none;
        width: 560px;
        border-right: 1px solid var(--border-color);
    }

    .search-page {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        padding: 0 40px 48px;
    }

    .search-page > :global(*) {
        max-width: 760px;
    }

    .two .search-page {
        padding: 0 10px 24px;
    }

    @media (max-width: 640px) {
        .search-page {
            padding: 0 16px 120px;
        }
    }

    /* Held at the top while the rows scroll under it, so what was typed is
       in sight while the arrow keys go down a long list. */
    .search-bar {
        position: sticky;
        top: 0;
        z-index: 1;
        display: flex;
        flex-direction: column;
        gap: 12px;
        padding: 18px 0 6px;
        background: var(--bg-primary);
    }

    .two .search-bar {
        padding: 18px 8px 6px;
    }

    .clear {
        display: grid;
        place-items: center;
        width: 28px;
        height: 28px;
        padding: 0;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-muted);
        cursor: pointer;
    }

    .clear:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .scopes {
        align-self: flex-start;
        max-width: 100%;
        overflow-x: auto;
        scrollbar-width: none;
    }

    .summary {
        margin: 0;
        min-height: 18px;
        font-size: 12.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .note {
        margin: 16px 2px;
        font-size: 14px;
        color: var(--text-muted);
        line-height: 1.6;
    }

    .note.error {
        color: var(--status-error);
    }

    .results {
        margin: 0;
        padding: 0;
        list-style: none;
        display: flex;
        flex-direction: column;
        gap: 1px;
    }

    .results > li {
        /* A row brought into view by the keys clears the bar held over them. */
        scroll-margin-top: calc(var(--bar-height) + 8px);
    }

    .sr {
        display: flex;
        align-items: flex-start;
        gap: 12px;
        width: 100%;
        padding: 10px 12px;
        border: none;
        border-radius: 10px;
        background: none;
        color: var(--text-primary);
        text-align: left;
        cursor: pointer;
        font: inherit;
    }

    .sr:hover {
        background: var(--bg-hover);
    }

    .sr.selected {
        background: var(--accent-bg);
        box-shadow: inset 0 0 0 1px var(--accent-color);
    }

    .k {
        width: 28px;
        height: 28px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        margin-top: 1px;
        border-radius: var(--radius-md);
        background: var(--code-bg);
        box-shadow: inset 0 0 0 1px var(--border-color);
        color: var(--text-secondary);
    }

    .sr.selected .k {
        background: var(--info-bg);
        color: var(--info-text);
        box-shadow: none;
    }

    .sr-main {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
    }

    .t {
        font-size: 14px;
        font-weight: 550;
        line-height: 20px;
        overflow-wrap: anywhere;
    }

    .t.today,
    .s.today {
        color: var(--info-text);
    }

    .todo-text.done {
        color: var(--text-muted);
        text-decoration: line-through;
    }

    .s {
        margin-top: 1px;
        font-size: 13px;
        line-height: 18px;
        color: var(--text-muted);
    }

    .snippet {
        display: -webkit-box;
        -webkit-line-clamp: 2;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        overflow: hidden;
    }

    .two .snippet {
        -webkit-line-clamp: 1;
        line-clamp: 1;
    }

    .tags {
        display: flex;
        flex-wrap: wrap;
        gap: 4px;
        margin-top: 4px;
    }

    .when {
        flex-shrink: 0;
        margin-top: 2px;
        padding-left: 8px;
        font-size: 12px;
        color: var(--text-muted);
        white-space: nowrap;
    }

    .keys-foot {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 14px;
        height: 40px;
        padding: 0 20px;
        border-top: 1px solid var(--border-color);
        font-size: 12px;
        color: var(--text-muted);
    }

    .tag-chip {
        background-color: var(--code-bg);
        color: var(--text-secondary);
        padding: 1px 8px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--border-color);
        font-size: 12.5px;
        font-weight: 500;
        white-space: nowrap;
    }

    /* A hovered row is the chip's own grey, which would leave only its
       outline. */
    .sr:hover .tag-chip,
    .sr.selected .tag-chip {
        background-color: var(--bg-primary);
    }

    .todo-text.done .tag-chip {
        color: var(--text-muted);
    }

    /* What the search found, in the Todos page's highlight, and in the
       colour of the words around it. No padding, which would nudge the
       letters sideways as marks come and go with each key pressed. */
    mark {
        background: var(--warn-bg);
        color: inherit;
        border-radius: 2px;
    }

    /* Sized for a finger: a pill is about 26px high, and what a tap can land
       on reaches 44px into the gaps around it, without the pill looking any
       bigger. The box's text is 16px, below which iOS zooms the page in on
       a field as it is tapped. */
    @media (pointer: coarse) {
        .scopes button {
            height: 34px;
        }

        .field input {
            font-size: 16px;
        }
    }

    @media (max-width: 640px) {
        .search-bar {
            padding-top: 12px;
        }
    }

    /* ── A phone ── */
    .field.phone {
        flex: 1;
        min-width: 0;
        height: 44px;
        margin-left: 8px;
    }

    .cancel {
        flex-shrink: 0;
        height: 44px;
        padding: 0 6px 0 10px;
        border: none;
        background: none;
        color: var(--info-text);
        font-size: 15px;
        font-weight: 550;
        -webkit-tap-highlight-color: transparent;
    }

    /* The choices as chips, scrolling sideways. */
    @media (max-width: 699px) {
        .scopes {
            align-self: stretch;
            gap: 8px;
            padding: 0;
            background: none;
            box-shadow: none;
        }

        .scopes button {
            flex: none;
            height: 34px;
            padding: 0 14px;
            border-radius: 999px;
            background: var(--code-bg);
            box-shadow: inset 0 0 0 1px var(--border-color);
            font-size: 14px;
        }

        .scopes button.on {
            background: var(--btn-primary-bg);
            color: var(--on-accent);
            box-shadow: none;
        }

        .scopes button.on .n {
            color: inherit;
            opacity: 0.75;
        }

        .search-page {
            padding: 0 0 120px;
        }

        .search-bar {
            padding: 8px 16px 0;
        }

        .results {
            gap: 0;
        }

        .sr {
            padding: 12px 20px;
            border-radius: 0;
        }

        .results > li + li .sr {
            box-shadow: 0 -1px 0 var(--border-color);
        }

        .t {
            font-size: 15.5px;
            font-weight: 600;
        }

        .s {
            font-size: 14px;
            line-height: 20px;
        }

        .k {
            width: 32px;
            height: 32px;
        }
    }
</style>
