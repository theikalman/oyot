<script lang="ts">
    import { isMobile } from '$lib/utils/platform';
    import SettingsShell from '$lib/components/SettingsShell.svelte';
    import { onMount } from 'svelte';
    import { invoke } from '@tauri-apps/api/core';
    import {
        syncStore,
        identity,
        pairedDevices,
        connectedPeers,
        pendingPairRequest,
        pairingState,
        lanStatus,
        lanPeers,
        listeningOnAnotherPort,
        deviceEndpoints,
        addressPeerIds,
        type UserIdentity,
        type DeviceEndpoint,
        type DevicePair,
        type ConnectedPeer,
        type PendingPairRequest,
        type PairingState,
        type LanStatus,
    } from '$lib/stores/sync';
    import {
        sendPairRequest,
        respondToPairRequest,
        disconnectPeer,
        reconnectPeer,
        saveEndpoint,
        forgetEndpoint,
        probeStoredAddresses,
        refreshSyncStatus,
    } from '$lib/sync';
    import { toasts } from '$lib/services/toast';
    import { IdentityCard } from '$lib/settings';
    import { LocalNetworkStatus } from '$lib/settings';
    import { BackgroundSyncCard } from '$lib/settings';
    import { PairDeviceForm } from '$lib/settings';
    import { ConnectedPeerList } from '$lib/settings';
    import { UnpairedAddressList } from '$lib/settings';
    import { PairingDialog } from '$lib/settings';
    import Modal from '$lib/components/Modal.svelte';

    let localIdentity: UserIdentity | null = $state(null);
    let paired = $state<DevicePair[]>([]);
    let connected = $state<ConnectedPeer[]>([]);
    let pending: PendingPairRequest | null = $state(null);
    let pairState = $state<PairingState>(null);
    let copySuccess = $state(false);
    let lanState = $state<LanStatus>('off');
    let nearby = $state(0);
    let portTaken = $state(false);
    let endpoints = $state<DeviceEndpoint[]>([]);
    let onStoredAddress = $state<Set<string>>(new Set());

    onMount(() => {
        const un1 = identity.subscribe((v) => {
            localIdentity = v;
        });
        const un4 = pairedDevices.subscribe((v) => {
            paired = v;
        });
        const un5 = connectedPeers.subscribe((v) => {
            connected = v;
        });
        const un6 = pendingPairRequest.subscribe((v) => {
            pending = v;
        });
        const un8 = pairingState.subscribe((v) => {
            pairState = v;
        });
        const un11 = lanStatus.subscribe((v) => {
            lanState = v;
        });
        const un12 = lanPeers.subscribe((v) => {
            nearby = v.length;
        });
        const un14 = listeningOnAnotherPort.subscribe((v) => {
            portTaken = v;
        });
        const un15 = deviceEndpoints.subscribe((v) => {
            endpoints = v;
        });
        const un16 = addressPeerIds.subscribe((v) => {
            onStoredAddress = v;
        });

        return () => {
            un1();
            un4();
            un5();
            un6();
            un8();
            un11();
            un12();
            un14();
            un15();
            un16();
        };
    });

    async function copyNodeId() {
        if (!localIdentity?.node_id) return;
        try {
            await navigator.clipboard.writeText(localIdentity.node_id);
            copySuccess = true;
            setTimeout(() => (copySuccess = false), 2000);
        } catch (e) {
            console.error('Failed to copy:', e);
        }
    }

    async function handleRename(displayName: string) {
        await invoke('set_display_name', { displayName });
        // Re-read rather than patching the store: Rust owns the identity, and
        // the name is what peers will be told on the next exchange.
        const updated = await invoke<UserIdentity>('get_identity');
        syncStore.setIdentity(updated);
    }

    async function handlePair(nodeId: string, address: string) {
        try {
            await sendPairRequest(nodeId, { address });
        } catch (e) {
            // Sending the request can fail outright: the device may have left
            // the network between rendering the form and pressing the button.
            // Rust knows why, so say what it said.
            console.error('Failed to send pair request:', e);
            toasts.error(
                e instanceof Error && e.message ? e.message : 'Could not send that pairing request',
            );
        }
    }

    async function handleAcceptPairRequest() {
        await respondToPairRequest(true);
    }

    async function handleDeclinePairRequest() {
        await respondToPairRequest(false);
    }

    async function handleDisconnect(roomId: string) {
        disconnectPeer(roomId);
    }

    async function handleReconnect(peerNodeId: string) {
        await reconnectPeer(peerNodeId);
    }

    // Unpairing means the two devices stop syncing and have to be paired again
    // by reading an id off one of them, so it is worth a question first.
    let removeTarget = $state<DevicePair | null>(null);

    function handleRemovePeer(peerNodeId: string) {
        removeTarget = paired.find((p) => p.peer_node_id === peerNodeId) ?? null;
    }

    async function confirmRemovePeer() {
        const target = removeTarget;
        if (!target) return;
        try {
            await invoke('remove_pair', { peerNodeId: target.peer_node_id });
            const updated = await invoke<DevicePair[]>('list_paired_devices');
            syncStore.setPairedDevices(updated);
            removeTarget = null;
        } catch (e) {
            console.error('Failed to remove pair:', e);
            toasts.error('Could not remove that device');
        }
    }

    // Deliberately lets the error out: the row that asked for this shows what
    // was wrong with the address next to the field it was typed in, which is
    // more use than a toast that has to name the device to make sense.
    async function handleAddEndpoint(nodeId: string, address: string) {
        const saved = await saveEndpoint(nodeId, address);
        toasts.success(`Added ${saved.host}:${saved.port}. Checking whether it answers…`);
    }

    async function handleCheckAddresses() {
        try {
            await probeStoredAddresses();
        } catch (e) {
            console.error('Failed to check stored addresses:', e);
            toasts.error('Could not check those addresses');
        }
    }

    // A pull down on a phone: ask every address again, and how sync stands.
    async function checkEveryDevice() {
        await Promise.all([handleCheckAddresses(), refreshSyncStatus().catch(() => {})]);
    }

    async function handleForgetEndpoint(nodeId: string, host: string, port: number) {
        try {
            await forgetEndpoint(nodeId, host, port);
        } catch (e) {
            console.error('Failed to remove address:', e);
            toasts.error('Could not remove that address');
        }
    }

    // Schema v3 replaced UUID device identity with an Ed25519 keypair and
    // cleared every stored pairing, because a pairing records a peer's node_id
    // and every node_id changed meaning. Say so once, rather than leaving the
    // user to notice their devices silently stopped syncing.
    const REPAIR_NOTICE_KEY = 'oyot.repairNoticeDismissed.v3';
    let showRepairNotice = $state(false);

    onMount(() => {
        try {
            showRepairNotice = localStorage.getItem(REPAIR_NOTICE_KEY) !== '1';
        } catch {
            // Private mode or blocked storage: showing it every time is the
            // safe failure, since the alternative is never showing it.
            showRepairNotice = true;
        }
    });

    function dismissRepairNotice() {
        showRepairNotice = false;
        try {
            localStorage.setItem(REPAIR_NOTICE_KEY, '1');
        } catch {
            /* nothing to do; it reappears next visit */
        }
    }

    // The form the phone's Scan to pair scans into.
    let pairForm = $state<ReturnType<typeof PairDeviceForm> | null>(null);
</script>

<SettingsShell
    title="Devices & sync"
    description="Oyot syncs straight between your devices. Nothing is sent to a server."
    onPull={checkEveryDevice}
    pullLabel="Checking every device"
>
    <div class="sync-page">
        {#if showRepairNotice && paired.length === 0}
            <div class="notice">
                <div class="notice-body">
                    <strong>Devices need pairing again</strong>
                    <p>
                        This version gives every device a cryptographic identity, so signaling
                        messages can be verified rather than taken on trust. Device IDs changed as a
                        result, and previous pairings no longer apply. Your notes are untouched.
                    </p>
                </div>
                <button class="notice-dismiss" onclick={dismissRepairNotice} aria-label="Dismiss">
                    Got it
                </button>
            </div>
        {/if}

        <IdentityCard
            identity={localIdentity}
            onCopy={copyNodeId}
            {copySuccess}
            onRename={handleRename}
            onScan={isMobile ? () => pairForm?.scan() : undefined}
        />

        <LocalNetworkStatus
            lanStatus={lanState}
            {nearby}
            {portTaken}
            remoteCount={onStoredAddress.size}
            anyStoredAddress={endpoints.length > 0}
            onCheckAddresses={handleCheckAddresses}
        />

        <BackgroundSyncCard />

        <PairDeviceForm
            bind:this={pairForm}
            pairingState={pairState}
            discovering={lanState === 'active'}
            onPair={handlePair}
        />

        <ConnectedPeerList
            pairedDevices={paired}
            connectedPeers={connected}
            {endpoints}
            {onStoredAddress}
            onDisconnect={handleDisconnect}
            onReconnect={handleReconnect}
            onRemove={handleRemovePeer}
            onAddAddress={handleAddEndpoint}
            onForgetAddress={handleForgetEndpoint}
        />

        <UnpairedAddressList
            {endpoints}
            pairedDevices={paired}
            reachable={onStoredAddress}
            onForget={handleForgetEndpoint}
        />

        {#if pending}
            <PairingDialog
                from={pending.from}
                displayName={pending.display_name}
                onAccept={handleAcceptPairRequest}
                onDecline={handleDeclinePairRequest}
            />
        {/if}

        {#if removeTarget}
            <Modal
                title={`Remove "${removeTarget.peer_display_name}"?`}
                onClose={() => (removeTarget = null)}
            >
                <p class="modal-note">
                    The two devices stop syncing. Pairing them again means reading one device's ID
                    off the other. Documents already synced are kept.
                </p>
                {#snippet actions()}
                    <button
                        class="btn-secondary"
                        data-secondary
                        onclick={() => (removeTarget = null)}
                    >
                        Cancel
                    </button>
                    <button class="btn-danger" onclick={confirmRemovePeer}>Remove</button>
                {/snippet}
            </Modal>
        {/if}
    </div>
</SettingsShell>

<style>
    .modal-note {
        margin: 0 0 20px 0;
        font-size: 13px;
        line-height: 1.6;
        color: var(--text-secondary);
    }
    .btn-secondary {
        padding: 8px 16px;
        background: transparent;
        color: var(--text-primary);
        border: 1px solid var(--border-color);
        border-radius: 6px;
        cursor: pointer;
        font-size: 14px;
    }
    .btn-danger {
        padding: 8px 16px;
        background: var(--status-error);
        color: var(--on-danger);
        border: none;
        border-radius: 6px;
        cursor: pointer;
        font-size: 14px;
    }

    .notice {
        display: flex;
        align-items: flex-start;
        gap: 12px;
        padding: 14px 16px;
        margin-bottom: 24px;
        background: var(--accent-bg);
        border: 1px solid var(--accent-color);
        border-radius: 8px;
    }
    .notice-body {
        flex: 1;
    }
    .notice-body strong {
        display: block;
        margin-bottom: 4px;
        color: var(--text-primary);
        font-size: 14px;
    }
    .notice-body p {
        margin: 0;
        color: var(--text-secondary);
        font-size: 13px;
        line-height: 1.5;
    }
    .notice-dismiss {
        flex-shrink: 0;
        padding: 6px 12px;
        background: transparent;
        color: var(--accent-color);
        border: 1px solid var(--accent-color);
        border-radius: 4px;
        cursor: pointer;
        font-size: 12px;
    }
    .notice-dismiss:hover {
        background: var(--accent-bg-hover);
    }
    .sync-page {
        display: block;
    }
</style>
