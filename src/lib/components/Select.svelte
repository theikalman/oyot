<script lang="ts" generics="T extends string">
    import { menu } from '$lib/menu/menu.svelte';
    import { viewport } from '$lib/utils/viewport.svelte';
    import Icon from './Icon.svelte';

    // A choice of a few, shown as a button with the one chosen: the design's
    // `.select`. It opens the app's own menu, so it looks the same on every
    // platform. A phone keeps the system's picker, which suits a finger.
    interface Props {
        value: T;
        options: readonly { value: T; label: string }[];
        /** What is being chosen, read out with the choice: "Sort by". */
        label: string;
    }

    let { value = $bindable(), options, label }: Props = $props();

    let button = $state<HTMLButtonElement | null>(null);
    let chosen = $derived(options.find((o) => o.value === value)?.label ?? '');

    function show() {
        if (!button) return;
        menu.toggle(
            button,
            options.map((option) => ({
                label: option.label,
                icon: option.value === value ? 'check' : undefined,
                run: () => (value = option.value),
            })),
            label,
        );
    }
</script>

{#if viewport.phone}
    <select class="select native" bind:value aria-label={label}>
        {#each options as option (option.value)}
            <option value={option.value}>{option.label}</option>
        {/each}
    </select>
{:else}
    <button
        class="select"
        bind:this={button}
        onclick={show}
        aria-label="{label}: {chosen}"
        aria-haspopup="menu"
        aria-expanded={menu.isOpenAt(button ?? undefined)}
    >
        {chosen}
        <Icon name="chevron-down" size={16} />
    </button>
{/if}

<style>
    .native {
        appearance: none;
        padding-right: 12px;
    }
</style>
