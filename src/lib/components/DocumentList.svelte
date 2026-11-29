<script lang="ts">
    import { reorderable } from '$lib/gestures/reorder';
    import { actions } from '$lib/menu/actions';
    import { menu } from '$lib/menu/menu.svelte';
    import type { MenuItem } from '$lib/menu/items';
    import type { DocumentSummary } from '$lib/types';
    import Icon from './Icon.svelte';

    // One row definition, used for both notes and journals. Journals had no
    // list at all until recently, and giving them one by copying seventy
    // lines of markup is how two lists quietly drift apart.
    interface Props {
        documents: DocumentSummary[];
        currentDocId: string | undefined;
        onOpen: (doc: DocumentSummary) => void;
        /**
         * What a row's menu holds, opened from its ⋮ button or by
         * right-clicking it. Given the row's place, so it can offer to move
         * it up or down, which is what there is for a keyboard, and for
         * anyone who cannot hold and drag.
         */
        menuFor: (doc: DocumentSummary, index: number) => MenuItem[];
        /**
         * Put this document at this index, where a row was dragged to.
         */
        onReorder: (docId: string, to: number) => void;
    }

    let { documents, currentDocId, onOpen, menuFor, onReorder }: Props = $props();

    // Each row's ⋮ button, to light the one whose menu is open.
    let buttons = $state<HTMLButtonElement[]>([]);
</script>

<ul
    class="doc-list"
    use:reorderable={{
        onMove: onReorder,
        // A row picked up closes any menu that was open.
        onLift: () => menu.close(),
        ignore: '.doc-menu-btn',
    }}
>
    {#each documents as doc, index (doc.id)}
        <!-- Holding a row picks it up to reorder, so only a right-click opens
             its menu here, not a long-press. -->
        <li
            class="doc-item"
            data-row-id={doc.id}
            use:actions={{ items: () => menuFor(doc, index), label: doc.title }}
        >
            <button
                class="doc-btn"
                class:current={currentDocId === doc.id}
                onclick={() => onOpen(doc)}
            >
                <span class="doc-type"><Icon name="note" size={16} /></span>
                <span class="doc-title">{doc.title}</span>
                {#if doc.todo_count > doc.completed_todo_count}
                    <span
                        class="todo-count"
                        title="{doc.todo_count -
                            doc.completed_todo_count} of {doc.todo_count} still open"
                    >
                        {doc.todo_count - doc.completed_todo_count}
                    </span>
                {/if}
            </button>
            <button
                class="doc-menu-btn"
                onclick={(e) => menu.toggle(e.currentTarget, menuFor(doc, index), doc.title)}
                title="Note options"
                aria-label="Options for {doc.title}"
                aria-haspopup="menu"
                aria-expanded={menu.isOpenAt(buttons[index])}
                bind:this={buttons[index]}
            >
                <Icon name="more" size={16} />
            </button>
        </li>
    {/each}
</ul>

<style>
    /* How many are still open, in the colour open todos always have. A
       note with every todo done shows nothing: there is nothing to do. */
    .todo-count {
        margin-left: auto;
        padding-left: 8px;
        font-size: 12px;
        font-weight: 550;
        font-variant-numeric: tabular-nums;
        color: var(--todo-text);
    }

    /* Rows are held to pick them up, and held text would otherwise be
       selected, or bring up the platform's menu for it. */
    .doc-list {
        list-style: none;
        padding: 0;
        margin: 0;
        -webkit-user-select: none;
        user-select: none;
        -webkit-touch-callout: none;
    }

    /* A row is up. The classes are set by the reorderable action. */
    .doc-list:global(.reordering) {
        cursor: grabbing;
    }

    /* So the other rows do not light up as the row passes over them. */
    .doc-list:global(.reordering) .doc-item {
        pointer-events: none;
        transition: transform 0.12s ease;
    }

    .doc-list:global(.reordering) .doc-item:global(.lifted) {
        z-index: 10;
        transition: none;
    }

    .doc-item:global(.lifted) .doc-btn {
        background: var(--bg-primary);
        color: var(--text-primary);
        box-shadow: var(--shadow-pop);
    }

    .doc-item:global(.lifted) .doc-menu-btn {
        visibility: hidden;
    }

    .doc-list li {
        margin-bottom: 1px;
    }

    .doc-item {
        position: relative;
        display: flex;
        align-items: center;
        gap: 2px;
    }

    .doc-btn {
        flex: 1;
        min-width: 0;
        display: flex;
        align-items: center;
        gap: 10px;
        height: 32px;
        text-align: left;
        padding: 0 10px;
        border: none;
        background: transparent;
        cursor: pointer;
        border-radius: var(--radius-md);
        font-size: 13.5px;
        color: var(--text-secondary);
    }

    .doc-title {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .doc-btn:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    /* The open note, lifted out of the frame like the current place. */
    .doc-btn.current {
        background: var(--bg-primary);
        color: var(--text-primary);
        box-shadow: var(--shadow-sheet);
    }

    /* Always shown. It used to appear only while the pointer was over the
       row, and a touch screen has no pointer to hover with: on a phone the
       menu was an empty strip at the end of each row that only a lucky tap
       found. */
    .doc-menu-btn {
        flex-shrink: 0;
        display: flex;
        align-items: center;
        justify-content: center;
        width: 26px;
        height: 26px;
        padding: 0;
        border: none;
        background: transparent;
        color: var(--text-secondary);
        border-radius: 7px;
        cursor: pointer;
    }

    /* Lit while its menu is open, so it stays plain which row the menu
       belongs to once the pointer is in it. */
    .doc-menu-btn[aria-expanded='true'] {
        background: var(--bg-hover);
        color: var(--text-primary);
    }

    /* And under the pointer, but only where there is one. A phone counts
       the last button tapped as hovered until a tap lands somewhere else,
       so closing a menu with its own button left the button lit as if the
       menu were still open. */
    @media (hover: hover) {
        /* With a pointer the menu's dots wait for it, so the list reads as
           names only. A touch screen keeps them, having nothing to hover
           with. */
        .doc-menu-btn {
            opacity: 0;
        }

        .doc-item:hover .doc-menu-btn,
        .doc-menu-btn:focus-visible,
        .doc-menu-btn[aria-expanded='true'] {
            opacity: 1;
        }

        .doc-menu-btn:hover {
            background: var(--bg-hover);
            color: var(--text-primary);
        }
    }

    /* Sized for a finger. The button looks the same, but what a tap can
       land on is 44px wide, the least Apple's guidelines allow, and reaches
       halfway to the rows above and below. A tap just beside the dots opens
       the menu, where it opened the note and, on a phone, put the sidebar
       away. The platform's tap flash would outline that whole area, so the
       button lighting up with its menu is the feedback instead. */
    @media (pointer: coarse) {
        .doc-menu-btn {
            position: relative;
            -webkit-tap-highlight-color: transparent;
        }

        .doc-menu-btn::after {
            content: '';
            position: absolute;
            inset: -4px -10px;
        }
    }
</style>
