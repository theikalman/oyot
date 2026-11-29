import { describe, it, expect } from 'vitest';
import { readdirSync } from 'node:fs';
import { join, relative } from 'node:path';

// macOS and Windows ignore case in file names, so two files that differ only
// by it are one import there: `outlinePanel.svelte` found the component
// `OutlinePanel.svelte` before the module `outlinePanel.svelte.ts`, and the
// release build failed on a Mac while passing on Linux.

const SRC = join(__dirname, '..');

function files(dir: string): string[] {
    return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
        entry.isDirectory() ? files(join(dir, entry.name)) : [join(dir, entry.name)],
    );
}

/** What an import names: a `.svelte.ts` or `.ts` module is imported without `.ts`. */
function importName(path: string): string {
    return path.replace(/\.ts$/, '').toLowerCase();
}

describe('file names', () => {
    it('never differ from another only by case', () => {
        const seen = new Map<string, string>();
        const clashes: string[] = [];
        for (const path of files(SRC)) {
            const name = relative(SRC, path);
            const key = importName(name);
            const other = seen.get(key);
            if (other) clashes.push(`${other} and ${name}`);
            else seen.set(key, name);
        }
        expect(clashes).toEqual([]);
    });
});
