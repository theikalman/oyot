// The page's half of answering an MCP client (ADR 0037, decision 6).
//
// Rust answers what the index can, and asks the page for what only the page
// can do: render a note against the editor's schema, and decode or redraw an
// image. It asks with an `mcp-request` event; the answer goes back with
// `mcp_respond`, carrying the request's id. Each read runs as one step of the
// document's write queue, so it sees every write queued before it.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { get } from 'svelte/store';
import { rootFromYDoc } from '$lib/editor/headlessIndex';
import { createJournalForDate, createNote, renameDocument } from '$lib/services/documentActions';
import { appStore } from '$lib/stores/app';
import { documentRepository } from '$lib/sync';
import { base64ToBytes, bytesToBase64 } from '$lib/sync/protocol';
import { browserCodec, prepareImage, type Codec } from './images';
import { INLINE_IMAGE_SCHEME, renderNote, revisionOf } from './noteMarkdown';
import {
    findSection,
    sectionMarkdown,
    sectionsOf,
    type Section,
    type SectionLookup,
} from './sections';
import {
    appendToNote,
    appendUnderHeading,
    createNoteFromHtml,
    createNoteWith,
    editNote,
    replaceInNote,
    toggleTodo,
    type WriteDeps,
} from './writes';

interface McpRequest {
    id: number;
    method: string;
    params: Record<string, unknown>;
}

/** What answering needs, so the tests can stand in for the repository, the actions and the canvas. */
export interface RelayDeps extends WriteDeps {
    codec: Codec;
}

const defaultDeps: RelayDeps = {
    readDocument: (docId, read) => documentRepository.readDocument(docId, read),
    editDocument: (docId, edit) => documentRepository.editDocument(docId, edit),
    codec: browserCodec,
    async noteContext() {
        const tags = await invoke<{ name: string }[]>('get_all_tags');
        const titles = new Map(get(appStore).documents.map((d) => [d.id, d.title]));
        return {
            knownTags: tags.map((t) => t.name),
            noteTitle: (id) => titles.get(id) ?? null,
        };
    },
    createNote: (title) => createNote(title),
    createJournal: (date) => createJournalForDate(date),
    renameNote: (docId, title) => renameDocument(docId, title),
    saveImage: (imageData, mimeType) => invoke<string>('save_image', { imageData, mimeType }),
};

/** Answer Rust's requests until the returned function is called. */
export function watchMcpRequests(deps: RelayDeps = defaultDeps): () => void {
    let stopped = false;
    let unlisten: (() => void) | null = null;
    void listen<McpRequest>('mcp-request', (event) => {
        void answer(event.payload, deps);
    })
        .then((stop) => {
            if (stopped) return stop();
            unlisten = stop;
            // Rust holds requests until this, since one sent before the
            // listener is up would be lost.
            return invoke('mcp_page_ready');
        })
        .catch((error) => console.warn('[mcp] not answering assistants:', error));
    return () => {
        stopped = true;
        unlisten?.();
    };
}

async function answer({ id, method, params }: McpRequest, deps: RelayDeps): Promise<void> {
    try {
        const result = await handleMcpRequest(method, params, deps);
        await invoke('mcp_respond', { id, result });
    } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        await invoke('mcp_respond', { id, error: message }).catch(() => {});
    }
}

export async function handleMcpRequest(
    method: string,
    params: Record<string, unknown>,
    deps: RelayDeps,
): Promise<unknown> {
    switch (method) {
        case 'readNote': {
            const docId = text(params, 'docId');
            const rendered = await deps.readDocument(docId, (ydoc) =>
                renderNote(rootFromYDoc(ydoc)),
            );
            return {
                markdown: rendered.markdown,
                revision: await revisionOf(rendered.markdown),
                images: rendered.images,
            };
        }
        case 'outline': {
            const docId = text(params, 'docId');
            const read = await deps.readDocument(docId, (ydoc) => {
                const root = rootFromYDoc(ydoc);
                const rendered = renderNote(root);
                return { rendered, ...sectionsOf(root, rendered.blocks) };
            });
            const { rendered, opening, headings } = read;
            return {
                revision: await revisionOf(rendered.markdown),
                bytes: new TextEncoder().encode(rendered.markdown).length,
                opening: opening && { bytes: opening.bytes, open_tasks: opening.openTasks },
                headings: headings.map((s) => ({
                    level: s.level,
                    text: s.text,
                    occurrence: s.occurrence,
                    open_tasks: s.openTasks,
                    bytes: s.bytes,
                })),
            };
        }
        case 'readSection': {
            const docId = text(params, 'docId');
            const heading = text(params, 'heading');
            const occurrence = occurrenceOf(params);
            const read = await deps.readDocument(docId, (ydoc) => {
                const root = rootFromYDoc(ydoc);
                const rendered = renderNote(root);
                return { rendered, ...sectionsOf(root, rendered.blocks) };
            });
            const found = findSection(read.headings, heading, occurrence);
            if (found.status !== 'found') return refusal(found, read.headings);
            const { section } = found;
            const markdown = sectionMarkdown(read.rendered.blocks, section.start, section.end);
            return {
                status: 'found',
                markdown,
                // The whole note's, so an edit_note after this one still has what it needs.
                revision: await revisionOf(read.rendered.markdown),
                // Inline images keep their numbers from the whole note.
                images: read.rendered.images.filter((image) =>
                    markdown.includes(
                        image.kind === 'inline' ? `${INLINE_IMAGE_SCHEME}${image.ref})` : image.ref,
                    ),
                ),
                heading: {
                    level: section.level,
                    text: section.text,
                    occurrence: section.occurrence,
                },
            };
        }
        case 'inlineImage': {
            const docId = text(params, 'docId');
            const id = text(params, 'id');
            const uri = await deps.readDocument(docId, (ydoc) =>
                renderNote(rootFromYDoc(ydoc)).inlineImages.get(id),
            );
            if (!uri) throw new Error(`The note has no inline image ${id}.`);
            return parseDataUri(uri);
        }
        case 'prepareImage': {
            const prepared = await prepareImage(
                base64ToBytes(text(params, 'base64')),
                text(params, 'mime'),
                Number(params.maxBytes),
                deps.codec,
            );
            if (!prepared.ok) return { ok: false, reason: prepared.reason };
            const { image } = prepared;
            return {
                ok: true,
                mime: image.mime,
                base64: bytesToBase64(image.bytes),
                width: image.width,
                height: image.height,
                scaled: image.scaled,
                firstFrameOnly: image.firstFrameOnly,
            };
        }
        case 'editNote':
            return editNote(
                text(params, 'docId'),
                text(params, 'markdown'),
                text(params, 'revision'),
                params.acceptFormattingLoss === true,
                deps,
            );
        case 'replaceInNote':
            return replaceInNote(
                text(params, 'docId'),
                text(params, 'oldText'),
                text(params, 'newText'),
                params.replaceAll === true,
                params.acceptFormattingLoss === true,
                deps,
            );
        case 'appendNote':
            return typeof params.underHeading === 'string'
                ? appendUnderHeading(
                      text(params, 'docId'),
                      text(params, 'markdown'),
                      { heading: params.underHeading, occurrence: occurrenceOf(params) },
                      deps,
                  )
                : appendToNote(text(params, 'docId'), text(params, 'markdown'), deps);
        case 'toggleTodo':
            return toggleTodo(
                text(params, 'docId'),
                Number(params.ordinal),
                text(params, 'text'),
                params.checked === true,
                deps,
            );
        case 'createNote':
            return createNoteWith(
                text(params, 'title'),
                typeof params.markdown === 'string' ? params.markdown : '',
                deps,
            );
        case 'createNoteFromHtml':
            return createNoteFromHtml(
                text(params, 'title'),
                text(params, 'html'),
                params.mode === 'editable' ? 'editable' : 'page',
                deps,
            );
        case 'createJournal':
            return { id: (await deps.createJournal(text(params, 'date'))).id };
        case 'renameNote':
            return {
                title: (await deps.renameNote(text(params, 'docId'), text(params, 'title'))).title,
            };
        default:
            throw new Error(`Oyot's window does not know how to ${method}.`);
    }
}

/** The headings a refused lookup is answered with, so the assistant can pick one. */
function refusal(found: Exclude<SectionLookup, { status: 'found' }>, headings: readonly Section[]) {
    return {
        ...found,
        headings: headings.map(({ level, text, occurrence }) => ({ level, text, occurrence })),
    };
}

function occurrenceOf(params: Record<string, unknown>): number | null {
    return typeof params.occurrence === 'number' ? params.occurrence : null;
}

function text(params: Record<string, unknown>, key: string): string {
    const value = params[key];
    if (typeof value !== 'string') throw new Error(`${key} is missing`);
    return value;
}

/**
 * A `data:` URI's type and bytes, as base64. Most hold base64 already; one
 * that does not, such as an SVG written out as text, is percent-decoded and
 * encoded.
 */
export function parseDataUri(uri: string): { mime: string; base64: string } {
    const match = /^data:([^;,]*)((?:;[^;,]*)*),(.*)$/s.exec(uri);
    if (!match) throw new Error('The inline image is not a data URI.');
    const mime = match[1] || 'text/plain';
    const isBase64 = match[2].split(';').includes('base64');
    if (isBase64) return { mime, base64: match[3] };
    return { mime, base64: bytesToBase64(new TextEncoder().encode(decodeURIComponent(match[3]))) };
}
