<script lang="ts">
    import { getContext, type Snippet } from 'svelte';
    import { viewport } from '$lib/utils/viewport.svelte';
    import { tip } from '$lib/tooltip/tip';
    import { WORKSPACE_SHELL, type WorkspaceShellContext } from './workspaceShell';
    import Icon from './Icon.svelte';
    import SyncStatus from './SyncStatus.svelte';

    // A list page's head, on the sheet rather than in a bar over it, as the
    // design draws Notes, Journals, Todos and Tags: the title large, a line
    // under it with the counts, and the page's own controls on the right.
    // Used with `<WorkspaceShell headless>`.
    //
    // A phone keeps the shell's bar with the title in it, so here it is only
    // the line and the controls.
    interface Props {
        title: string;
        /** The counts under the title: "19 notes · 5 pinned". */
        sub?: string;
        /** Read out as it changes, for a line that answers a search. */
        live?: boolean;
        /** At the head of a narrow pane, such as the list beside a tag. */
        compact?: boolean;
        tools?: Snippet;
    }

    let { title, sub, live = false, compact = false, tools }: Props = $props();

    const shell = getContext<WorkspaceShellContext | undefined>(WORKSPACE_SHELL);

    // The button that brings the sidebar back sits before the title while
    // the sidebar is away, where the bar would have had it.
    let toggle = $state<HTMLButtonElement | null>(null);
    $effect(() => {
        shell?.setSidebarToggle(toggle);
        return () => shell?.setSidebarToggle(null);
    });

    // A tablet's rail has the button and the sync dot already.
    let away = $derived(viewport.desktop && (shell?.sidebarCollapsed ?? false));
</script>

<header class="pg-head" class:phone={viewport.phone} class:compact>
    {#if away}
        <button
            class="sidebar-toggle"
            bind:this={toggle}
            onclick={() => shell?.showSidebar()}
            use:tip={{ label: 'Show sidebar', shortcut: 'sidebar' }}
            aria-label="Sidebar"
            aria-expanded={false}
            aria-controls="sidebar"
        >
            <Icon name="panel-left" size={20} />
        </button>
    {/if}
    <div class="heading">
        {#if !viewport.phone}<h1 class="pg-title">{title}</h1>{/if}
        {#if sub}<p class="pg-sub" aria-live={live ? 'polite' : undefined}>{sub}</p>{/if}
    </div>
    {#if tools}
        <div class="tools">{@render tools()}</div>
    {/if}
    <!-- The sidebar's foot says how sync stands; with the sidebar away, the
         head does. -->
    {#if away}<SyncStatus />{/if}
</header>

<style>
    .pg-head {
        position: relative;
        flex-shrink: 0;
        display: flex;
        align-items: flex-end;
        flex-wrap: wrap;
        gap: 12px;
        padding: 28px 40px 18px;
    }

    /* Never squeezed by the controls: they wrap under it instead. */
    .heading {
        flex: 1 0 auto;
        max-width: 100%;
    }

    .tools {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px;
    }

    /* In the margin before the title, so the title stays in line with the
       rows under it whether the sidebar is out or not. */
    .sidebar-toggle {
        position: absolute;
        left: 4px;
        top: 30px;
        width: 32px;
        height: 32px;
        flex-shrink: 0;
        display: grid;
        place-items: center;
        padding: 0;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-secondary);
        cursor: pointer;
    }

    .sidebar-toggle:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    .pg-head :global(.sync-status) {
        align-self: center;
    }

    .pg-head.compact {
        padding: 28px 24px 14px;
    }

    /* On a phone the bar above has the title: this is the line and the
       controls, the way the page's bar was. */
    .pg-head.phone {
        align-items: center;
        padding: 16px 16px 12px;
    }

    .pg-head.phone .pg-sub {
        margin: 0;
    }

    .pg-head.phone .tools {
        width: 100%;
    }

    /* Its rows start right under it. */
    :global(.pg-head + .page-body) {
        padding-top: 0;
    }
</style>
