<script lang="ts">
    import SettingsShell from '$lib/components/SettingsShell.svelte';
    import { onMount } from 'svelte';
    import { listen } from '@tauri-apps/api/event';
    import { formatLastSync } from '$lib/stores/sync';
    import { toasts } from '$lib/services/toast';
    import { BackupProviderCard, BackupScheduleCard, ImportBackupDialog } from '$lib/settings';
    import { noteData } from '$lib/settings/noteData.svelte';
    import { backupNeedsAttention } from '$lib/backup/health';
    import Icon from '$lib/components/Icon.svelte';
    import { onDestroy } from 'svelte';
    import {
        BACKUP_STATUS_EVENT,
        backUpToFile,
        closeBackup,
        describeNextRun,
        getBackupSchedule,
        getBackupStatus,
        groupHistory,
        importBackup,
        listBackupHistory,
        listProviders,
        openBackupFile,
        planBackupImport,
        type BackupImportResult,
        type BackupPreview,
        type BackupProvider,
        type BackupRecord,
        type BackupStatus,
        type HistoryEntry,
        type ImportPlan,
        type ScheduleView,
    } from '$lib/backup';

    // Rows fetched to make the list from. A failing schedule adds a row an
    // hour, which the list folds into one entry, so it needs more rows than
    // it shows.
    const HISTORY_ROWS = 100;
    const HISTORY_ENTRIES = 10;

    let status = $state<BackupStatus | null>(null);
    let history = $state<HistoryEntry[]>([]);
    let schedule = $state<ScheduleView | null>(null);
    // Counts the history's changes, for what has to be read again after any
    // of them: a provider's list changes when a backup lands there, and again
    // when older ones are pruned, which records no new backup.
    let historyRevision = $state(0);
    // What "next backup tomorrow at 02:00" is measured from, kept current
    // while the page is open.
    let now = $state(Date.now());
    // Remote destinations this build can use. Empty in a build without
    // credentials for any, which shows nothing about them (ADR 0025).
    let providers = $state<BackupProvider[]>([]);

    let backingUp = $state(false);
    let opening = $state(false);
    let preview = $state<BackupPreview | null>(null);
    let plan = $state<ImportPlan | null>(null);
    let progress = $state<{ done: number; total: number } | null>(null);

    // One thing at a time: a backup and an import both read the whole library.
    let busy = $derived(backingUp || opening || preview !== null || status?.running === true);

    // A failure since the last good backup is shown beside it: the last good
    // backup is still the one the user can rely on, and the failure is why
    // there is not a newer one.
    let lastFailure = $derived(
        status?.latestAttempt?.status === 'failed' ? status.latestAttempt : null,
    );
    // A scheduled check since the last backup that found nothing new: the
    // last backup is older, but still everything (ADR 0026).
    let lastCheck = $derived(
        status?.latestAttempt?.status === 'skipped' ? status.latestAttempt : null,
    );
    // Not while one is running: "due, and starts within a few minutes" is
    // the backup already under way.
    let nextRun = $derived(schedule && !status?.running ? describeNextRun(schedule, now) : null);
    let scheduleTrouble = $derived(
        schedule !== null && (schedule.paused !== null || schedule.failures > 0),
    );

    // The card at the top: in the warning colours while there is no backup
    // to rely on, or the last one failed, or the schedule has stopped.
    let warn = $derived(backupNeedsAttention(status, schedule));

    // Where imported notes went is not on this page, so an import of notes
    // ends there, unless the user has gone elsewhere since.
    let here = true;
    onDestroy(() => (here = false));

    async function refresh() {
        try {
            const [latest, rows] = await Promise.all([
                getBackupStatus(),
                listBackupHistory(HISTORY_ROWS),
            ]);
            status = latest;
            history = groupHistory(rows, HISTORY_ENTRIES);
        } catch (error) {
            console.error('Failed to load the backup history:', error);
        }
        try {
            schedule = await getBackupSchedule();
        } catch (error) {
            console.error('Failed to load the backup schedule:', error);
        }
    }

    async function refreshProviders() {
        try {
            providers = await listProviders();
        } catch (error) {
            console.error('Failed to load the backup providers:', error);
        }
    }

    function handleProvidersChanged() {
        void refreshProviders();
        void refresh();
    }

    onMount(() => {
        void refresh();
        void refreshProviders();
        const tick = setInterval(() => (now = Date.now()), 30_000);

        // Registered asynchronously, so a page left before it resolves has to
        // unregister it itself.
        let left = false;
        let unlisten: (() => void) | null = null;
        // The providers too: a scheduled backup that finds its account's
        // access revoked forgets the link, and the card should say so.
        listen(BACKUP_STATUS_EVENT, () => {
            historyRevision++;
            handleProvidersChanged();
        })
            .then((fn) => {
                if (left) fn();
                else unlisten = fn;
            })
            .catch((e) => console.warn('[backup] status events unavailable:', e));

        return () => {
            left = true;
            clearInterval(tick);
            unlisten?.();
            // Leaving with a backup open but not imported: close it, so its
            // staged copy does not wait for the next start to be removed.
            if (preview && !progress) void closeBackup(preview);
        };
    });

    async function handleBackUp() {
        if (busy) return;
        backingUp = true;
        try {
            const result = await backUpToFile();
            // Null means the user closed the dialog; nothing to report.
            if (!result) return;

            toasts.success(
                `Backed up ${plural(result.documentCount, 'note')} and ` +
                    `${plural(result.attachmentCount, 'image')} to ${result.fileName}`,
            );
            // Both are partial backups, and the user is the only one who can
            // tell whether that matters.
            if (result.skippedAttachments > 0) {
                toasts.warning(
                    `${plural(result.skippedAttachments, 'image')} could not be included: ` +
                        'the files are missing or have not reached this device yet.',
                );
            }
            if (result.skippedDocuments.length > 0) {
                toasts.warning(
                    `Could not include the contents of ${result.skippedDocuments.join(', ')}.`,
                );
            }
        } catch (error) {
            console.error('Failed to back up:', error);
            toasts.error(`Backup failed: ${message(error)}`);
        } finally {
            backingUp = false;
            void refresh();
        }
    }

    async function handleOpen() {
        if (busy) return;
        opening = true;
        let opened: BackupPreview | null = null;
        try {
            opened = await openBackupFile();
            if (!opened) return;
            plan = await planBackupImport(opened);
            preview = opened;
        } catch (error) {
            console.error('Failed to open the backup:', error);
            toasts.error(`Could not open the backup: ${message(error)}`);
            if (opened) void closeBackup(opened);
        } finally {
            opening = false;
        }
    }

    // A backup downloaded from a provider, already checked: from here it is
    // the same as a file picked from disk.
    async function handleOpened(opened: BackupPreview) {
        try {
            plan = await planBackupImport(opened);
            preview = opened;
        } catch (error) {
            console.error('Failed to open the backup:', error);
            toasts.error(`Could not open the backup: ${message(error)}`);
            void closeBackup(opened);
        }
    }

    async function handleImport() {
        if (!preview || !plan || progress) return;
        const opened = preview;
        progress = { done: 0, total: 0 };
        try {
            const result = await importBackup(opened, plan, (done, total) => {
                progress = { done, total };
            });
            toasts.success(summarize(result));
            if (result.failedTitles.length > 0) {
                toasts.warning(`Could not import ${result.failedTitles.join(', ')}.`);
            }
            if (result.imagesFailed > 0) {
                toasts.warning(`${plural(result.imagesFailed, 'image')} could not be imported.`);
            }
        } catch (error) {
            console.error('Failed to import the backup:', error);
            toasts.error(`Import failed: ${message(error)}`);
        } finally {
            progress = null;
            preview = null;
            plan = null;
        }
    }

    function handleCancel() {
        if (preview) void closeBackup(preview);
        preview = null;
        plan = null;
    }

    function summarize(result: BackupImportResult): string {
        const parts: string[] = [];
        if (result.added > 0) parts.push(plural(result.added, 'new note'));
        if (result.restored > 0) parts.push(`${plural(result.restored, 'note')} brought back`);
        if (result.changed > 0) parts.push(`${plural(result.changed, 'note')} updated`);
        if (result.imagesImported > 0) parts.push(plural(result.imagesImported, 'new image'));
        if (parts.length === 0) return 'Nothing new: everything in the backup was already here.';
        return `Imported the backup: ${parts.join(', ')}.`;
    }

    function describe(record: BackupRecord): string {
        const parts = [
            plural(record.documentCount ?? 0, 'note'),
            plural(record.attachmentCount ?? 0, 'image'),
        ];
        if (record.sizeBytes !== null) parts.push(formatSize(record.sizeBytes));
        // A scheduled backup has nobody to tell when it is made, so what it
        // had to leave out is said here, wherever it is described.
        if (record.skippedAttachments) {
            parts.push(`${plural(record.skippedAttachments, 'image')} left out`);
        }
        if (record.skippedDocuments) {
            parts.push(`${plural(record.skippedDocuments, 'note')} left out`);
        }
        return parts.join(', ');
    }

    function outcome(entry: HistoryEntry): string {
        const { record } = entry;
        const when = record.scheduled ? 'Scheduled • ' : '';
        if (entry.failedTimes > 1) {
            return `${when}Failed ${entry.failedTimes} times: ${record.error ?? 'unknown error'}`;
        }
        return when + outcomeOf(record);
    }

    function outcomeOf(record: BackupRecord): string {
        switch (record.status) {
            case 'success':
                return describe(record);
            case 'failed':
                return `Failed: ${record.error ?? 'unknown error'}`;
            case 'running':
                return 'In progress';
            case 'skipped':
                return 'Nothing had changed';
        }
    }

    // "3h ago" as a sentence continues, rather than as a label starts.
    function ago(at: number): string {
        const text = formatLastSync(at);
        return text.charAt(0).toLowerCase() + text.slice(1);
    }

    function fullDate(at: number): string {
        return new Date(at).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
    }

    function formatSize(bytes: number): string {
        if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
        if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
        return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
    }

    function plural(count: number, noun: string): string {
        return `${count} ${noun}${count === 1 ? '' : 's'}`;
    }

    // A Tauri command rejects with a string, not an Error.
    function message(error: unknown): string {
        if (typeof error === 'string') return error;
        return error instanceof Error ? error.message : 'unknown error';
    }
</script>

<SettingsShell
    title="Backup"
    description="A copy of every note, journal and image, kept somewhere other than your devices"
>
    <section class="status card" class:warn aria-label="Last backup">
        <span class="icon-tile big"><Icon name={warn ? 'alert' : 'shield-check'} size={22} /></span>
        <div class="grow">
            {#if status === null}
                <div class="when">…</div>
            {:else if status.lastSuccess}
                {@const last = status.lastSuccess}
                <div class="when" title={fullDate(last.finishedAt ?? last.startedAt)}>
                    Last backup {ago(last.finishedAt ?? last.startedAt)}
                </div>
                <div class="detail">{describe(last)} • {last.destinationLabel}</div>
            {:else}
                <div class="when">No backup yet</div>
                <div class="detail">
                    Everything is only on your devices. A backup keeps a copy somewhere else.
                </div>
            {/if}
            {#if status?.running}
                <div class="detail running">Backing up now…</div>
            {:else if lastFailure}
                <div class="detail failed">
                    The last attempt, {ago(lastFailure.startedAt)}, failed: {lastFailure.error ??
                        'unknown error'}
                </div>
            {:else if lastCheck}
                <div class="detail">
                    Checked {ago(lastCheck.startedAt)}: nothing has changed since.
                </div>
            {/if}
            {#if nextRun}
                <div class="detail next" class:trouble={scheduleTrouble}>{nextRun}</div>
            {/if}
        </div>
        <button
            class="btn primary lg"
            onclick={handleBackUp}
            disabled={busy}
            aria-label="Back up now, to a file"
            title="Every note, journal and image in one file, saved wherever you choose"
        >
            <Icon name="download" size={16} />{backingUp ? 'Backing up…' : 'Back up now'}
        </button>
    </section>

    {#each providers as provider (provider.id)}
        <BackupProviderCard
            {provider}
            {busy}
            onChanged={handleProvidersChanged}
            onOpened={handleOpened}
            {historyRevision}
        />
    {/each}

    {#if schedule}
        <BackupScheduleCard {schedule} {providers} onChanged={(changed) => (schedule = changed)} />
    {/if}

    <section class="group">
        <h2 class="set-h">Restore</h2>
        <div class="card">
            <div class="srow">
                <span class="icon-tile"><Icon name="upload" size={18} /></span>
                <div class="grow">
                    <div class="lbl">Import a backup</div>
                    <div class="desc">
                        Merges a backup file into this device. Nothing here is removed.
                    </div>
                </div>
                <button class="btn" onclick={handleOpen} disabled={busy}>
                    {opening ? 'Checking…' : 'Import'}
                </button>
            </div>
        </div>
    </section>

    <section class="group">
        <h2 class="set-h">Markdown</h2>
        <div class="card">
            <div class="srow">
                <span class="icon-tile"><Icon name="notes" size={18} /></span>
                <div class="grow">
                    <div class="lbl">Export as Markdown</div>
                    <div class="desc">
                        Every note as a Markdown file, with its images, in a zip. For reading
                        elsewhere, not for restoring.
                    </div>
                </div>
                <button
                    class="btn"
                    onclick={() => void noteData.exportNotes()}
                    disabled={noteData.exporting}
                >
                    {noteData.exporting ? 'Exporting…' : 'Export'}
                </button>
            </div>
            <div class="srow">
                <span class="indent"></span>
                <div class="grow">
                    <div class="lbl">Import notes</div>
                    <div class="desc">
                        Make a note of each Markdown or HTML file you pick, exported from Oyot or
                        written anywhere else
                    </div>
                </div>
                <button
                    class="btn"
                    onclick={() => void noteData.importNotes(() => here)}
                    disabled={noteData.importing}
                >
                    {noteData.importLabel}
                </button>
            </div>
        </div>
    </section>

    <section class="group">
        <h2 class="set-h">History</h2>
        {#if history.length > 0}
            <div class="card">
                {#each history as entry (entry.record.id)}
                    {@const record = entry.record}
                    <div class="history-row">
                        <span
                            class="history-dot"
                            class:ok={record.status === 'success'}
                            class:failed={record.status === 'failed'}
                            aria-hidden="true"
                        ></span>
                        <div class="grow">
                            <div class="history-label">{record.destinationLabel}</div>
                            <div class="desc">
                                {fullDate(record.startedAt)} • {outcome(entry)}
                            </div>
                        </div>
                    </div>
                {/each}
            </div>
        {:else}
            <div class="card empty">
                <Icon name="history" size={22} />
                <div class="lbl">Nothing here yet</div>
                <div class="desc">
                    Each backup you make shows up here, with when it was made and where it went.
                </div>
            </div>
        {/if}
    </section>
</SettingsShell>

{#if preview && plan}
    <ImportBackupDialog
        {preview}
        {plan}
        {progress}
        onImport={handleImport}
        onCancel={handleCancel}
    />
{/if}

<style>
    .grow {
        flex: 1 1 200px;
        min-width: 0;
    }

    .indent {
        width: 36px;
        flex: none;
    }

    @media (max-width: 699px) {
        .indent {
            display: none;
        }
    }

    .status {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 12px 16px;
        padding: 20px;
    }

    .status.warn {
        background: var(--warn-bg);
        box-shadow: inset 0 0 0 1px var(--border-color);
    }

    .icon-tile.big {
        width: 44px;
        height: 44px;
        border-radius: 12px;
        background: var(--bg-raised);
        color: var(--status-ok);
        box-shadow: none;
    }

    .status:not(.warn) .icon-tile.big {
        background: var(--code-bg);
    }

    .status.warn .icon-tile.big {
        color: var(--warn-text);
    }

    .when {
        font-size: 17px;
        font-weight: 650;
        color: var(--text-primary);
    }

    .detail {
        margin-top: 2px;
        font-size: 13.5px;
        line-height: 19px;
        color: var(--text-muted);
        overflow-wrap: anywhere;
    }

    .status.warn .detail {
        color: var(--warn-text);
    }

    .detail.running,
    .detail.next.trouble {
        color: var(--status-pending);
    }

    .detail.failed {
        color: var(--error-text, var(--status-error));
    }

    .detail.next {
        margin-top: 6px;
        color: var(--text-secondary);
    }

    .empty {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 8px;
        padding: 28px;
        text-align: center;
        color: var(--text-muted);
    }

    .empty .desc {
        max-width: 380px;
    }

    .history-row {
        display: flex;
        align-items: flex-start;
        gap: 12px;
        padding: 12px 16px;
    }

    .history-row + .history-row {
        border-top: 1px solid var(--border-color);
    }

    .history-dot {
        flex-shrink: 0;
        width: 8px;
        height: 8px;
        margin-top: 6px;
        border-radius: 50%;
        background: var(--status-idle);
    }

    .history-dot.ok {
        background: var(--status-ok);
    }

    .history-dot.failed {
        background: var(--status-error);
    }

    .history-label {
        font-size: 14px;
        color: var(--text-primary);
        overflow-wrap: anywhere;
    }
</style>
