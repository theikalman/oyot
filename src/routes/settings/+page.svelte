<script lang="ts">
    import SettingsShell from '$lib/components/SettingsShell.svelte';
    import Select from '$lib/components/Select.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import {
        getDesktopSettings,
        setKeepRunning,
        setStartAtLogin,
        trayPlace,
        type DesktopSettings,
    } from '$lib/desktop';
    import { toasts } from '$lib/services/toast';
    import ColorSchemePicker from '$lib/settings/ColorSchemePicker.svelte';
    import { noteData } from '$lib/settings/noteData.svelte';
    import { backupHealth } from '$lib/backup/health.svelte';
    import {
        claudeCodeCommand,
        claudeDesktopConfig,
        connectedLine,
        getMcpSettings,
        launchLine,
        setMcpAccess,
        type McpAccess,
        type McpSettings,
    } from '$lib/mcp/settings';
    import { onDestroy, onMount } from 'svelte';
    import { identity } from '$lib/stores/sync';
    import { viewport } from '$lib/utils/viewport.svelte';
    import PhoneSettings from './PhoneSettings.svelte';

    // Closing to the tray and starting at login (ADR 0030). Null until read,
    // and the section stays hidden on a phone, where neither applies.
    let desktop = $state<DesktopSettings | null>(null);
    let place = $state('the system tray');
    let savingDesktop = $state(false);

    async function toggleKeepRunning() {
        if (!desktop || savingDesktop) return;
        const keepRunning = !desktop.keepRunning;
        savingDesktop = true;
        try {
            await setKeepRunning(keepRunning);
            desktop = { ...desktop, keepRunning };
        } catch (error) {
            console.error('Failed to change keeping Oyot running:', error);
            toasts.error(`Could not change that: ${message(error)}`);
        } finally {
            savingDesktop = false;
        }
    }

    async function toggleStartAtLogin() {
        if (!desktop || savingDesktop) return;
        const wanted = !desktop.startAtLogin;
        savingDesktop = true;
        try {
            // What the OS now has, which may not be what was asked for.
            const startAtLogin = await setStartAtLogin(wanted);
            desktop = { ...desktop, startAtLogin };
        } catch (error) {
            console.error('Failed to change starting at login:', error);
            toasts.error(`Could not change that: ${message(error)}`);
        } finally {
            savingDesktop = false;
        }
    }

    // AI assistants over MCP (ADR 0037). Desktop only, like the section above.
    const ACCESS_OPTIONS = [
        { value: 'off', label: 'Off' },
        { value: 'read_only', label: 'Read only' },
        { value: 'read_write', label: 'Read and write' },
    ] as const satisfies readonly { value: McpAccess; label: string }[];

    let mcp = $state<McpSettings | null>(null);
    let access = $state<McpAccess>('off');
    let savingMcp = $state(false);
    let showHowTo = $state(false);

    async function changeAccess(wanted: McpAccess) {
        const before = mcp?.access ?? 'off';
        savingMcp = true;
        try {
            await setMcpAccess(wanted);
            if (mcp) mcp = { ...mcp, access: wanted };
        } catch (error) {
            console.error('Failed to change AI assistant access:', error);
            toasts.error(`Could not change that: ${message(error)}`);
            access = before;
        } finally {
            savingMcp = false;
        }
    }

    function readMcp(settings: McpSettings) {
        mcp = settings;
        if (!savingMcp) access = settings.access;
    }

    async function copy(text: string) {
        try {
            await navigator.clipboard.writeText(text);
            toasts.success('Copied');
        } catch (error) {
            console.error('Failed to copy:', error);
            toasts.error('Could not copy it');
        }
    }

    // How many assistants are connected changes while the page is open,
    // as they come and go, so it is read again every few seconds.
    onMount(() => {
        const timer = setInterval(() => {
            if (!mcp) return;
            getMcpSettings()
                .then(readMcp)
                .catch(() => {});
        }, 5000);
        return () => clearInterval(timer);
    });

    onMount(() => {
        getMcpSettings()
            .then(readMcp)
            .catch(() => (mcp = null));
        getDesktopSettings()
            .then((settings) => (desktop = settings))
            .catch((error) => console.error('Failed to load the desktop settings:', error));
        void trayPlace().then((name) => (place = name));
    });

    // Where imported notes went is not on this page, so the import ends
    // there, unless the user has gone elsewhere since.
    let here = true;
    onDestroy(() => (here = false));

    // A Tauri command rejects with a string, not an Error.
    function message(error: unknown): string {
        if (typeof error === 'string') return error;
        return error instanceof Error ? error.message : 'unknown error';
    }
</script>

<SettingsShell
    title="General"
    description="How Oyot looks and behaves on this device"
    phoneTitle="Settings"
    phoneDescription={$identity?.display_name ? `On ${$identity.display_name}` : undefined}
>
    {#if viewport.phone}
        <PhoneSettings
            backupLabel={backupHealth.status ? backupHealth.summary : ''}
            backupWarn={backupHealth.warn}
            exporting={noteData.exporting}
            importLabel={noteData.importLabel}
            importing={noteData.importing}
            onExport={() => void noteData.exportNotes()}
            onImport={() => void noteData.importNotes(() => here)}
        />
    {:else}
        <section class="group">
            <h2 class="set-h">Color scheme</h2>
            <div class="card schemes"><ColorSchemePicker /></div>
        </section>

        {#if desktop?.supported}
            <section class="group">
                <h2 class="set-h">Desktop</h2>
                <div class="card">
                    <div class="srow">
                        <div class="grow">
                            <div class="lbl">Keep Oyot running when the window is closed</div>
                            <div class="desc">
                                Your notes keep syncing. Quit Oyot from its icon in {place}.
                            </div>
                        </div>
                        <button
                            class="switch"
                            class:on={desktop.keepRunning}
                            role="switch"
                            aria-checked={desktop.keepRunning}
                            aria-label="Keep Oyot running when the window is closed"
                            disabled={savingDesktop}
                            onclick={toggleKeepRunning}
                        ></button>
                    </div>
                    <div class="srow">
                        <div class="grow">
                            <div class="lbl">Start Oyot when you log in</div>
                            <div class="desc">It starts in {place}, without opening a window.</div>
                        </div>
                        <button
                            class="switch"
                            class:on={desktop.startAtLogin}
                            role="switch"
                            aria-checked={desktop.startAtLogin}
                            aria-label="Start Oyot when you log in"
                            disabled={savingDesktop}
                            onclick={toggleStartAtLogin}
                        ></button>
                    </div>
                </div>
            </section>
        {/if}

        {#if desktop?.supported && mcp}
            <section class="group">
                <h2 class="set-h">AI assistants</h2>
                <div class="card">
                    <div class="srow">
                        <span class="icon-tile accent"><Icon name="sparkles" size={18} /></span>
                        <div class="grow">
                            <div class="lbl">Let AI assistants use your notes</div>
                            <div class="desc">
                                Assistants on this computer, such as Claude Desktop, can search and
                                read your notes and todos. With Read and write they can also add to
                                and change them. They can never delete a note.
                            </div>
                        </div>
                        <Select
                            bind:value={access}
                            options={ACCESS_OPTIONS}
                            label="Let AI assistants use your notes"
                            onchange={changeAccess}
                            disabled={savingMcp}
                        />
                    </div>
                    <div class="srow">
                        <span class="indent"></span>
                        <div class="grow">
                            <div class="lbl">Connected assistants</div>
                            <div class="desc">
                                {mcp.access === 'off'
                                    ? 'None can connect while this is Off.'
                                    : `${connectedLine(mcp.clients)} right now.`}
                            </div>
                        </div>
                        <button
                            class="btn ghost"
                            aria-expanded={showHowTo}
                            onclick={() => (showHowTo = !showHowTo)}
                        >
                            {showHowTo ? 'Hide how to connect' : 'How to connect one'}
                        </button>
                    </div>
                    {#if showHowTo}
                        <div class="srow top">
                            <span class="indent"></span>
                            <div class="grow">
                                <div class="lbl">Claude Desktop</div>
                                <div class="desc">
                                    In Claude Desktop, open Settings, then Developer, then Edit
                                    Config. Add this to the file, and restart Claude Desktop.
                                </div>
                                <pre class="cmd">{claudeDesktopConfig(mcp)}</pre>
                            </div>
                            <button class="btn" onclick={() => copy(claudeDesktopConfig(mcp!))}>
                                <Icon name="copy" size={14} />Copy
                            </button>
                        </div>
                        <div class="srow top">
                            <span class="indent"></span>
                            <div class="grow">
                                <div class="lbl">Claude Code</div>
                                <div class="desc">Run this once in a terminal.</div>
                                <code class="cmd">{claudeCodeCommand(mcp)}</code>
                            </div>
                            <button class="btn" onclick={() => copy(claudeCodeCommand(mcp!))}>
                                <Icon name="copy" size={14} />Copy
                            </button>
                        </div>
                        <div class="srow top">
                            <span class="indent"></span>
                            <div class="grow">
                                <div class="lbl">Another assistant</div>
                                <div class="desc">
                                    Give it this command to start, as a local MCP server.
                                </div>
                                <code class="cmd">{launchLine(mcp)}</code>
                            </div>
                            <button class="btn" onclick={() => copy(launchLine(mcp!))}>
                                <Icon name="copy" size={14} />Copy
                            </button>
                        </div>
                    {/if}
                </div>
            </section>
        {/if}
    {/if}
</SettingsShell>

<style>
    .schemes {
        padding: 16px;
    }

    .grow {
        flex: 1;
        min-width: 0;
    }

    .srow.top {
        align-items: flex-start;
    }

    .indent {
        width: 36px;
        flex: none;
    }

    .cmd {
        display: block;
        margin: 8px 0 0;
        padding: 8px 10px;
        border-radius: var(--radius-md);
        background: var(--code-bg);
        font-family: var(--font-mono, monospace);
        font-size: 12.5px;
        color: var(--text-secondary);
        white-space: pre-wrap;
        word-break: break-all;
    }

    .switch:disabled {
        opacity: 0.6;
        cursor: default;
    }
</style>
