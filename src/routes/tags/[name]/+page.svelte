<script lang="ts">
    import { page } from '$app/state';
    import { normalizeTagName } from '$lib/tiptap/tags';
    import WorkspaceShell from '$lib/components/WorkspaceShell.svelte';
    import TagList from '$lib/tags/TagList.svelte';
    import TagDetail from '$lib/tags/TagDetail.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';

    // The tag this page is about comes from the URL, normalized on the way in.
    // A link typed or shared with the wrong case still lands on the one page
    // the tag has, because a tag has one spelling (ADR 0019).
    let name = $derived(normalizeTagName(page.params.name ?? ''));
</script>

<!-- On a tablet or a desktop, beside every tag, with this one marked; on a
     phone, a page of its own under a bar with its name. -->
<WorkspaceShell title={`#${name}`} headless>
    {#if viewport.phone}
        <TagDetail {name} />
    {:else}
        <div class="split">
            <TagList selected={name} />
            {#key name}
                <TagDetail {name} />
            {/key}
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

    @media (max-width: 1199px) {
        .split > :global(.tag-list-pane) {
            width: 300px;
        }
    }
</style>
