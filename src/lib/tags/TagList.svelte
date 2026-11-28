<script lang="ts">
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openTag } from '$lib/services/navigation';
    import { createTagIndex } from '$lib/tags/tagStore.svelte';
    import type { TagSummary } from '$lib/tiptap/tags';
    import Icon from '$lib/components/Icon.svelte';
    import PageHead from '$lib/components/PageHead.svelte';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import { sortTags, TAG_ORDER_LABELS, TAG_ORDERS } from '$lib/tags/tagOrder';
    import { tagOrder } from '$lib/tags/tagOrder.svelte';

    // Every tag any note or journal carries: the left of the Tags page on a
    // tablet or a desktop, the whole page on a phone.
    //
    // The rows come from SQL, not from the documents: content lives in the
    // CRDT, and the indexer records a document's tags as it is written or
    // merged (see src/lib/editor/documentIndex.ts). That is what makes this
    // list cover documents this device has only ever received.
    interface Props {
        /** The tag shown beside the list, marked in it. */
        selected?: string | null;
    }

    let { selected = null }: Props = $props();

    const tags = createTagIndex();

    // Reloaded on every change to any document's derived rows: a tag added
    // here, a tag added on another route, a rename, a delete, a peer's edit
    // arriving while this page is open.
    $effect(() => {
        void $indexRevision;
        void tags.load();
    });

    let filter = $state('');

    // Filtered here rather than by re-querying: the whole list is already in
    // hand, and one person's tags are not a corpus worth paging.
    let shown = $derived(
        sortTags(
            tags.tags.filter((tag: TagSummary) => tag.name.includes(filter.trim().toLowerCase())),
            tagOrder.value,
        ),
    );

    let summary = $derived.by(() => {
        if (tags.loading && tags.isEmpty) return 'Collecting your tags...';
        if (tags.failed) return '';
        return `${tags.tags.length} ${tags.tags.length === 1 ? 'tag' : 'tags'}`;
    });
</script>

<section class="tag-list-pane" aria-label="All tags">
    <PageHead title="Tags" sub={summary} compact />
    {#if !tags.isEmpty}
        <div class="tools">
            <label class="field filter">
                <Icon name="search" size={16} />
                <input
                    type="search"
                    placeholder="Filter tags"
                    bind:value={filter}
                    aria-label="Filter tags"
                />
            </label>
            <div class="seg" role="group" aria-label="Sort by">
                {#each TAG_ORDERS as order (order)}
                    <button
                        class:on={tagOrder.value === order}
                        aria-pressed={tagOrder.value === order}
                        onclick={() => (tagOrder.value = order)}>{TAG_ORDER_LABELS[order]}</button
                    >
                {/each}
            </div>
        </div>
    {/if}

    <nav class="rows" aria-label="Tags">
        {#if tags.failed}
            <p class="note error">
                Could not read your tags right now. They are still in your notes.
            </p>
        {:else if tags.loading && tags.isEmpty}
            <p class="note">Loading...</p>
        {:else if tags.isEmpty}
            <p class="note">
                No tags yet. Type <code>/tag</code> in any note or journal and it will show up here.
            </p>
        {:else if shown.length === 0}
            <p class="note">No tag matches "{filter}".</p>
        {:else}
            {#each shown as tag (tag.name)}
                <button
                    class="tr"
                    class:sel={selected === tag.name}
                    style={tagHueStyle(tag.name)}
                    aria-current={selected === tag.name ? 'true' : undefined}
                    onclick={() => openTag(tag.name)}
                >
                    <b class="hash">#</b><span class="nm">{tag.name}</span>
                    <span class="c">{tag.documentCount}</span>
                </button>
            {/each}
        {/if}
    </nav>
</section>

<style>
    .tag-list-pane {
        display: flex;
        flex-direction: column;
        min-height: 0;
    }

    .tools {
        display: flex;
        gap: 8px;
        padding: 0 18px 10px;
    }

    .filter {
        flex: 1;
        min-width: 0;
    }

    .rows {
        flex: 1;
        min-height: 0;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 1px;
        padding: 4px 12px 24px;
    }

    .tr {
        display: flex;
        align-items: center;
        gap: 2px;
        width: 100%;
        min-height: 30px;
        padding: 0 12px;
        border: none;
        border-radius: var(--radius-md);
        background: none;
        color: var(--text-primary);
        font-size: 14px;
        text-align: left;
        cursor: pointer;
    }

    .tr:hover {
        background: var(--bg-hover);
    }

    .tr.sel {
        background: var(--accent-bg);
        box-shadow: inset 0 0 0 1px var(--accent-color);
    }

    .hash {
        color: var(--tag-hue, var(--tag-1));
        font-weight: 650;
    }

    .nm {
        flex: 1;
        min-width: 0;
        font-weight: 500;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .c {
        min-width: 22px;
        text-align: right;
        font-size: 12.5px;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
    }

    .note {
        margin: 16px 12px;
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
        padding: 1px 5px;
        border-radius: var(--radius-sm);
    }

    /* A phone: rows sized for a finger. */
    @media (max-width: 699px) {
        .tools {
            padding: 12px 16px 10px;
        }

        .tr {
            min-height: 44px;
            font-size: 15px;
        }
    }
</style>
