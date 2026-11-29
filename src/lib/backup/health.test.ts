import { describe, it, expect } from 'vitest';
import type { BackupRecord, BackupStatus } from './backup';
import type { ScheduleView } from './scheduleText';
import { backupNeedsAttention, backupSummary } from './health';

const NOW = Date.UTC(2026, 10, 29, 12);

function record(status: BackupRecord['status'], at: number): BackupRecord {
    return {
        id: 1,
        scheduled: false,
        destination: 'file',
        destinationLabel: 'oyot.zip',
        startedAt: at,
        finishedAt: at,
        status,
        error: status === 'failed' ? 'disk full' : null,
        sizeBytes: 1024,
        documentCount: 3,
        attachmentCount: 0,
        skippedAttachments: null,
        skippedDocuments: null,
    };
}

function status(lastSuccess: BackupRecord | null, latestAttempt: BackupRecord | null = null) {
    return { lastSuccess, latestAttempt, running: false } satisfies BackupStatus;
}

const paused = { paused: 'The account is no longer linked.' } as ScheduleView;

describe('backupSummary', () => {
    it('says what Backup is for before the status is read', () => {
        expect(backupSummary(null, null, NOW)).toBe('Back up to a file, or import a backup');
    });

    it('says there is none yet', () => {
        expect(backupSummary(status(null), null, NOW)).toBe('No backup yet');
    });

    it('says when the last one was', () => {
        const done = status(record('success', NOW - 3 * 3600_000));
        expect(backupSummary(done, null, NOW)).toBe('Last backup 3h ago');
    });

    it('puts trouble first', () => {
        const ok = record('success', NOW - 3600_000);
        expect(backupSummary(status(ok, record('failed', NOW)), null, NOW)).toBe(
            'The last backup failed',
        );
        expect(backupSummary(status(ok), paused, NOW)).toBe('Scheduled backups are paused');
    });
});

describe('backupNeedsAttention', () => {
    it('stays quiet until the status is read', () => {
        expect(backupNeedsAttention(null, null)).toBe(false);
    });

    it('wants attention with no backup, a failure, or a paused schedule', () => {
        const ok = record('success', NOW);
        expect(backupNeedsAttention(status(null), null)).toBe(true);
        expect(backupNeedsAttention(status(ok, record('failed', NOW)), null)).toBe(true);
        expect(backupNeedsAttention(status(ok), paused)).toBe(true);
        expect(backupNeedsAttention(status(ok), null)).toBe(false);
    });
});
