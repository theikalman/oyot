<script lang="ts">
    import { appStore, theme } from '$lib/stores/app';
    import { saveTheme } from '$lib/services/theme';
    import { toasts } from '$lib/services/toast';
    import { COLOR_SCHEMES, type ColorSchemeId } from '$lib/theme/schemes';
    import Icon from '$lib/components/Icon.svelte';

    // Applied at once and saved after, so the choice shows without waiting on
    // Rust; a save that fails leaves it applied for this run and says so.
    async function choose(id: ColorSchemeId) {
        if (id === $theme) return;
        appStore.setTheme(id);
        try {
            await saveTheme(id);
        } catch {
            toasts.error('Could not save the color scheme. It will go back on the next start.');
        }
    }
</script>

<div class="picker" role="radiogroup" aria-label="Color scheme">
    {#each COLOR_SCHEMES as scheme (scheme.id)}
        <label class="option" class:selected={$theme === scheme.id}>
            <input
                type="radio"
                name="color-scheme"
                value={scheme.id}
                checked={$theme === scheme.id}
                onchange={() => choose(scheme.id)}
            />
            <!-- Drawn in the scheme's own colours: its block in schemes.css
                 applies to any element carrying it. -->
            <span class="preview" data-scheme={scheme.id} aria-hidden="true">
                <span class="pv-sb"><i class="a"></i><i></i><i></i><i></i></span>
                <span class="pv-sh">
                    <i class="t"></i>
                    <span class="pv-row"><i class="o"></i><i class="l"></i></span>
                    <span class="pv-row"><i class="o"></i><i class="l"></i></span>
                    <i class="b"></i>
                </span>
            </span>
            <span class="option-label">
                <span class="option-name">{scheme.family} {scheme.name}</span>
                <span class="option-appearance">
                    {scheme.appearance === 'light' ? 'Light' : 'Dark'}
                </span>
            </span>
            {#if $theme === scheme.id}
                <span class="check" aria-hidden="true"><Icon name="check" size={12} /></span>
            {/if}
        </label>
    {/each}
</div>

<style>
    .picker {
        display: grid;
        grid-template-columns: repeat(3, minmax(0, 1fr));
        gap: 12px;
    }

    @media (max-width: 899px) {
        .picker {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
    }

    .option {
        position: relative;
        display: flex;
        flex-direction: column;
        gap: 8px;
        padding: 7px;
        border-radius: 14px;
        background: var(--bg-raised);
        box-shadow: 0 0 0 1px var(--border-color);
        cursor: pointer;
    }

    @media (hover: hover) {
        .option:hover {
            box-shadow: 0 0 0 1px var(--border-light);
        }
    }

    .option.selected {
        box-shadow: 0 0 0 2px var(--accent-color);
    }

    /* The radio itself is not drawn, the card is, but it stays in the page
       so arrow keys move between schemes and a screen reader reads them as
       one choice. */
    .option input {
        position: absolute;
        opacity: 0;
        width: 1px;
        height: 1px;
        margin: 0;
    }

    .option:has(input:focus-visible) {
        outline: 2px solid var(--accent-color);
        outline-offset: 2px;
    }

    .preview {
        display: flex;
        gap: 5px;
        height: 86px;
        padding: 6px;
        border-radius: 9px;
        overflow: hidden;
        background: var(--bg-secondary);
    }

    .preview i {
        display: block;
        height: 5px;
        border-radius: 3px;
        background: var(--border-light);
    }

    .pv-sb {
        width: 26%;
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 4px 2px;
    }

    .pv-sb i.a {
        width: 60%;
        height: 7px;
        margin-bottom: 2px;
        background: var(--accent-color);
    }

    .pv-sh {
        flex: 1;
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 8px;
        border-radius: 6px;
        background: var(--bg-primary);
        box-shadow: var(--shadow-sheet);
    }

    .pv-sh i.t {
        width: 55%;
        height: 7px;
        background: var(--text-primary);
    }

    .pv-row {
        display: flex;
        align-items: center;
        gap: 4px;
    }

    .pv-row i.o {
        width: 7px;
        height: 7px;
        border-radius: 2px;
        background: transparent;
        box-shadow: inset 0 0 0 1.5px var(--todo-open);
    }

    .pv-row i.l {
        flex: 1;
    }

    .pv-sh i.b {
        width: 36%;
        height: 9px;
        margin-top: auto;
        background: var(--accent-color);
    }

    .option-label {
        display: flex;
        justify-content: space-between;
        align-items: baseline;
        gap: 6px;
        padding: 0 4px 2px;
    }

    .option-name {
        font-size: 13px;
        font-weight: 550;
        color: var(--text-primary);
    }

    .option-appearance {
        font-size: 11.5px;
        color: var(--text-muted);
    }

    .check {
        position: absolute;
        top: 12px;
        right: 12px;
        display: grid;
        place-items: center;
        width: 20px;
        height: 20px;
        border-radius: 50%;
        background: var(--accent-color);
        color: var(--on-accent);
        box-shadow: 0 0 0 2px var(--bg-raised);
    }

    .check :global(.icon) {
        stroke-width: 3;
    }
</style>
