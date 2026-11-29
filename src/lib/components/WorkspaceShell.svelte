<script lang="ts">
    import { setContext, tick, type Snippet } from 'svelte';
    import { WORKSPACE_SHELL, type WorkspaceShellContext } from './workspaceShell';
    import { appCommands } from '$lib/switcher/appCommands.svelte';
    import { isLoading } from '$lib/stores/app';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import Sidebar, { startsCollapsed } from './Sidebar.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';
    import PageTitle from './PageTitle.svelte';
    import SyncStatus from './SyncStatus.svelte';
    import Icon from './Icon.svelte';
    import { tip } from '$lib/tooltip/tip';
    import MobileTabBar from './MobileTabBar.svelte';
    import { swipe } from '$lib/gestures/swipe';

    // The chrome every workspace route shares: the sidebar beside a titled
    // column with the sync indicator in its header. Extracted when the todo
    // index became the second route to need exactly this, rather than copied
    // and left to drift.
    interface Props {
        title?: string | null;
        /**
         * Where the page sits, before its title: "Journals / Saturday, 24
         * October 2026". A link back to that list.
         */
        crumb?: { label: string; href: string } | null;
        /** Controls before the title, such as a journal's day arrows. */
        lead?: Snippet;
        /** Controls that belong to the title, such as pinning the open note. */
        actions?: Snippet;
        /** Controls for the page as a whole, beside the sync indicator. */
        tools?: Snippet;
        /**
         * On a phone, what the header holds after the menu button, in place
         * of the title and tools: a page that heads itself with a large
         * title in its body, as the phone design does, puts its buttons here.
         */
        phoneBar?: Snippet;
        /**
         * On a phone, what the header starts with in place of the menu
         * button: Undo and Redo while writing, when the drawer is not what
         * is wanted.
         */
        phoneLead?: Snippet;
        /**
         * A pane on the left of the sheet, beside the page, with a divider
         * that can be dragged: the notes list beside the open note on a
         * tablet. Not on a phone.
         */
        split?: Snippet;
        /**
         * The page heads itself with a PageHead, its title on the sheet as
         * the design draws a list page, so there is no header bar above it
         * on a tablet or a desktop. A phone keeps its bar.
         */
        headless?: boolean;
        children: Snippet;
    }

    let {
        title = null,
        crumb = null,
        lead,
        actions,
        tools,
        phoneBar,
        phoneLead,
        split,
        headless = false,
        children,
    }: Props = $props();

    // Held here rather than in the sidebar, so the button that shows and
    // hides the sidebar can sit in this header. It used to float over the
    // bottom left of the page, on top of the start of whatever lines were
    // there, which on a phone with the keyboard up are the ones being typed.
    // A page starts with it as the last page left it on a wide screen.
    let sidebarCollapsed = $state(startsCollapsed());
    let sidebarToggle = $state<HTMLButtonElement | null>(null);

    // The sidebar's keys do what the button does, wherever focus is on the
    // page. Not while a dialog is open, and once for a key held down rather
    // than a flicker. Hidden while the keys are in it, the sidebar hands
    // focus to the button, rather than leaving it nowhere.
    function handleKeydown(event: KeyboardEvent) {
        if (!customShortcuts.matches('sidebar', event)) return;
        event.preventDefault();
        if (event.repeat || document.querySelector('[aria-modal="true"]')) return;
        const focusInside = document.getElementById('sidebar')?.contains(document.activeElement);
        sidebarCollapsed = !sidebarCollapsed;
        // The button that brings it back is drawn once it has gone.
        if (sidebarCollapsed && focusInside) void tick().then(() => sidebarToggle?.focus());
    }

    // How wide the split's left pane is, remembered on this device. Dragged
    // between the two widths a list can be read at; a double click on the
    // divider puts it back.
    const SPLIT_MIN = 280;
    const SPLIT_MAX = 480;
    const SPLIT_DEFAULT = 360;
    const SPLIT_KEY = 'oyot:split-width';

    function storedSplit(): number {
        try {
            const n = Number(localStorage.getItem(SPLIT_KEY));
            return n >= SPLIT_MIN && n <= SPLIT_MAX ? n : SPLIT_DEFAULT;
        } catch {
            return SPLIT_DEFAULT;
        }
    }

    let splitWidth = $state(storedSplit());

    function setSplit(width: number) {
        splitWidth = Math.round(Math.min(SPLIT_MAX, Math.max(SPLIT_MIN, width)));
        try {
            localStorage.setItem(SPLIT_KEY, String(splitWidth));
        } catch {
            // Kept until the app closes.
        }
    }

    function startDrag(event: PointerEvent) {
        const divider = event.currentTarget as HTMLElement;
        const startX = event.clientX;
        const startWidth = splitWidth;
        divider.setPointerCapture(event.pointerId);
        const move = (e: PointerEvent) => setSplit(startWidth + e.clientX - startX);
        const up = () => {
            divider.removeEventListener('pointermove', move);
            divider.removeEventListener('pointerup', up);
            divider.removeEventListener('pointercancel', up);
        };
        divider.addEventListener('pointermove', move);
        divider.addEventListener('pointerup', up);
        divider.addEventListener('pointercancel', up);
    }

    function splitKeys(event: KeyboardEvent) {
        if (event.key === 'ArrowLeft') setSplit(splitWidth - 16);
        else if (event.key === 'ArrowRight') setSplit(splitWidth + 16);
        else return;
        event.preventDefault();
    }

    // How tall this header is. On a small screen the sidebar opens over the
    // page, and it opens below this, so the button that closes it is still
    // there to press. Measured rather than assumed: a title shown in full
    // makes the header taller.
    let headerHeight = $state(57);

    // On a phone the toggle is a menu button that opens the drawer.
    let small = $derived(viewport.phone);

    // The quick switcher's > Show or hide the sidebar.
    $effect(() =>
        appCommands.register({
            id: 'sidebar',
            label: 'Show or hide the sidebar',
            icon: 'panel-left',
            shortcut: 'sidebar',
            run: () => (sidebarCollapsed = !sidebarCollapsed),
        }),
    );

    // What a PageHead needs from here: whether the sidebar is away, to put
    // the button that brings it back, and how sync stands, at its ends.
    setContext<WorkspaceShellContext>(WORKSPACE_SHELL, {
        get sidebarCollapsed() {
            return sidebarCollapsed;
        },
        showSidebar: () => (sidebarCollapsed = false),
        setSidebarToggle: (button) => (sidebarToggle = button),
    });
</script>

<svelte:window onkeydown={handleKeydown} />

{#snippet column()}
    {#if small && phoneBar}
        <div class="phone-bar" bind:offsetHeight={headerHeight}>
            {#if phoneLead}
                {@render phoneLead()}
            {:else}
                <button
                    class="phone-menu"
                    bind:this={sidebarToggle}
                    onclick={() => (sidebarCollapsed = false)}
                    aria-label="Open the sidebar"
                    aria-expanded={!sidebarCollapsed}
                    aria-controls="sidebar"
                >
                    <Icon name="menu" size={22} />
                </button>
            {/if}
            {@render phoneBar()}
        </div>
    {:else if !headless || small}
        <div class="sync-status-container" bind:offsetHeight={headerHeight}>
            <div class="page-start">
                <!-- Brings the sidebar back, or opens it as a drawer on a
                 phone. While the sidebar is out, its own button hides
                 it again, so this one is not needed. -->
                {#if sidebarCollapsed && !viewport.tablet}
                    <button
                        class="sidebar-toggle"
                        bind:this={sidebarToggle}
                        onclick={() => (sidebarCollapsed = false)}
                        use:tip={{ label: 'Show sidebar', shortcut: 'sidebar' }}
                        aria-label="Sidebar"
                        aria-expanded={false}
                        aria-controls="sidebar"
                    >
                        <Icon name={small ? 'menu' : 'panel-left'} size={20} />
                    </button>
                {/if}
                {#if title}
                    <div class="page-heading">
                        {#if lead}
                            <div class="title-actions lead">{@render lead()}</div>
                        {/if}
                        {#if crumb}
                            <span class="crumb">
                                <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the page passes a resolved path -->
                                <a href={crumb.href}>{crumb.label}</a>
                                <span class="crumb-sep" aria-hidden="true">/</span>
                            </span>
                        {/if}
                        <PageTitle {title} quiet={crumb !== null} />
                        {#if actions}
                            <div class="title-actions">{@render actions()}</div>
                        {/if}
                    </div>
                {/if}
            </div>
            <div class="page-tools">
                {@render tools?.()}
                <!-- The sidebar's foot says how sync stands; with the
                 sidebar away, the header does. -->
                {#if sidebarCollapsed && !viewport.tablet}
                    <SyncStatus />
                {/if}
            </div>
        </div>
    {/if}
    {@render children()}
{/snippet}

<main class="app" style:--workspace-header-height="{headerHeight}px">
    <!-- On a phone or a tablet, a swipe in from the left edge opens the
         sidebar over the page, and one back across closes it. A tablet's
         rail has the button and the sync dot the header would have. -->
    <div
        class="workspace"
        use:swipe={{
            accept: (e) =>
                (small || viewport.tablet) && (!sidebarCollapsed || e.touches[0].clientX < 28),
            onSwipe: (direction) => {
                if (direction === 'right' && sidebarCollapsed) sidebarCollapsed = false;
                else if (direction === 'left' && !sidebarCollapsed) sidebarCollapsed = true;
            },
            options: { distance: 50 },
        }}
    >
        <Sidebar bind:collapsed={sidebarCollapsed} />
        <div
            class="main-content"
            class:flush={sidebarCollapsed || small}
            class:split-on={split !== undefined && !small}
        >
            {#if split && !small}
                <div class="split-pane" style:width="{splitWidth}px">{@render split()}</div>
                <!-- A focusable separator is a widget, moved with the arrow keys. -->
                <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
                <div
                    class="split-divider"
                    role="separator"
                    aria-orientation="vertical"
                    aria-label="Resize the list"
                    aria-valuenow={splitWidth}
                    aria-valuemin={SPLIT_MIN}
                    aria-valuemax={SPLIT_MAX}
                    tabindex="0"
                    onpointerdown={startDrag}
                    ondblclick={() => setSplit(SPLIT_DEFAULT)}
                    onkeydown={splitKeys}
                >
                    <span class="grip" aria-hidden="true"></span>
                </div>
                <div class="split-main">{@render column()}</div>
            {:else}
                {@render column()}
            {/if}
        </div>
    </div>
    {#if small}
        <MobileTabBar />
    {/if}

    {#if $isLoading}
        <div class="loading-overlay">
            <div class="loading-spinner"></div>
            <p>Loading...</p>
        </div>
    {/if}
</main>

<style>
    .app {
        /* The body's safe-area padding already takes this much of the screen. */
        height: calc(100dvh - var(--safe-top) - var(--safe-bottom));
        display: flex;
        flex-direction: column;
    }

    .workspace {
        flex: 1;
        display: flex;
        overflow: hidden;
        background: var(--bg-secondary);
    }

    /* The sheet: every page sits on it, raised over the frame, so where you
       read and write is always the brightest, calmest surface. */
    .main-content {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        overflow: hidden;
        margin: 8px 8px 8px 0;
        background: var(--bg-primary);
        border-radius: var(--radius-sheet);
        box-shadow: var(--shadow-sheet);
    }

    /* A list beside the page: the sheet is a row, the pane, the divider,
       and the page with its header. */
    .main-content.split-on {
        flex-direction: row;
    }

    .split-pane {
        flex-shrink: 0;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .split-main {
        flex: 1;
        min-width: 0;
        min-height: 0;
        display: flex;
        flex-direction: column;
    }

    .split-divider {
        position: relative;
        width: 1px;
        flex-shrink: 0;
        background: var(--border-color);
        cursor: col-resize;
        touch-action: none;
        /* Over the page beside it, which would otherwise cover the grip. */
        z-index: 2;
    }

    /* Wider than it looks, for a finger. */
    .split-divider::before {
        content: '';
        position: absolute;
        inset: 0 -8px;
    }

    .grip {
        position: absolute;
        top: 50%;
        left: -5px;
        width: 11px;
        height: 44px;
        margin-top: -22px;
        border-radius: 6px;
        background: var(--bg-raised);
        box-shadow: 0 0 0 1px var(--border-light);
    }

    .grip::after {
        content: '';
        position: absolute;
        top: 13px;
        left: 4px;
        width: 3px;
        height: 18px;
        border-radius: 2px;
        background: var(--control-line);
    }

    .split-divider:focus-visible .grip {
        box-shadow: 0 0 0 2px var(--accent-color);
    }

    /* Without the sidebar beside it, the sheet keeps the same margin all
       round. */
    .main-content.flush {
        margin-left: 8px;
    }

    /* A phone has no room for a frame: the sheet is the screen. */
    @media (max-width: 699px) {
        .main-content {
            margin: 0 !important;
            border-radius: 0;
            box-shadow: none;
        }
    }

    /* Everything in the header lines up with the first line of the title,
       in a row 32px high, rather than with the middle of however many lines
       the title takes. Shown in full, a long title runs on down past its
       buttons instead of taking them to its middle, so they stay where they
       are while it opens and closes. */
    /* A phone's header: the menu, then whatever the page puts there, in
       44px targets on a 52px row. */
    .phone-bar {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 2px;
        height: 52px;
        padding: 0 8px;
    }

    .phone-menu {
        width: 44px;
        height: 44px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        padding: 0;
        border: none;
        border-radius: 12px;
        background: none;
        color: var(--text-primary);
        -webkit-tap-highlight-color: transparent;
    }

    .sync-status-container {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        padding: 10px 12px;
        border-bottom: 1px solid var(--border-color);
        min-height: 52px;
    }

    .page-start {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        min-width: 0;
    }

    /* The list a page belongs to, quieter than the page's own title. */
    .crumb {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 6px;
        height: 32px;
        font-size: 13.5px;
        color: var(--text-muted);
    }

    .crumb a {
        color: inherit;
        text-decoration: none;
    }

    .crumb a:hover {
        color: var(--text-primary);
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    .crumb-sep {
        color: var(--border-light);
    }

    .title-actions.lead {
        gap: 2px;
    }

    .page-heading {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        min-width: 0;
    }

    .title-actions {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        gap: 8px;
        height: 32px;
    }

    /* A journal has no pin, and an empty row would still take a gap. */
    .title-actions:empty {
        display: none;
    }

    /* 32px, the height of every row in this header. */
    .sidebar-toggle {
        flex-shrink: 0;
        width: 32px;
        height: 32px;
        padding: 0;
        background: none;
        border: none;
        border-radius: var(--radius-md);
        color: var(--text-secondary);
        cursor: pointer;
        display: flex;
        align-items: center;
        justify-content: center;
    }

    @media (hover: hover) {
        .sidebar-toggle:hover {
            background: var(--bg-hover);
            color: var(--text-primary);
        }
    }

    /* Sized for a finger: what a tap can land on is 44px square, the least
       Apple's guidelines allow, reaching into the header's padding and the
       gap before the title without the button looking any bigger. */
    @media (pointer: coarse) {
        .sidebar-toggle {
            position: relative;
            -webkit-tap-highlight-color: transparent;
        }

        .sidebar-toggle::after {
            content: '';
            position: absolute;
            inset: -6px;
        }
    }

    .page-tools {
        display: flex;
        align-items: center;
        gap: 8px;
        flex-shrink: 0;
        height: 32px;
    }

    .loading-overlay {
        position: fixed;
        top: 0;
        left: 0;
        right: 0;
        bottom: 0;
        background: var(--loading-overlay-bg);
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        z-index: 1000;
    }

    .loading-spinner {
        width: 40px;
        height: 40px;
        border: 4px solid var(--border-color);
        border-top: 4px solid var(--accent-color);
        border-radius: 50%;
        animation: spin 1s linear infinite;
    }

    @keyframes spin {
        0% {
            transform: rotate(0deg);
        }
        100% {
            transform: rotate(360deg);
        }
    }

    .loading-overlay p {
        margin-top: 16px;
        color: var(--text-secondary);
    }
</style>
