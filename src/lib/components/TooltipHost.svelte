<script lang="ts">
    import { tick } from 'svelte';
    import { tooltip } from '$lib/tooltip/tooltip.svelte';

    // The one tooltip on screen, drawn here for the whole app: under what it
    // names, or over it when there is no room below, and kept on screen.
    // See $lib/tooltip/tip.ts.

    const GAP = 6;
    const EDGE = 8;

    let box = $state<HTMLDivElement | null>(null);
    let position = $state({ left: -9999, top: -9999 });

    $effect(() => {
        const shown = tooltip.current;
        const el = box;
        if (!shown || !el) return;
        position = { left: -9999, top: -9999 };
        void tick().then(() => {
            const { width, height } = el.getBoundingClientRect();
            const r = shown.rect;
            let top = r.bottom + GAP;
            if (top + height > window.innerHeight - EDGE) top = r.top - GAP - height;
            const left = r.left + r.width / 2 - width / 2;
            position = {
                left: Math.max(EDGE, Math.min(left, window.innerWidth - EDGE - width)),
                top: Math.max(EDGE, top),
            };
        });
    });
</script>

{#if tooltip.current}
    <div
        class="tip host"
        role="tooltip"
        bind:this={box}
        style:left="{position.left}px"
        style:top="{position.top}px"
    >
        {tooltip.current.label}
        {#if tooltip.current.keys}<span class="kbd">{tooltip.current.keys}</span>{/if}
    </div>
{/if}

<style>
    .host {
        position: fixed;
        z-index: 980;
        pointer-events: none;
    }
</style>
