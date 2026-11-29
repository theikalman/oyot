<script lang="ts">
    import { resolve } from '$app/paths';
    import { modIsCommand } from '$lib/keyboard/keys';
    import { SYNC_TONE_COLORS, syncBadge, type BadgeInputs } from '$lib/sync/syncBadge';
    import { isMobile } from '$lib/utils/platform';
    import {
        AROUND_WORDS,
        DIVIDER,
        INSERT_COMMANDS,
        LINE_STARTS,
        SYMBOLS,
    } from '$lib/help/shortcuts';
    import { SHORTCUT_GROUPS, type Shortcut } from '$lib/keyboard/shortcuts';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import CalendarLegend from '$lib/help/CalendarLegend.svelte';
    import Keys from '$lib/help/Keys.svelte';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import { sectionAt } from '$lib/editor/outline';
    import { searchTerms } from '$lib/todos/todoSearch';

    // How to use Oyot, in one page: what its colours mean, every keyboard
    // shortcut, and what is worth knowing before it has to be found out.
    //
    // Whatever the app itself decides, the page asks the app rather than
    // repeating it: the calendar's days are drawn by the calendar's own
    // component, the sync states are named by the rule that names them on
    // the badge, and the keys are written by the function the tooltips use.
    // The shortcut list is held to the editor's bindings by its tests.

    // Whether Mod is Command here, as it is on Apple devices. Asked once, so
    // every key on the page is written for the keyboard in front of the user.
    const command = modIsCommand();

    // The keys that do each shortcut now, which the user may have changed,
    // and may have left some shortcuts without.
    let helpKeys = $derived(customShortcuts.keysFor('help'));
    let editKeys = $derived(customShortcuts.keysFor('edit'));
    let todayKeys = $derived(customShortcuts.keysFor('today'));
    let searchKeys = $derived(customShortcuts.keysFor('search'));
    let previousDayKeys = $derived(customShortcuts.keysFor('previousDay'));
    let nextDayKeys = $derived(customShortcuts.keysFor('nextDay'));
    let sidebarKeys = $derived(customShortcuts.keysFor('sidebar'));

    // Each state the sync badge can be in, named the way the badge names it.
    const SYNC_STATES: { inputs: BadgeInputs; meaning: string }[] = [
        {
            inputs: { peers: 1, phase: 'synced', reachable: true },
            meaning: 'Connected to your other devices, and they all have everything.',
        },
        {
            inputs: { peers: 1, phase: 'transferring', reachable: true },
            meaning: 'Connected, and changes are still on their way between devices.',
        },
        {
            inputs: { peers: 1, phase: 'error', reachable: true },
            meaning: 'Connected, but something went wrong. Oyot keeps trying.',
        },
        {
            inputs: { peers: 0, phase: 'idle', reachable: true },
            meaning: 'Oyot is looking, but none of your paired devices is in reach right now.',
        },
        {
            inputs: { peers: 0, phase: 'idle', reachable: false },
            meaning:
                'This device has no way to look for your other devices right now, for example because it is not on a network.',
        },
    ];

    const syncStates = SYNC_STATES.map(({ inputs, meaning }) => ({
        ...syncBadge(inputs),
        meaning,
    }));

    const SECTIONS = [
        { id: 'basics', title: 'The basics' },
        { id: 'colors', title: 'What the colors mean' },
        { id: 'gestures', title: 'Gestures' },
        { id: 'shortcuts', title: 'Keyboard shortcuts' },
        { id: 'writing', title: 'Writing' },
        { id: 'finding', title: 'Finding things' },
        { id: 'data', title: 'Devices and data' },
        { id: 'tips', title: 'Good to know' },
    ];

    let switcherKeys = $derived(customShortcuts.keysFor('switcher'));

    // ── The section being read ──
    // Marked in the contents beside the page as it scrolls.
    let scroller = $state<HTMLDivElement | null>(null);
    let article = $state<HTMLDivElement | null>(null);
    let current = $state(0);

    $effect(() => {
        const box = scroller;
        if (!box) return;
        let frame = 0;
        const update = () => {
            frame = 0;
            const origin = box.getBoundingClientRect().top - box.scrollTop;
            const tops = SECTIONS.map((section) => {
                const el = document.getElementById(section.id);
                return el && el.offsetParent !== null
                    ? el.getBoundingClientRect().top - origin
                    : Number.POSITIVE_INFINITY;
            });
            const end = box.scrollTop + box.clientHeight >= box.scrollHeight - 4;
            current = end ? SECTIONS.length - 1 : sectionAt(tops, box.scrollTop, 80);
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

    // ── Search help ──
    // What is typed narrows the page to the paragraphs, points and rows
    // that have every word, and the sections with none of them go. The words
    // are marked where the browser can mark text without changing the page.
    let find = $state('');
    let found = $state(0);
    let hiddenSections = $state(new Set<string>());

    const UNITS = 'p:not(.lead):not(.found), li, dl > div, tbody tr, .hcard, .state';

    $effect(() => {
        const root = article;
        const terms = searchTerms(find);
        if (!root) return;
        const units = [...root.querySelectorAll<HTMLElement>(UNITS)];
        const highlights = (globalThis as { CSS?: { highlights?: Map<string, unknown> } }).CSS
            ?.highlights;
        const ranges: Range[] = [];
        let count = 0;
        // eslint-disable-next-line svelte/prefer-svelte-reactivity -- built here, then assigned whole
        const gone = new Set<string>();

        for (const unit of units) unit.hidden = false;
        for (const section of root.querySelectorAll('section')) section.hidden = false;

        if (terms.length > 0) {
            for (const unit of units) {
                // A unit inside another is decided by the outer one.
                if (unit.parentElement?.closest(UNITS) && root.contains(unit.parentElement))
                    continue;
                const text = unit.textContent?.toLocaleLowerCase() ?? '';
                const hit = terms.every((term) => text.includes(term));
                unit.hidden = !hit;
                if (hit) count++;
            }
            for (const section of root.querySelectorAll('section')) {
                const any = [...section.querySelectorAll<HTMLElement>(UNITS)].some(
                    (unit) => !unit.hidden,
                );
                section.hidden = !any;
                if (!any) gone.add(section.id);
            }
            if (highlights) {
                const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
                for (let node = walker.nextNode(); node; node = walker.nextNode()) {
                    const lower = node.textContent?.toLocaleLowerCase() ?? '';
                    for (const term of terms) {
                        for (
                            let at = lower.indexOf(term);
                            at >= 0;
                            at = lower.indexOf(term, at + 1)
                        ) {
                            const range = new Range();
                            range.setStart(node, at);
                            range.setEnd(node, at + term.length);
                            ranges.push(range);
                        }
                    }
                }
            }
        }
        found = count;
        hiddenSections = gone;
        if (highlights) {
            const Highlight = (
                globalThis as unknown as { Highlight?: new (...r: Range[]) => unknown }
            ).Highlight;
            if (Highlight && ranges.length > 0)
                highlights.set('help-find', new Highlight(...ranges));
            else highlights.delete('help-find');
        }
    });
</script>

<!-- A shortcut's keys as they are now: one the user changed has theirs. -->
{#snippet keysOf(shortcut: Shortcut)}
    {@const keys = shortcut.id ? customShortcuts.keysFor(shortcut.id) : shortcut.keys}
    {#if keys.length > 0}
        <Keys {keys} {command} />
    {:else}
        <span class="no-keys">No shortcut</span>
    {/if}
{/snippet}

<WorkspaceShell title="Help">
    {#snippet tools()}
        <label class="field find">
            <Icon name="search" size={16} />
            <input
                type="search"
                placeholder="Search help"
                bind:value={find}
                aria-label="Search help"
                onkeydown={(e) => e.key === 'Escape' && (find = '')}
            />
        </label>
    {/snippet}
    <div class="help" bind:this={scroller}>
        <nav class="toc" aria-label="On this page">
            <div class="set-h">On this page</div>
            {#each SECTIONS as section, i (section.id)}
                <a
                    href="#{section.id}"
                    class:on={i === current}
                    class:gone={hiddenSections.has(section.id)}
                    aria-current={i === current ? 'location' : undefined}>{section.title}</a
                >
            {/each}
        </nav>
        <div class="help-body" bind:this={article}>
            <h1 class="title">How Oyot works</h1>
            {#if find.trim()}
                <p class="found" aria-live="polite">
                    {found === 0
                        ? `Nothing here mentions "${find.trim()}".`
                        : `${found} ${found === 1 ? 'place mentions' : 'places mention'} "${find.trim()}".`}
                </p>
            {/if}
            <p class="lead">
                What Oyot's colors mean, how to move around with a pointer or a finger, and every
                keyboard shortcut it has.
                {#if helpKeys.length > 0}
                    Press <Keys keys={helpKeys} {command} /> from anywhere to come back here.
                {/if}
            </p>

            <section id="basics" aria-labelledby="basics-title">
                <h2 id="basics-title">The basics</h2>
                <div class="basics">
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="today" size={18} /></span>
                        <div class="lbl">Today's journal is waiting</div>
                        <p>
                            Oyot opens on today's journal, so there is nowhere to file anything
                            before you start. Every day has its own journal, named for its date.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="notes" size={18} /></span>
                        <div class="lbl">Notes are for everything else</div>
                        <p>
                            Start one with the pen at the top of the sidebar, the + beside Pinned
                            for one that starts pinned, New note on the Notes page, or New note in
                            the quick switcher. A note you have just made opens ready to write in.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="read" size={18} /></span>
                        <div class="lbl">Everything opens for reading</div>
                        <p>
                            A stray tap cannot change a note you are only reading. To write, press
                            Edit on the Read and Edit switch at the top right{#if editKeys.length > 0},
                                or <Keys keys={editKeys} {command} />. Read, or the same keys,{:else}.
                                Read{/if} goes back to reading. Tasks can still be ticked off while you
                            read. On a phone, swipe a journal sideways for the day before or after.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="grid" size={18} /></span>
                        <div class="lbl">Diagrams draw themselves</div>
                        <p>
                            A code block whose language is
                            <code>mermaid</code> (type <code>```mermaid</code> and press Enter to start
                            one) shows as its diagram while you read. Press Edit to change its code. A
                            code block's language shows in its top right corner.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="open" size={18} /></span>
                        <div class="lbl">HTML can be seen as a page</div>
                        <p>
                            While you read, a code block whose language is <code>html</code> has Show
                            page and Show code above it, and Full size. A whole page, one that starts
                            with a doctype, shows as the page to begin with. Nothing in it runs, nothing
                            is loaded from the web, and links out of it do not open.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="enter" size={18} /></span>
                        <div class="lbl">Emails can go in a note</div>
                        <p>
                            Type <code>/email</code> and choose Email to pick a <code>.eml</code> file,
                            or paste or drop one onto the note. It sits on the line with its subject.
                            Click it to read the email over the note, and save the files it carries; Close,
                            Escape or Back returns to the note. Pictures from the web are not loaded,
                            and nothing in the email runs. Search finds a note by what its emails say.
                        </p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="check" size={18} /></span>
                        <div class="lbl">There is nothing to save</div>
                        <p>What you write is saved as you type.</p>
                    </div>
                    <div class="hcard">
                        <span class="icon-tile accent"><Icon name="pin" size={18} /></span>
                        <div class="lbl">Your notes stay yours</div>
                        <p>
                            They are kept on this device and on the devices you pair it with. There
                            is no account, and no server in between.
                        </p>
                    </div>
                </div>
            </section>

            <section id="colors" aria-labelledby="colors-title">
                <h2 id="colors-title">What the colors mean</h2>

                <h3>The calendar</h3>
                <p>
                    The calendar at the top of the sidebar shows a month at a time. Each day tells
                    you what its journal holds:
                </p>
                <CalendarLegend />
                <ul class="points">
                    <li>
                        Hold the pointer over a day to see what it holds: its first open todos, how
                        many are open, and its tags. Screen readers read out each day's date and
                        what its dot means.
                    </li>
                    <li>
                        Click any day to open its journal, which starts one if there is none yet.
                    </li>
                    <li>
                        The arrows move a month at a time. Today, above the calendar, opens today's
                        journal.
                    </li>
                    {#if todayKeys.length > 0 && previousDayKeys.length > 0 && nextDayKeys.length > 0}
                        <li>
                            From anywhere, <Keys keys={todayKeys} {command} /> opens today's journal,
                            and <Keys keys={previousDayKeys} {command} /> and
                            <Keys keys={nextDayKeys} {command} /> the day before and the day after the
                            journal that is open, or today. A day with no journal gets one, as clicking
                            it does.
                        </li>
                    {/if}
                    <li>
                        Opening a journal any other way, from Search or the Journals page, moves the
                        calendar to its month.
                    </li>
                </ul>

                <h3>The sync indicator</h3>
                <p>
                    At the top right, a dot and a word say how this device is getting on with your
                    others. Click it to open the sync settings.
                </p>
                <ul class="states">
                    {#each syncStates as state (state.label)}
                        <li class="state">
                            <span class="state-badge">
                                <span
                                    class="status-dot"
                                    style="background-color: {SYNC_TONE_COLORS[state.tone]}"
                                ></span>
                                {state.label}
                            </span>
                            <span class="state-meaning">{state.meaning}</span>
                        </li>
                    {/each}
                </ul>

                <h3>Your devices</h3>
                <p>
                    Under Connected Devices in the sidebar, each device you have paired has a dot:
                    <span class="inline-dot online" aria-hidden="true"></span> green while it is
                    connected, and <span class="inline-dot" aria-hidden="true"></span> grey while it is
                    not. The words beside it say more, such as Syncing… or Offline. Its ⋮ menu has Reconnect,
                    to try reaching it straight away.
                </p>

                <h3>Links and tags</h3>
                <p>
                    In a note, a link to another note is a blue chip, such as
                    <span class="chip link">Reading list</span>. Click it to go there. If the note
                    it points to has been deleted, the chip turns grey and is crossed out:
                    <span class="chip link missing">Old plans</span>. A tag is a rounded grey chip,
                    such as <span class="chip tag">#home</span>.
                </p>
            </section>

            <section id="gestures" aria-labelledby="gestures-title">
                <h2 id="gestures-title">Gestures</h2>
                <p>
                    Everything has a pointer form and a touch form that end in the same place, and
                    every gesture has a button that does the same.
                </p>
                <table class="gestures">
                    <thead>
                        <tr>
                            <th scope="col">What you do</th>
                            <th scope="col">Pointer and keys</th>
                            <th scope="col">Touch, phone and tablet</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr>
                            <th scope="row">Move between days</th>
                            <td>
                                {#if previousDayKeys.length > 0 && nextDayKeys.length > 0}<Keys
                                        keys={previousDayKeys}
                                        {command}
                                    /> and <Keys keys={nextDayKeys} {command} />, or the{:else}The{/if}
                                arrows beside the date
                            </td>
                            <td>Swipe left or right on the journal</td>
                        </tr>
                        <tr>
                            <th scope="row">Pick a day</th>
                            <td>
                                Click the sidebar's calendar. Hold the pointer on a day to see what
                                it holds first
                            </td>
                            <td>Tap the date, or pull the week strip down for the whole month</td>
                        </tr>
                        <tr>
                            <th scope="row">Travel through time</th>
                            <td>
                                Journals has List, Month and Year; click a week in the year strip to
                                jump to it, or hold Ctrl and scroll to step between them
                            </td>
                            <td
                                >Pinch in on Journals for the year, spread your fingers for a month</td
                            >
                        </tr>
                        <tr>
                            <th scope="row">Go anywhere</th>
                            <td>
                                The sidebar{#if switcherKeys.length > 0}, or the quick switcher on <Keys
                                        keys={switcherKeys}
                                        {command}
                                    />{/if}. Type <code>&gt;</code> in it for commands
                            </td>
                            <td>
                                The tab bar for Today, Notes, Todos and Search; the drawer, from the
                                menu button or a swipe in from the left edge, for the rest
                            </td>
                        </tr>
                        <tr>
                            <th scope="row">Write, then read</th>
                            <td>
                                The Read and Edit switch{#if editKeys.length > 0}, or <Keys
                                        keys={editKeys}
                                        {command}
                                    />{/if}
                            </td>
                            <td>Tap Edit to write, Done to read again</td>
                        </tr>
                        <tr>
                            <th scope="row">Format and insert</th>
                            <td>
                                The toolbar at the foot of the page, <code>/</code> for the insert menu,
                                and Markdown as you type
                            </td>
                            <td
                                >The toolbar above the keyboard, and <code>/</code> for the insert menu</td
                            >
                        </tr>
                        <tr>
                            <th scope="row">Tick a todo</th>
                            <td>Click its box, while reading or writing, or on the Todos page</td>
                            <td>Tap its box, or swipe right on it on Todos</td>
                        </tr>
                        <tr>
                            <th scope="row">Act on a note or a row</th>
                            <td>Hover for its buttons, or right-click it for its menu</td>
                            <td>Swipe a note left for Pin and Delete; hold it for every action</td>
                        </tr>
                        <tr>
                            <th scope="row">Check devices now</th>
                            <td>Check now, on Devices &amp; sync</td>
                            <td>Pull down on Devices &amp; sync</td>
                        </tr>
                        <tr>
                            <th scope="row">Close a dialog or a sheet</th>
                            <td><Keys keys={['Escape']} {command} />, or click outside it</td>
                            <td>Swipe the sheet down, or tap outside it</td>
                        </tr>
                        <tr>
                            <th scope="row">Go back</th>
                            <td>
                                Back to Oyot, or <Keys keys={['Escape']} {command} />, leaves
                                Settings
                            </td>
                            <td>The system's back gesture or button</td>
                        </tr>
                    </tbody>
                </table>
            </section>

            <section id="shortcuts" aria-labelledby="shortcuts-title">
                <h2 id="shortcuts-title">Keyboard shortcuts</h2>
                <p>
                    The keys are shown the way this device's keyboard labels them{#if command}: ⌘ is
                        Command, ⌃ is Control, ⌥ is Option, and ⇧ is Shift{/if}.
                    {#if isMobile}On a phone or tablet, they need a keyboard attached.{/if}
                    Most of them can be given other keys in
                    <a href={resolve('/settings/shortcuts')}>Settings, under Keyboard shortcuts</a>.
                </p>

                <div class="groups">
                    {#each SHORTCUT_GROUPS as group (group.id)}
                        <div class="group">
                            <h3>{group.title}</h3>
                            <p class="where">{group.where}</p>
                            <table class="shortcut-table">
                                <tbody>
                                    {#each group.shortcuts as shortcut (shortcut.action)}
                                        <tr>
                                            <td class="action">{shortcut.action}</td>
                                            <td class="shortcut-keys">
                                                {@render keysOf(shortcut)}
                                            </td>
                                        </tr>
                                    {/each}
                                </tbody>
                            </table>
                        </div>
                    {/each}
                </div>

                <h3>Shortcuts you type</h3>
                <p>
                    While editing, some things you type turn into formatting as you go. If one
                    catches you out, press <Keys keys={['Backspace']} {command} /> straight after to undo
                    it.
                </p>

                <div class="typed">
                    <div class="typed-group">
                        <p class="where">At the start of a line, then a space</p>
                        <table class="shortcut-table">
                            <tbody>
                                {#each LINE_STARTS as item (item.typed)}
                                    <tr>
                                        <td class="typed-text"><code>{item.typed}</code></td>
                                        <td class="action">{item.becomes}</td>
                                    </tr>
                                {/each}
                                <tr>
                                    <td class="typed-text"><code>{DIVIDER.typed}</code></td>
                                    <td class="action">{DIVIDER.becomes}, no space needed</td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                    <div class="typed-group">
                        <p class="where">Around a few words</p>
                        <table class="shortcut-table">
                            <tbody>
                                {#each AROUND_WORDS as item (item.typed)}
                                    <tr>
                                        <td class="typed-text"><code>{item.typed}</code></td>
                                        <td class="action">{item.becomes}</td>
                                    </tr>
                                {/each}
                            </tbody>
                        </table>

                        <p class="where">Symbols</p>
                        <table class="shortcut-table">
                            <tbody>
                                {#each SYMBOLS as item (item.typed)}
                                    <tr>
                                        <td class="typed-text"><code>{item.typed}</code></td>
                                        <td class="action symbol">{item.becomes}</td>
                                    </tr>
                                {/each}
                            </tbody>
                        </table>
                        <p class="aside">
                            Straight quotes turn into curly ones, and two hyphens into a long dash.
                        </p>
                    </div>
                </div>
            </section>

            <section id="writing" aria-labelledby="writing-title">
                <h2 id="writing-title">Writing</h2>

                <h3>The insert menu</h3>
                <p>
                    While editing, type <Keys keys={['/']} {command} /> at the start of a line or after
                    a space, and pick what to insert:
                </p>
                <dl class="commands">
                    {#each INSERT_COMMANDS as item (item.id)}
                        <div class="command">
                            <dt>{item.label}</dt>
                            <dd>{item.does}</dd>
                        </div>
                    {/each}
                </dl>

                <ul class="points">
                    <li>
                        <strong>Images.</strong> Paste one, drag one in, or use Insert image on the toolbar.
                        PNG, JPEG, GIF and WebP work, up to 10 MB each. While editing, click an image
                        to resize it by its handles, and use the bar over it to put it on the left, in
                        the centre or on the right of its line, to give it alt text, or to see it full
                        size. Click an image you are reading, or one already selected, to see it full
                        size too. Images go to your other devices along with the note.
                    </li>
                    <li>
                        <strong>Indenting.</strong> Press <Keys keys={['Tab']} {command} /> at the start
                        of a paragraph or heading to move it in a step, and
                        <Keys keys={['Shift-Tab']} {command} /> to move it back, or use Increase indent
                        and Decrease indent on the toolbar. In a bulleted, numbered or task list, the
                        same keys and buttons move the item in under the one above, and back out. In the
                        first item, which has none above it, they move the whole list.
                    </li>
                    <li>
                        <strong>Links between notes.</strong> A note that other notes link to lists them
                        under Linked from, at the bottom of the page.
                    </li>
                    <li>
                        <strong>Tags.</strong> Every tag is on the Tags page, with everything that carries
                        it. Renaming a tag there renames it in every note that has it.
                    </li>
                    <li>
                        <strong>Tasks.</strong> Every task still to do, in every note and journal, is
                        on the Todos page. Click one to open its note right at it, lit up for a moment
                        so it is easy to find.
                    </li>
                </ul>
            </section>

            <section id="finding" aria-labelledby="finding-title">
                <h2 id="finding-title">Finding things</h2>
                <ul class="points">
                    <li>
                        <strong>Quick switcher.</strong> The box at the top of the sidebar, or its keys
                        from anywhere, jumps to a note, a journal, a tag or a page as you type its name,
                        and can make a note of the words or search everything for them.
                    </li>
                    <li>
                        <strong>Search.</strong> The Search page, the last tab on a phone{#if searchKeys.length > 0}
                            or <Keys keys={searchKeys} {command} /> from anywhere{/if}, finds the
                        notes and journals with every word you type, in the title or anywhere in the
                        text, best matches first. Choose Notes or Journals to look in one kind
                        alone, Todos to find a task by its words, done or not, or Tags to find what
                        carries a tag. Click what it finds to open it, or use the arrow keys and
                        Enter. Back from there, the search is as you left it.
                    </li>
                    <li>
                        <strong>Pinned notes.</strong> The sidebar lists only the notes you pin. Pin one
                        with the pin beside its title, or from the Notes page. A note started with the
                        + beside Pinned notes is pinned from the start. New pins go to the top of the
                        list. Drag one to put it somewhere else, or on a touch screen hold it a moment
                        first and then drag. Move up and Move down in a note's menu do the same a place
                        at a time, and the order follows you to your other devices.
                    </li>
                    <li>
                        <strong>The places.</strong> At the top of the sidebar, Today opens today's journal,
                        and Journals, Notes, Todos and Tags each list one kind of thing, with how many
                        beside it. Beside Todos, that is the tasks still to do. On a phone, Today, Notes,
                        Todos and Search are tabs at the foot of the screen, and the rest of the sidebar
                        opens with the menu button or a swipe in from the left edge.
                    </li>
                    <li>
                        <strong>Notes</strong> lists every note by name, or by date created or last edited
                        if you would rather, and remembers which you picked. Its filter finds a note by
                        title or by tag; start with # to look at tags alone, so #home finds the notes
                        tagged home and not one called Homework.
                    </li>
                    <li>
                        <strong>Journals</strong> lists every day you have a journal for, newest first,
                        and can hide the days with nothing written.
                    </li>
                    <li>
                        <strong>Todos</strong> lists every task still to do, and can show the
                        finished ones too. Its search finds the tasks with every word you type in
                        them, in any order, and marks the words it found. <strong>Tags</strong> lists
                        every tag.
                    </li>
                    <li>
                        <strong>From the keyboard.</strong> Each of those pages, and Settings, has
                        keys that open it from anywhere, listed under
                        <a href="#shortcuts">Keyboard shortcuts</a>. On the Search page, its keys
                        put the cursor back in the box.
                    </li>
                </ul>
            </section>

            <section id="data" aria-labelledby="data-title">
                <h2 id="data-title">Your devices and your data</h2>
                <ul class="points">
                    <li>
                        <strong>Syncing.</strong> Pair your devices in Settings, under Sync. On the same
                        network they find each other by themselves. A device somewhere else can be reached
                        at an address you give it, such as one from a VPN you already use. Notes go straight
                        from one device to the other, never through a server.
                    </li>
                    <li>
                        <strong>iPhone and iPad.</strong> They cannot find devices on their own network
                        yet, but they sync with any device you give them an address for.
                    </li>
                    <li>
                        <strong>In the background.</strong> On a computer, closing the window leaves Oyot
                        running in the tray, or the menu bar on a Mac, still syncing. A phone reaches
                        out every so often, when it is allowed to, to a device that is awake. Settings,
                        under Sync, says when that last happened.
                    </li>
                    <li>
                        <strong>Backups.</strong> Settings, under Backup, saves your whole library, images
                        included, to a file, or on a computer to Google Drive once you link an account.
                        Importing a backup merges it into what is already here and never removes a note.
                        On a computer, backups can also run by themselves, daily or weekly, while Oyot
                        is running.
                    </li>
                    <li>
                        <strong>Export.</strong> Settings, under Data, saves every note as a Markdown
                        file, with its images, in one zip.
                    </li>
                    <li>
                        <strong>AI assistants.</strong> On a computer, Settings, under AI assistants,
                        lets an assistant such as Claude Desktop or Claude Code use your notes, through
                        Oyot itself. Off is the default. Read only lets it search and read your notes,
                        journals, todos and images. Read and write also lets it create notes, change them,
                        add to them and tick tasks, the way your own typing would, on every device. It
                        can save an HTML page it made as a note that shows the page, or as one you can
                        edit. It can never delete a note. It reaches Oyot only from this computer, and
                        starts Oyot in the tray if it is not running.
                    </li>
                    <li>
                        <strong>Import.</strong> The Notes page, or Settings under Data, makes a note
                        of each Markdown or HTML file you pick. Its title comes from the file's front
                        matter or page title, a heading at the top, or the file's name, and in Markdown
                        a #word becomes a tag. Links between files imported together become links between
                        their notes. An HTML page comes in as what it says rather than how it looked:
                        its words, lists, tables, links and the pictures inside the file.
                    </li>
                </ul>
            </section>

            <section id="tips" aria-labelledby="tips-title">
                <h2 id="tips-title">Good to know</h2>
                <ul class="points">
                    <li>
                        <strong>Dark mode.</strong> Settings, under Appearance, switches between light
                        and dark.
                    </li>
                    <li>
                        <strong>More room to write.</strong> The « before the page's title hides the
                        sidebar, and the » in its place brings it back{#if sidebarKeys.length > 0},
                            as
                            <Keys keys={sidebarKeys} {command} /> does{/if}. It stays that way from
                        page to page. On a small screen the sidebar opens over the page, below its
                        title, and gets out of the way by itself once you pick something.
                    </li>
                    <li>
                        <strong>Long titles.</strong> On a phone or a tablet, a title too long for the
                        top of the page is cut short. Tap it to read all of it, and tap it again, or anywhere
                        else, to cut it short again.
                    </li>
                    <li>
                        <strong>Days with nothing in them.</strong> Clicking a day in the calendar starts
                        a journal for it even if you write nothing. The Journals page can hide those days.
                    </li>
                    <li>
                        <strong>Renaming, pinning and deleting.</strong> A note's ⋮ menu does all three.
                        Deleting cannot be undone, and deletes the note on your paired devices too.
                    </li>
                    <li>
                        <strong>What's new.</strong> The version number at the bottom of the sidebar opens
                        the changes in each release.
                    </li>
                </ul>
            </section>
        </div>
    </div>
</WorkspaceShell>

<style>
    /* The contents beside the page from a desktop's width, above it on a
       narrower screen. */
    .help {
        flex: 1;
        overflow-y: auto;
        display: flex;
        align-items: flex-start;
        gap: 8px;
        padding: 0 40px 64px 20px;
    }

    .find {
        width: 260px;
        height: 32px;
    }

    .help-body {
        flex: 1;
        min-width: 0;
        max-width: 840px;
        padding: 32px 24px 0;
        color: var(--text-primary);
        font-size: 14px;
        line-height: 1.6;
    }

    .title {
        margin: 0;
        font-size: 30px;
        line-height: 36px;
        font-weight: 650;
        letter-spacing: -0.024em;
    }

    .lead {
        margin: 8px 0 12px;
        max-width: 620px;
        font-size: 15px;
        line-height: 24px;
        color: var(--text-secondary);
    }

    .found {
        margin: 10px 0 0;
        font-size: 13px;
        color: var(--text-muted);
    }

    .toc {
        position: sticky;
        top: 0;
        width: 236px;
        flex-shrink: 0;
        display: flex;
        flex-direction: column;
        gap: 1px;
        padding-top: 32px;
    }

    .toc .set-h {
        margin-left: 12px;
    }

    .toc a {
        position: relative;
        display: flex;
        align-items: center;
        height: 32px;
        padding: 0 12px;
        border-radius: var(--radius-md);
        color: var(--text-secondary);
        font-size: 13.5px;
        text-decoration: none;
    }

    .toc a:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .toc a.on {
        background: var(--bg-hover);
        color: var(--text-primary);
        font-weight: 550;
    }

    .toc a.on::before {
        content: '';
        position: absolute;
        left: 0;
        top: 8px;
        bottom: 8px;
        width: 2px;
        border-radius: 2px;
        background: var(--accent-color);
    }

    .toc a.gone {
        display: none;
    }

    @media (max-width: 1199px) {
        .help {
            flex-direction: column;
            padding: 0 24px 64px;
        }

        .toc {
            position: static;
            width: auto;
            flex-direction: row;
            flex-wrap: wrap;
            gap: 6px;
            padding: 24px 0 0;
        }

        .toc .set-h {
            display: none;
        }

        .toc a {
            height: auto;
            padding: 4px 10px;
            border: 1px solid var(--border-light);
            border-radius: 14px;
            font-size: 13px;
        }

        .toc a.on::before {
            display: none;
        }

        .help-body {
            width: 100%;
            padding: 24px 0 0;
        }
    }

    @media (max-width: 699px) {
        .help {
            padding: 0 16px 120px;
        }

        .find {
            width: 160px;
        }
    }

    /* ── The basics, as cards ── */
    .basics {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
        gap: 12px;
    }

    .hcard {
        padding: 18px;
        border-radius: 14px;
        background: var(--bg-raised);
        box-shadow: 0 0 0 1px var(--border-color);
    }

    .hcard .lbl {
        margin-top: 12px;
        font-size: 14.5px;
    }

    .hcard p {
        margin: 4px 0 0;
        font-size: 13.5px;
        line-height: 20px;
        color: var(--text-secondary);
    }

    /* ── Gestures ── */
    .gestures {
        width: 100%;
        border-collapse: separate;
        border-spacing: 0;
        border-radius: var(--radius-lg);
        background: var(--bg-raised);
        box-shadow: 0 0 0 1px var(--border-color);
        overflow: hidden;
        font-size: 13.5px;
        line-height: 20px;
    }

    .gestures th,
    .gestures td {
        padding: 12px 16px;
        text-align: left;
        vertical-align: top;
        border-top: 1px solid var(--border-color);
    }

    .gestures thead th {
        border-top: none;
        background: var(--code-bg);
        font-size: 12.5px;
        font-weight: 600;
        color: var(--text-muted);
    }

    .gestures tbody th {
        width: 26%;
        font-weight: 550;
    }

    .gestures td {
        color: var(--text-secondary);
    }

    /* Words found by Search help, where the browser can mark them. */
    :global(::highlight(help-find)) {
        background: var(--warn-bg);
        color: var(--text-primary);
    }

    section {
        padding-top: 16px;
        scroll-margin-top: 8px;
    }

    h2 {
        margin: 16px 0 8px;
        padding-bottom: 6px;
        border-bottom: 1px solid var(--border-color);
        font-size: 18px;
        font-weight: 600;
    }

    h3 {
        margin: 20px 0 6px;
        font-size: 15px;
        font-weight: 600;
    }

    p {
        margin: 0 0 10px;
    }

    .points {
        margin: 10px 0;
        padding-left: 20px;
    }

    .points li {
        margin: 6px 0;
    }

    .points li::marker {
        color: var(--text-muted);
    }

    /* ── Sync states ── */
    .states {
        margin: 0;
        padding: 0;
        list-style: none;
    }

    .state {
        display: flex;
        align-items: baseline;
        gap: 12px;
        padding: 6px 0;
    }

    /* Drawn the way the badge itself is. */
    .state-badge {
        flex-shrink: 0;
        display: inline-flex;
        align-items: center;
        gap: 6px;
        width: 116px;
        padding: 4px 10px;
        border: 1px solid var(--border-light);
        border-radius: 16px;
        font-size: 12px;
        font-weight: 500;
        color: var(--text-secondary);
    }

    .status-dot {
        width: 8px;
        height: 8px;
        border-radius: 50%;
        flex-shrink: 0;
    }

    .state-meaning {
        color: var(--text-secondary);
    }

    /* The sidebar's device dot, green while connected. */
    .inline-dot {
        display: inline-block;
        width: 8px;
        height: 8px;
        margin: 0 2px;
        border-radius: 50%;
        background: var(--text-muted);
        vertical-align: 1px;
    }

    .inline-dot.online {
        background: var(--status-ok);
        box-shadow: 0 0 0 2px var(--ok-bg);
    }

    /* The editor's link and tag chips, for the look of them. */
    .chip {
        display: inline-block;
        padding: 0 8px;
        border-radius: var(--radius-md);
        font-size: 13px;
        font-weight: 500;
        line-height: 1.6;
        white-space: nowrap;
    }

    .chip.link {
        background: var(--accent-bg);
        color: var(--accent-color);
    }

    .chip.link.missing {
        background: var(--bg-hover);
        color: var(--text-muted);
        text-decoration: line-through;
    }

    .chip.tag {
        border: 1px solid var(--border-light);
        border-radius: 10px;
        background: var(--bg-hover);
        color: var(--text-secondary);
    }

    /* ── Shortcut tables ── */
    /* Columns rather than a grid, so a group of one row does not leave a
       hole beside a group of ten. */
    .groups {
        column-width: 300px;
        column-gap: 32px;
    }

    /* Spaced by padding, not the heading's margin: a margin at the top of a
       column is dropped, which would leave the columns' first headings at
       different heights. */
    .group {
        break-inside: avoid;
        padding: 12px 0 8px;
    }

    .group h3 {
        margin: 0;
    }

    /* Secondary rather than muted grey: it says where the keys work, so it
       has to be read, and muted text is under 3:1 in both themes. */
    .where {
        margin: 2px 0 6px;
        font-size: 12px;
        color: var(--text-secondary);
    }

    .shortcut-table {
        width: 100%;
        border-collapse: collapse;
    }

    .shortcut-table td {
        padding: 5px 0;
        border-bottom: 1px solid var(--border-color);
        vertical-align: middle;
    }

    .shortcut-table tr:last-child td {
        border-bottom: none;
    }

    .action {
        padding-right: 12px;
        color: var(--text-primary);
    }

    .shortcut-keys {
        text-align: right;
    }

    .no-keys {
        color: var(--text-muted);
        font-size: 12px;
    }

    .typed {
        display: grid;
        grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
        gap: 4px 32px;
    }

    .typed-group .where {
        margin-top: 12px;
    }

    .typed-text {
        width: 96px;
    }

    code {
        padding: 1px 6px;
        border-radius: var(--radius-md);
        background: var(--code-bg);
        font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
        font-size: 12px;
        white-space: pre;
    }

    .symbol {
        font-size: 16px;
    }

    .aside {
        margin-top: 8px;
        font-size: 13px;
        color: var(--text-secondary);
    }

    /* ── The insert menu ── */
    .commands {
        margin: 0 0 12px;
    }

    .command {
        display: flex;
        gap: 12px;
        padding: 6px 0;
        border-bottom: 1px solid var(--border-color);
    }

    .command:last-child {
        border-bottom: none;
    }

    .command dt {
        flex-shrink: 0;
        width: 116px;
        font-weight: 500;
    }

    .command dd {
        margin: 0;
        color: var(--text-secondary);
    }

    /* On a phone, the words under the thing they describe rather than beside
       it, which would leave each a narrow column. */
    @media (max-width: 640px) {
        .help {
            padding: 12px 16px 40px;
        }

        .state,
        .command {
            flex-direction: column;
            gap: 4px;
        }
    }

    @media (max-width: 699px) {
        /* A row of three columns is too narrow on a phone: each gesture is
           a block, its name over its two forms. */
        .gestures thead {
            display: none;
        }

        .gestures tr {
            display: grid;
            gap: 4px;
            padding: 12px 16px;
            border-top: 1px solid var(--border-color);
        }

        .gestures tbody tr:first-child {
            border-top: none;
        }

        .gestures tbody th,
        .gestures tbody td {
            width: auto;
            padding: 0;
            border-top: none;
        }

        .gestures td::before {
            display: block;
            font-size: 11.5px;
            font-weight: 600;
            color: var(--text-muted);
        }

        .gestures td:nth-of-type(1)::before {
            content: 'Pointer and keys';
        }

        .gestures td:nth-of-type(2)::before {
            content: 'Touch';
        }
    }
</style>
