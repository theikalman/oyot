<script lang="ts">
    import type { Editor } from '@tiptap/core';
    import {
        FORMATTING,
        HIDE_KEYBOARD,
        HISTORY,
        PHONE_TOOLS,
        TOOLS,
        pressedTools,
        type Tool,
    } from './toolbarTools';
    import { viewport } from '$lib/utils/viewport.svelte';
    import { customShortcuts } from '$lib/keyboard/customShortcuts.svelte';
    import { shortcutLabel } from '$lib/keyboard/keys';
    import { tip } from '$lib/tooltip/tip';

    interface Props {
        editor: Editor | null;
    }

    let { editor }: Props = $props();

    // A phone has its own set above the keyboard, and Undo and Redo on the
    // bar at the top of the screen.
    let phone = $derived(viewport.phone);
    let shownTools = $derived(phone ? [...PHONE_TOOLS, HIDE_KEYBOARD] : TOOLS);

    // Whether the formatting tools run on past either end of their strip,
    // which is then faded on that side to say there is more to scroll to.
    let strip = $state<HTMLDivElement | null>(null);
    let moreBefore = $state(false);
    let moreAfter = $state(false);

    function measure() {
        if (!strip) return;
        const { scrollLeft, clientWidth, scrollWidth } = strip;
        moreBefore = scrollLeft > 1;
        moreAfter = scrollLeft + clientWidth < scrollWidth - 1;
    }

    // The strip changes size with the window, and its buttons with the
    // kind of pointer, either of which can bring tools into view or put
    // them out of it without a scroll.
    $effect(() => {
        const el = strip;
        if (!el) return;
        const observer = new ResizeObserver(measure);
        observer.observe(el);
        for (const child of el.children) observer.observe(child);
        return () => observer.disconnect();
    });

    // Which tools the selection's formatting is using, shown pressed, and
    // which could do nothing just now, shown greyed out.
    let pressed = $state.raw(new Set<string>());
    let unavailable = $state.raw(new Set<string>());

    function press(tool: Tool) {
        if (editor && !unavailable.has(tool.id)) tool.run(editor);
    }

    // Read again after every change to the editor, the caret moving
    // included, and a microtask late. Undo files what it undid on the redo
    // stack only once the change has already been announced, so reading on
    // the announcement would leave Redo disabled after an undo. It also
    // makes one read of however many changes arrived together.
    $effect(() => {
        const ed = editor;
        if (!ed) return;

        let live = true;
        let queued = false;
        const read = () => {
            queued = false;
            if (!live || ed.isDestroyed) return;
            pressed = pressedTools(ed.state, shownTools);
            unavailable = new Set(
                shownTools.filter((tool) => tool.canRun?.(ed) === false).map((tool) => tool.id),
            );
        };
        const schedule = () => {
            if (queued) return;
            queued = true;
            queueMicrotask(read);
        };

        read();
        ed.on('transaction', schedule);
        return () => {
            live = false;
            ed.off('transaction', schedule);
        };
    });
</script>

<!-- Greyed out with aria-disabled rather than disabled. A disabled button
     swallows the mouse-down the toolbar uses to keep focus in the note,
     so a tap on a greyed-out Undo put a phone's keyboard away. This one
     takes the press and does nothing with it. -->
{#snippet button(tool: Tool)}
    <button
        type="button"
        class="tool"
        class:pressed={pressed.has(tool.id)}
        aria-pressed={tool.toggles ? pressed.has(tool.id) : undefined}
        aria-disabled={unavailable.has(tool.id) || undefined}
        use:tip={{
            label: tool.label,
            shortcut: tool.id,
            keys: tool.keys ? shortcutLabel(tool.keys, customShortcuts.command) : null,
        }}
        aria-label={tool.label}
        onclick={() => press(tool)}
    >
        <svg viewBox="0 0 24 24" aria-hidden="true">
            {#each tool.icon as d, i (i)}
                <path {d} />
            {/each}
        </svg>
    </button>
{/snippet}

<!-- Undo and redo stay at the end of the row whatever the width. Where
     there is not room for everything, it is the formatting tools that
     scroll, so going back a step never needs a scroll to reach.

     A press anywhere on the toolbar, a button or the space between two,
     never takes focus from the note. Taking it, even until the command
     gave it back, blinked the selection away and could put a phone's
     keyboard down between one tool and the next. -->
<div
    class="toolbar"
    role="toolbar"
    aria-label="Formatting"
    tabindex="-1"
    onmousedown={(event) => event.preventDefault()}
>
    <div
        class="formatting"
        class:more-before={moreBefore}
        class:more-after={moreAfter}
        bind:this={strip}
        onscroll={measure}
    >
        {#if phone}
            {#each PHONE_TOOLS as tool (tool.id)}
                {@render button(tool)}
            {/each}
        {:else}
            {#each FORMATTING as group, i (i)}
                {#if i > 0}
                    <span class="separator" aria-hidden="true"></span>
                {/if}
                {#each group as tool (tool.id)}
                    {@render button(tool)}
                {/each}
            {/each}
        {/if}
    </div>
    <span class="separator" aria-hidden="true"></span>
    {#if phone}
        {@render button(HIDE_KEYBOARD)}
    {:else}
        {#each HISTORY as tool (tool.id)}
            {@render button(tool)}
        {/each}
    {/if}
</div>

<style>
    /* Floats over the bottom of the page as a pill while writing, rather
       than a row that pushed the page down the moment Edit was pressed. */
    .toolbar {
        position: absolute;
        left: 50%;
        bottom: 20px;
        transform: translateX(-50%);
        z-index: 20;
        max-width: calc(100% - 32px);
        display: flex;
        align-items: center;
        gap: 2px;
        padding: 5px;
        background: var(--bg-raised);
        border-radius: 14px;
        box-shadow: var(--shadow-pop);
        /* A swipe that starts on a button pans the row rather than starting a
           text selection on the button's label. */
        -webkit-user-select: none;
        user-select: none;
    }

    /* Keep every control on a single row and scroll sideways when the
       screen is too narrow (mobile / tablet) instead of wrapping. As wide
       as its tools and no wider, so on a wide screen undo and redo sit
       right after them rather than at the far edge. */
    .formatting {
        flex: 0 1 auto;
        min-width: 0;
        display: flex;
        align-items: center;
        gap: inherit;
        overflow-x: auto;
        overflow-y: hidden;
        -webkit-overflow-scrolling: touch;
        overscroll-behavior-x: contain;
        /* Hide the scrollbar so it never adds height to the toolbar row. */
        scrollbar-width: none;
        -ms-overflow-style: none;
        --fade-before: 0px;
        --fade-after: 0px;
    }

    .formatting::-webkit-scrollbar {
        display: none;
    }

    .formatting.more-before {
        --fade-before: 24px;
    }

    .formatting.more-after {
        --fade-after: 24px;
    }

    .formatting.more-before,
    .formatting.more-after {
        -webkit-mask-image: linear-gradient(
            to right,
            transparent,
            #000 var(--fade-before),
            #000 calc(100% - var(--fade-after)),
            transparent
        );
        mask-image: linear-gradient(
            to right,
            transparent,
            #000 var(--fade-before),
            #000 calc(100% - var(--fade-after)),
            transparent
        );
    }

    /* Only the icon shows until the pointer is on it, as the sidebar's own
       buttons do, so a row of seventeen reads as one quiet strip. */
    .tool {
        position: relative;
        flex: 0 0 auto;
        display: flex;
        align-items: center;
        justify-content: center;
        width: 34px;
        height: 34px;
        padding: 0;
        border: none;
        background: none;
        color: var(--text-secondary);
        cursor: pointer;
        transition: color 0.15s;
        /* The chip below is the feedback. The platform's own tap flash
           would cover the whole target instead. */
        -webkit-tap-highlight-color: transparent;
    }

    /* The rounded square that hover, a press and being on light up, behind
       the icon. It fills the button here, and sits inside a larger target
       on a touch screen. */
    .tool::before {
        content: '';
        position: absolute;
        inset: 0;
        border-radius: 9px;
        transition: background-color 0.15s;
    }

    .tool:not([aria-disabled='true']):active::before {
        background: var(--bg-hover);
    }

    /* On where the caret is: tinted the way the sidebar marks the page that
       is open. */
    .tool.pressed {
        color: var(--accent-color);
    }

    .tool.pressed::before {
        background: var(--accent-bg);
    }

    .tool.pressed:active::before {
        background: var(--accent-bg-hover);
    }

    /* Only where the pointer can hover. A phone counts the last button
       tapped as hovered until a tap lands somewhere else, which left a grey
       square behind every press. */
    @media (hover: hover) {
        .tool:not([aria-disabled='true']):hover {
            color: var(--text-primary);
        }

        .tool:not([aria-disabled='true']):hover::before {
            background: var(--bg-hover);
        }

        .tool.pressed:hover {
            color: var(--accent-color);
        }

        .tool.pressed:hover::before {
            background: var(--accent-bg-hover);
        }
    }

    .tool[aria-disabled='true'] {
        cursor: default;
        opacity: 0.35;
    }

    .tool:focus-visible {
        outline: none;
    }

    .tool:focus-visible::before {
        outline: 2px solid var(--accent-color);
        outline-offset: -2px;
    }

    .tool svg {
        /* Over the chip, which is positioned and would otherwise paint on
           top. */
        position: relative;
        width: 18px;
        height: 18px;
        fill: none;
        stroke: currentColor;
        stroke-width: 1.75;
        stroke-linecap: round;
        stroke-linejoin: round;
    }

    /* One pixel wide by width, not by flex-basis. Safari's engine, which
       the app runs in on Apple devices, leaves a flex-basis out when it
       works out how wide the formatting strip has to be, so each divider
       left the strip a pixel short, and the last tool was cut off and
       faded as if there were more to scroll to. */
    .separator {
        flex: none;
        width: 1px;
        height: 18px;
        margin: 0 6px;
        background: var(--border-color);
    }

    /* Sized for a finger. Every button is a 44px target, the least Apple's
       guidelines allow, and they touch, so no tap on the row falls between
       two. The chip stays compact inside, which keeps the strip from
       looking any heavier than it does under a mouse. */
    /* A phone docks it under the page, which is just above the keyboard
       while typing, the way the platform's own apps do. */
    @media (max-width: 699px) {
        .toolbar {
            position: static;
            transform: none;
            order: 10;
            max-width: none;
            border-radius: 0;
            box-shadow: none;
            border-top: 1px solid var(--border-color);
        }

        /* The formatting takes the row, and Hide the keyboard sits at its
           far end, as the design docks it. */
        .formatting {
            flex: 1 1 auto;
        }
    }

    @media (pointer: coarse) {
        .toolbar {
            gap: 0;
            padding: 0 8px;
        }

        .tool {
            width: 44px;
            height: 44px;
        }

        .tool::before {
            inset: 4px;
            border-radius: 8px;
        }

        .tool svg {
            width: 20px;
            height: 20px;
        }

        .separator {
            height: 20px;
            margin: 0 2px;
        }
    }
</style>
