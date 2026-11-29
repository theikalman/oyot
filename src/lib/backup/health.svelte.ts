import { listen } from '@tauri-apps/api/event';
import { BACKUP_STATUS_EVENT, getBackupStatus, type BackupStatus } from './backup';
import { getBackupSchedule } from './schedule';
import type { ScheduleView } from './scheduleText';
import { backupNeedsAttention, backupSummary } from './health';

// How the backups stand, in one place: the settings sidebar marks Backup
// with a dot from it, and a phone's list of settings says it in a line.
// Read when asked and again whenever the backup history changes.

let status = $state<BackupStatus | null>(null);
let schedule = $state<ScheduleView | null>(null);

async function load(): Promise<void> {
    const [s, v] = await Promise.allSettled([getBackupStatus(), getBackupSchedule()]);
    if (s.status === 'fulfilled') status = s.value;
    if (v.status === 'fulfilled') schedule = v.value;
}

let watching = 0;
let unlisten: (() => void) | null = null;

export const backupHealth = {
    get status() {
        return status;
    },
    get schedule() {
        return schedule;
    },
    get summary() {
        return backupSummary(status, schedule);
    },
    get warn() {
        return backupNeedsAttention(status, schedule);
    },
    load,
    /** Read now and keep up to date until the returned function is called. */
    watch(): () => void {
        void load();
        watching += 1;
        if (watching === 1) {
            listen(BACKUP_STATUS_EVENT, () => void load())
                .then((fn) => {
                    if (watching === 0) fn();
                    else unlisten = fn;
                })
                .catch((e) => console.warn('[backup] status events unavailable:', e));
        }
        return () => {
            watching -= 1;
            if (watching === 0) {
                unlisten?.();
                unlisten = null;
            }
        };
    },
};
