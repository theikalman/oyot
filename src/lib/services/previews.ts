import { invoke } from '@tauri-apps/api/core';
import { indexRevision } from '$lib/stores/derivedIndex';

// A document's opening words, for a row that names it but does not hold it:
// a journal on the Tags page or in the Journals list, a note in the quick
// switcher. Document summaries carry no text, so Rust reads them from the
// search index (`document_previews`).
//
// Kept until any document's derived rows change, which is what an edit here
// or on another device is: then every preview is asked for again.

interface RawPreview {
    id: string;
    preview: string;
}

/** Read with the absent ones too, so a document with no words is not asked about again. */
const cache = new Map<string, string | null>();

let seen: number | null = null;
indexRevision.subscribe((revision) => {
    if (seen !== null && revision !== seen) cache.clear();
    seen = revision;
});

/** Ids per call, below what Rust takes. */
const BATCH = 200;

/**
 * The opening words of each of these documents that has any, by id. Those
 * already read come from the cache; the rest are asked for together.
 */
export async function loadPreviews(ids: readonly string[]): Promise<Map<string, string>> {
    const missing = [...new Set(ids)].filter((id) => !cache.has(id));
    for (let i = 0; i < missing.length; i += BATCH) {
        const batch = missing.slice(i, i + BATCH);
        const rows = await invoke<RawPreview[]>('document_previews', { ids: batch });
        const found = new Map(rows.map((row) => [row.id, row.preview]));
        for (const id of batch) cache.set(id, found.get(id) ?? null);
    }
    const out = new Map<string, string>();
    for (const id of ids) {
        const preview = cache.get(id);
        if (preview) out.set(id, preview);
    }
    return out;
}
