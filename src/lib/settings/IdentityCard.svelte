<script lang="ts">
    import QRCode from 'qrcode';
    import type { UserIdentity } from '$lib/stores/sync';
    import { viewport } from '$lib/utils/viewport.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import ActionSheet from '$lib/components/ActionSheet.svelte';

    interface Props {
        identity: UserIdentity | null;
        onCopy: () => void;
        copySuccess: boolean;
        onRename: (displayName: string) => Promise<void>;
        /** Scan another device's code to pair with it, where there is a camera to. */
        onScan?: () => void;
    }

    let { identity, onCopy, copySuccess, onRename, onScan }: Props = $props();

    // The ID cut in the middle, as the design writes it: enough of each end
    // to tell two apart, all of it copied.
    function shortId(id: string): string {
        return id.length > 20 ? `${id.slice(0, 8)} ··· ${id.slice(-8)}` : id;
    }

    let showQrCode = $state(false);
    let qrImageUrl = $state<string | null>(null);

    // The name a paired device shows for this one. On Android the default is
    // "Device-a1b2c3d4", because gethostname() there returns "localhost", so
    // without this the user is stuck with an opaque string forever.
    let isRenaming = $state(false);
    let nameInput = $state('');
    let renameError = $state<string | null>(null);

    function startRename() {
        nameInput = identity?.display_name ?? '';
        renameError = null;
        isRenaming = true;
    }

    function cancelRename() {
        isRenaming = false;
        renameError = null;
    }

    async function commitRename() {
        const name = nameInput.trim();
        if (!name) {
            renameError = 'Enter a name';
            return;
        }
        if (name === identity?.display_name) {
            isRenaming = false;
            return;
        }
        try {
            await onRename(name);
            isRenaming = false;
        } catch (e) {
            renameError = 'Could not save the name';
            console.error('[IdentityCard] rename failed:', e);
        }
    }

    function handleNameKeydown(event: KeyboardEvent) {
        if (event.key === 'Enter') commitRename();
        if (event.key === 'Escape') cancelRename();
    }

    $effect(() => {
        if (identity?.node_id && showQrCode) {
            QRCode.toDataURL(identity.node_id, {
                width: 200,
                margin: 2,
                color: { dark: '#333333', light: '#ffffff' },
            })
                .then((url) => {
                    qrImageUrl = url;
                })
                .catch(() => {
                    qrImageUrl = null;
                });
        }
    });
</script>

{#snippet qr()}
    {#if qrImageUrl}
        <div class="qr-code-container">
            <img src={qrImageUrl} alt="QR code of this device's Node ID" class="qr-code" />
        </div>
    {/if}
{/snippet}

<section class="section">
    {#if identity}
        <div class="card identity">
            <div class="top">
                <span class="icon-tile accent big"
                    ><Icon name={viewport.phone ? 'note' : 'sync'} size={22} /></span
                >
                <div class="who">
                    {#if isRenaming}
                        <div class="rename">
                            <input
                                class="field-input"
                                bind:value={nameInput}
                                onkeydown={handleNameKeydown}
                                placeholder="Device name"
                                aria-label="Device name"
                            />
                            <button class="btn primary" onclick={commitRename}>Save</button>
                            <button class="btn ghost" onclick={cancelRename}>Cancel</button>
                        </div>
                    {:else}
                        <div class="name-row">
                            <span class="device-name">{identity.display_name}</span>
                            <span class="badge">This device</span>
                        </div>
                    {/if}
                    {#if renameError}
                        <p class="rename-error">{renameError}</p>
                    {/if}
                    <div class="id-row">
                        <span class="id-label">Node ID</span>
                        <span class="mono id" title={identity.node_id}
                            >{shortId(identity.node_id)}</span
                        >
                        <button class="btn ghost small" onclick={onCopy}>
                            <Icon name={copySuccess ? 'check' : 'copy'} size={14} />{copySuccess
                                ? 'Copied'
                                : 'Copy'}
                        </button>
                        {#if !viewport.phone}
                            <button
                                class="btn ghost small"
                                onclick={() => (showQrCode = !showQrCode)}
                                aria-expanded={showQrCode}
                            >
                                <Icon name="qr" size={14} />{showQrCode
                                    ? 'Hide QR code'
                                    : 'QR code'}
                            </button>
                        {/if}
                    </div>
                    <div class="id-row user">
                        <span class="id-label">User ID</span>
                        <span class="mono id" title={identity.user_id}
                            >{shortId(identity.user_id)}</span
                        >
                    </div>
                </div>
                {#if !isRenaming}
                    <button class="btn rename-btn" onclick={startRename}>Rename</button>
                {/if}
            </div>
            {#if viewport.phone}
                <div class="phone-actions">
                    {#if onScan}
                        <button class="btn primary lg" onclick={onScan}>
                            <Icon name="qr" size={18} />Scan to pair
                        </button>
                    {/if}
                    <button class="btn lg" onclick={() => (showQrCode = true)}>
                        <Icon name="qr" size={18} />My QR code
                    </button>
                </div>
            {:else if showQrCode}
                {@render qr()}
            {/if}
            <p class="hint">
                Another device pairs with this one by its Node ID, or by scanning its QR code.
            </p>
        </div>
        {#if viewport.phone && showQrCode}
            <ActionSheet label="My QR code" onClose={() => (showQrCode = false)}>
                <div class="sheet-qr">
                    <strong>{identity.display_name}</strong>
                    {@render qr()}
                    <span class="mono id">{shortId(identity.node_id)}</span>
                </div>
            </ActionSheet>
        {/if}
    {:else}
        <div class="loading">Loading identity...</div>
    {/if}
</section>

<style>
    .identity {
        padding: 18px;
        margin-bottom: 32px;
    }

    .top {
        display: flex;
        align-items: flex-start;
        gap: 16px;
    }

    .icon-tile.big {
        width: 48px;
        height: 48px;
        border-radius: 13px;
    }

    .who {
        flex: 1;
        min-width: 0;
    }

    .name-row {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px;
    }

    .device-name {
        font-size: 17px;
        font-weight: 650;
        overflow-wrap: anywhere;
    }

    .rename {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .rename .field-input {
        min-width: 0;
        flex: 1 1 160px;
    }

    .rename-error {
        margin: 6px 0 0;
        font-size: 13px;
        color: var(--error-text);
    }

    .id-row {
        display: flex;
        align-items: center;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 10px;
    }

    .id-row.user {
        margin-top: 4px;
    }

    .id-label {
        width: 58px;
        font-size: 12px;
        color: var(--text-muted);
    }

    .id {
        font-family: var(--font-mono);
        font-size: 12.5px;
        color: var(--text-secondary);
    }

    .btn.small {
        height: 26px;
        padding: 0 8px;
        font-size: 12.5px;
    }

    .rename-btn {
        flex-shrink: 0;
    }

    .phone-actions {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(0, 1fr));
        gap: 8px;
        margin-top: 14px;
    }

    .phone-actions .btn {
        height: 44px;
    }

    .hint {
        margin: 12px 0 0;
        font-size: 13px;
        color: var(--text-muted);
    }

    .qr-code-container {
        display: flex;
        justify-content: center;
        margin-top: 14px;
    }

    .qr-code {
        width: 200px;
        height: 200px;
        border-radius: var(--radius-md);
    }

    .sheet-qr {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 0 20px 8px;
    }

    .loading {
        padding: 16px 0;
        color: var(--text-muted);
    }

    @media (max-width: 699px) {
        .top {
            align-items: center;
        }

        .id-row.user {
            display: none;
        }
    }
</style>
