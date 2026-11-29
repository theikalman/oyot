<script lang="ts">
    import { toasts, type Toast } from '$lib/services/toast';
    import Icon, { type IconName } from './Icon.svelte';

    // The design's toast: a dark pill at the foot of the page, the words and,
    // where there is one, what can be done about them, such as Undo. Centred
    // over the page rather than tucked in a corner, and above a phone's tab
    // bar.

    const ICONS: Record<Toast['type'], IconName> = {
        success: 'check',
        error: 'x',
        warning: 'info',
        info: 'info',
    };
</script>

{#if $toasts.length > 0}
    <div class="toast-container">
        {#each $toasts as toast (toast.id)}
            <div
                class="toast {toast.type}"
                role={toast.type === 'error' || toast.type === 'warning' ? 'alert' : 'status'}
            >
                <span class="toast-icon"><Icon name={ICONS[toast.type]} size={16} /></span>
                <span class="toast-message">{toast.message}</span>
                {#if toast.action}
                    <button class="toast-action" onclick={() => toasts.act(toast)}>
                        {toast.action.label}
                    </button>
                {/if}
                <button
                    class="toast-close"
                    onclick={() => toasts.remove(toast.id)}
                    aria-label="Close notification"
                >
                    <Icon name="x" size={14} />
                </button>
            </div>
        {/each}
    </div>
{/if}

<style>
    .toast-container {
        position: fixed;
        left: 50%;
        bottom: calc(28px + var(--safe-bottom));
        transform: translateX(-50%);
        z-index: 9999;
        display: flex;
        flex-direction: column-reverse;
        align-items: center;
        gap: 8px;
        width: max-content;
        max-width: calc(100vw - 32px);
        pointer-events: none;
    }

    /* Above the tab bar, which floats over the foot of a phone's page. */
    @media (max-width: 699px) {
        .toast-container {
            bottom: calc(var(--safe-bottom) + 92px);
        }
    }

    .toast {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 44px;
        max-width: 520px;
        padding: 6px 6px 6px 14px;
        border-radius: var(--radius-lg);
        background: var(--tip-bg);
        color: var(--tip-text);
        font-size: 13.5px;
        font-weight: 500;
        line-height: 19px;
        box-shadow: 0 14px 34px -10px rgba(0, 0, 0, 0.45);
        pointer-events: all;
        animation: rise 0.18s ease-out;
    }

    @keyframes rise {
        from {
            transform: translateY(8px);
            opacity: 0;
        }
    }

    @media (prefers-reduced-motion: reduce) {
        .toast {
            animation: none;
        }
    }

    .toast-icon {
        display: grid;
        flex-shrink: 0;
        opacity: 0.8;
    }

    .toast-message {
        flex: 1;
        min-width: 0;
        padding: 6px 0;
    }

    .toast-action,
    .toast-close {
        flex-shrink: 0;
        height: 32px;
        border: none;
        border-radius: var(--radius-md);
        background: transparent;
        color: inherit;
        cursor: pointer;
    }

    .toast-action {
        padding: 0 10px;
        font-size: 13.5px;
        font-weight: 600;
        text-decoration: underline;
        text-underline-offset: 3px;
    }

    .toast-close {
        width: 32px;
        display: grid;
        place-items: center;
        padding: 0;
        opacity: 0.65;
    }

    .toast-action:hover,
    .toast-close:hover {
        background: color-mix(in srgb, currentColor 12%, transparent);
        opacity: 1;
    }
</style>
