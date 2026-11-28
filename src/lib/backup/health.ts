import { formatLastSync } from '$lib/stores/sync';
import type { BackupStatus } from './backup';
import type { ScheduleView } from './scheduleText';

/** One line on the backups, the trouble first, as a phone's row says it. */
export function backupSummary(
    status: BackupStatus | null,
    schedule: ScheduleView | null,
    now: number = Date.now(),
): string {
    if (!status) return 'Back up to a file, or import a backup';
    if (schedule?.paused) return 'Scheduled backups are paused';
    if (status.latestAttempt?.status === 'failed') return 'The last backup failed';
    const last = status.lastSuccess;
    if (!last) return 'No backup yet';
    return `Last backup ${formatLastSync(last.finishedAt ?? last.startedAt, now).toLowerCase()}`;
}

/** Whether the backups want attention: none yet, the last failed, or paused. */
export function backupNeedsAttention(
    status: BackupStatus | null,
    schedule: ScheduleView | null,
): boolean {
    if (!status) return false;
    return !status.lastSuccess || !!schedule?.paused || status.latestAttempt?.status === 'failed';
}
