<script lang="ts">
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import TagList from '$lib/tags/TagList.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';

    // Every tag, with none chosen yet. On a tablet or a desktop the list sits
    // beside where a chosen tag's notes go (see tags/[name]); on a phone the
    // list is the page.
</script>

<WorkspaceShell title="Tags" headless>
    {#if viewport.phone}
        <TagList />
    {:else}
        <div class="split">
            <TagList />
            <p class="pick">Pick a tag to see the notes and journals that carry it.</p>
        </div>
    {/if}
</WorkspaceShell>

<style>
    .split {
        flex: 1;
        min-height: 0;
        display: flex;
    }

    .split > :global(.tag-list-pane) {
        width: 380px;
        flex-shrink: 0;
        border-right: 1px solid var(--border-color);
    }

    .pick {
        flex: 1;
        display: grid;
        place-items: center;
        margin: 0;
        padding: 24px;
        font-size: 14px;
        color: var(--text-muted);
        text-align: center;
    }

    @media (max-width: 1199px) {
        .split > :global(.tag-list-pane) {
            width: 300px;
        }
    }
</style>
