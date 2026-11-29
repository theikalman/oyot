<script lang="ts">
    import { toasts } from '$lib/services/toast';
    import Icon from '$lib/components/Icon.svelte';
    import Select from '$lib/components/Select.svelte';
    import {
        FOLDER,
        WEEKDAYS,
        chooseBackupFolder,
        dismissBackupSuggestion,
        fromTimeInput,
        setBackupSchedule,
        settingsOf,
        suggestion,
        toTimeInput,
        type BackupProvider,
        type Frequency,
        type ScheduleSettings,
        type ScheduleView,
    } from '$lib/backup';

    interface Props {
        schedule: ScheduleView;
        /** Every provider this build has, linked or not. */
        providers: BackupProvider[];
        /** The schedule changed; this is how it is now. */
        onChanged: (schedule: ScheduleView) => void;
    }

    let { schedule, providers, onChanged }: Props = $props();

    // Not a destination: the option that opens the folder dialog.
    const CHOOSE_FOLDER = 'choose-folder';

    let saving = $state(false);
    // Bumped when a change is refused or abandoned, so the controls redraw
    // from the schedule as it is rather than keep showing the refused value.
    let redraw = $state(0);

    let linked = $derived(providers.filter((p) => p.account !== null));
    let suggested = $derived(suggestion(schedule, providers));
    let on = $derived(schedule.frequency !== 'off');
    // Whether there is anywhere a schedule could send backups from this
    // device. A phone has no folder, so only a linked account.
    let possible = $derived(linked.length > 0 || schedule.foldersSupported);

    interface Choice {
        value: string;
        label: string;
        disabled?: boolean;
    }

    let destinations = $derived.by(() => {
        const choices: Choice[] = linked.map((p) => ({
            value: p.id,
            label: `${p.name} (${p.account?.email})`,
        }));
        if (schedule.foldersSupported && schedule.folderLabel) {
            choices.push({ value: FOLDER, label: `Folder: ${schedule.folderLabel}` });
        }
        // Where it points even when that cannot be used now, such as an
        // account that was unlinked, so the list does not pretend otherwise.
        const current = schedule.destination;
        if (current && !choices.some((c) => c.value === current)) {
            choices.unshift({
                value: current,
                label: schedule.destinationLabel ?? current,
                disabled: true,
            });
        }
        if (schedule.foldersSupported) {
            choices.push({
                value: CHOOSE_FOLDER,
                label: schedule.folderLabel ? 'Choose another folder…' : 'Choose a folder…',
            });
        }
        return choices;
    });

    // Saves go one after another, each built from the schedule as the one
    // before it left it. Two in flight at once would each send the other's
    // setting back as it was.
    let queue: Promise<void> = Promise.resolve();

    function save(change: Partial<ScheduleSettings>): Promise<void> {
        queue = queue.then(async () => {
            saving = true;
            try {
                onChanged(await setBackupSchedule({ ...settingsOf(schedule), ...change }));
            } catch (error) {
                toasts.error(`Could not save the schedule: ${message(error)}`);
                redraw++;
            } finally {
                saving = false;
            }
        });
        return queue;
    }

    /** Open the folder dialog. The folder becomes where scheduled backups go. */
    async function chooseFolder(): Promise<boolean> {
        saving = true;
        try {
            const chosen = await chooseBackupFolder();
            if (chosen) onChanged(chosen);
            return chosen !== null;
        } catch (error) {
            toasts.error(`Could not use that folder: ${message(error)}`);
            return false;
        } finally {
            saving = false;
        }
    }

    /**
     * Where a schedule being turned on goes: where it pointed before, if that
     * still works, otherwise the first linked account.
     */
    function destinationForOn(): string | null {
        const current = schedule.destination;
        if (current && linked.some((p) => p.id === current)) return current;
        if (current === FOLDER && schedule.folderLabel && schedule.foldersSupported) return FOLDER;
        return linked[0]?.id ?? null;
    }

    const FREQUENCIES = [
        { value: 'off', label: 'Off' },
        { value: 'daily', label: 'Daily' },
        { value: 'weekly', label: 'Weekly' },
    ] as const satisfies readonly { value: Frequency; label: string }[];

    const WEEKDAY_OPTIONS = WEEKDAYS.map((day, index) => ({ value: String(index), label: day }));

    async function handleFrequency(frequency: Frequency) {
        if (saving || frequency === schedule.frequency) return;
        if (frequency === 'off' || on) {
            await save({ frequency });
            return;
        }
        // Turning it on: it has to go somewhere, and on a computer with no
        // account linked, that is a folder the user picks now.
        let destination = destinationForOn();
        if (!destination && schedule.foldersSupported && (await chooseFolder())) {
            destination = FOLDER;
        }
        if (!destination) {
            redraw++;
            return;
        }
        await save({ frequency, destination });
    }

    async function handleDestination(value: string) {
        if (value === CHOOSE_FOLDER) {
            await chooseFolder();
            // Chosen or not, the list should show what is saved, not "Choose".
            redraw++;
            return;
        }
        await save({ destination: value });
    }

    // On leaving the field, or Enter, not on change: some webviews fire
    // change on every keystroke, so typing 18:30 would save 01:00 first.
    function commitTime(event: Event) {
        const minutes = fromTimeInput((event.currentTarget as HTMLInputElement).value);
        if (minutes === null) {
            redraw++;
            return;
        }
        if (minutes !== schedule.timeOfDay) void save({ timeOfDay: minutes });
    }

    function handleTimeKey(event: KeyboardEvent) {
        if (event.key === 'Enter') commitTime(event);
    }

    function handleWeekday(value: string) {
        void save({ weekday: Number(value) });
    }

    function toggleSkip() {
        if (!saving) void save({ skipUnchanged: !schedule.skipUnchanged });
    }

    function handleKeep(event: Event) {
        const keep = Number((event.currentTarget as HTMLInputElement).value);
        if (!Number.isInteger(keep) || keep < 1 || keep > 100) {
            toasts.error('Keep between 1 and 100 scheduled backups.');
            redraw++;
            return;
        }
        void save({ keep });
    }

    async function handleTurnOn(provider: BackupProvider) {
        await save({ frequency: 'daily', destination: provider.id });
    }

    async function handleNotNow() {
        try {
            await dismissBackupSuggestion();
            onChanged({ ...schedule, suggestionDismissed: true });
        } catch (error) {
            toasts.error(`Could not save that: ${message(error)}`);
        }
    }

    // A Tauri command rejects with a string, not an Error.
    function message(error: unknown): string {
        if (typeof error === 'string') return error;
        return error instanceof Error ? error.message : 'unknown error';
    }
</script>

<section class="group">
    <h2 class="set-h">Automatic</h2>

    {#if suggested}
        <div class="suggestion">
            <span class="suggestion-text">
                Back up automatically? Oyot can back up to {suggested.name} every day, so there is always
                a recent backup.
            </span>
            <div class="actions">
                <button
                    class="btn primary"
                    onclick={() => suggested && handleTurnOn(suggested)}
                    disabled={saving}
                >
                    Turn on
                </button>
                <button class="btn" onclick={handleNotNow} disabled={saving}>Not now</button>
            </div>
        </div>
    {/if}

    <div class="card">
        {#if !possible && !on}
            <div class="srow">
                <span class="icon-tile"><Icon name="clock" size={18} /></span>
                <div class="grow">
                    <div class="lbl">Back up on a schedule</div>
                    <div class="desc">
                        {#if providers.length === 0}
                            Scheduled backups on a phone go to a linked account, and this version of
                            Oyot cannot link one. Use Back up now to save a copy to a file.
                        {:else}
                            Link an account above to back up on a schedule.
                        {/if}
                    </div>
                </div>
            </div>
        {:else}
            {#key redraw}
                <div class="srow wrap">
                    <span class="icon-tile"><Icon name="clock" size={18} /></span>
                    <div class="grow">
                        <div class="lbl" id="backup-frequency">Back up on a schedule</div>
                        <div class="desc">
                            {#if schedule.foldersSupported}
                                Runs while Oyot is open, in the tray too. One that was missed runs a
                                few minutes after Oyot next starts.
                            {:else}
                                Runs only while Oyot is open on screen. One that was missed runs a
                                few minutes after Oyot is next opened.
                            {/if}
                        </div>
                    </div>
                    <div class="seg" role="radiogroup" aria-labelledby="backup-frequency">
                        {#each FREQUENCIES as choice (choice.value)}
                            <button
                                class:on={schedule.frequency === choice.value}
                                role="radio"
                                aria-checked={schedule.frequency === choice.value}
                                disabled={saving}
                                onclick={() => handleFrequency(choice.value)}>{choice.label}</button
                            >
                        {/each}
                    </div>
                </div>

                {#if on}
                    <div class="srow wrap">
                        <span class="indent"></span>
                        <div class="grow"><div class="lbl">When</div></div>
                        <div class="controls">
                            {#if schedule.frequency === 'weekly'}
                                <Select
                                    value={String(schedule.weekday)}
                                    options={WEEKDAY_OPTIONS}
                                    label="Day of the week"
                                    onchange={handleWeekday}
                                    disabled={saving}
                                />
                                <span class="joiner">at</span>
                            {/if}
                            <input
                                class="input"
                                type="time"
                                aria-label="Time of day"
                                value={toTimeInput(schedule.timeOfDay)}
                                onblur={commitTime}
                                onkeydown={handleTimeKey}
                            />
                        </div>
                    </div>

                    <div class="srow wrap">
                        <span class="indent"></span>
                        <div class="grow"><div class="lbl">Where</div></div>
                        <Select
                            value={schedule.destination ?? ''}
                            options={destinations}
                            label="Where scheduled backups go"
                            onchange={handleDestination}
                            disabled={saving}
                        />
                    </div>

                    <div class="srow">
                        <span class="indent"></span>
                        <div class="grow">
                            <div class="lbl">Skip when nothing has changed</div>
                            <div class="desc">
                                No new backup when the last one already holds everything
                            </div>
                        </div>
                        <button
                            class="switch"
                            class:on={schedule.skipUnchanged}
                            role="switch"
                            aria-checked={schedule.skipUnchanged}
                            aria-label="Skip when nothing has changed"
                            disabled={saving}
                            onclick={toggleSkip}
                        ></button>
                    </div>

                    <div class="srow">
                        <span class="indent"></span>
                        <div class="grow">
                            <label class="lbl" for="backup-keep">Scheduled backups to keep</label>
                            <div class="desc">
                                Older scheduled backups are deleted. Backups you make yourself are
                                never removed.
                            </div>
                        </div>
                        <input
                            id="backup-keep"
                            class="input keep"
                            type="number"
                            min="1"
                            max="100"
                            step="1"
                            value={schedule.keep}
                            onchange={handleKeep}
                            disabled={saving}
                        />
                    </div>
                {/if}
            {/key}
        {/if}
    </div>
</section>

<style>
    .grow {
        flex: 1 1 200px;
        min-width: 0;
    }

    .srow.wrap {
        flex-wrap: wrap;
        row-gap: 10px;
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

    .suggestion {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        margin-bottom: 12px;
        padding: 14px 16px;
        border-radius: var(--radius-lg);
        background: var(--accent-bg);
        box-shadow: inset 0 0 0 1px var(--accent-color);
    }

    .suggestion-text {
        flex: 1 1 240px;
        font-size: 14px;
        color: var(--text-primary);
    }

    .actions {
        display: flex;
        gap: 8px;
        flex-shrink: 0;
    }

    .controls {
        display: flex;
        align-items: center;
        gap: 8px;
        flex-wrap: wrap;
    }

    .joiner {
        font-size: 13px;
        color: var(--text-muted);
    }

    .input {
        height: 32px;
        min-width: 0;
        padding: 0 10px;
        border: none;
        border-radius: var(--radius-md);
        background: var(--bg-raised);
        box-shadow: 0 0 0 1px var(--border-light);
        font: inherit;
        font-size: 13px;
        color: var(--text-primary);
    }

    .input:focus {
        outline: none;
        box-shadow:
            0 0 0 1px var(--accent-color),
            0 0 0 3px var(--accent-bg);
    }

    .input:disabled {
        color: var(--text-muted);
    }

    .keep {
        width: 72px;
    }

    .switch:disabled,
    .seg button:disabled {
        cursor: default;
    }
</style>
