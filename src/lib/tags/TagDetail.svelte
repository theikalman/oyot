<script lang="ts">
    import { indexRevision } from '$lib/stores/derivedIndex';
    import { openDocument, openTag } from '$lib/services/navigation';
    import { formatJournalTitle, longJournalTitle } from '$lib/calendar/calendar';
    import { resolve } from '$app/paths';
    import { loadTagsByDocument } from '$lib/services/tags';
    import { loadPreviews } from '$lib/services/previews';
    import { NO_TAGS, tagsOf, type TagsByDocument } from '$lib/tags/documentTags';
    import { tagHueStyle } from '$lib/tags/tagHue';
    import TagPill from '$lib/components/TagPill.svelte';
    import Icon from '$lib/components/Icon.svelte';
    import { createTaggedDocuments } from '$lib/tags/tagStore.svelte';
    import { loadAllTags, renameTag, TagRenameError } from '$lib/services/tags';
    import { normalizeTagName } from '$lib/tiptap/tags';
    import { toasts } from '$lib/services/toast';
    import type { DocumentSummary } from '$lib/types';
    import Modal from '$lib/components/Modal.svelte';

    // One tag: the notes and journals that carry it, its todos, and renaming
    // it. Beside the list of tags on a tablet or a desktop, a page of its own
    // on a phone. The name comes normalized from the route.
    interface Props {
        name: string;
    }

    let { name }: Props = $props();

    const tagged = createTaggedDocuments();

    // Reloaded on every change to any document's derived rows, and whenever the
    // URL names a different tag.
    $effect(() => {
        void $indexRevision;
        void tagged.load(name);
    });

    // Held in state rather than read at render time, so a page left open
    // overnight stops calling yesterday's journal "Today".
    let today = $state(new Date());

    $effect(() => {
        const refresh = () => {
            const now = new Date();
            if (now.toDateString() !== today.toDateString()) today = now;
        };
        const timer = setInterval(refresh, 60_000);
        document.addEventListener('visibilitychange', refresh);
        return () => {
            clearInterval(timer);
            document.removeEventListener('visibilitychange', refresh);
        };
    });

    // A day by name, "Monday, 26 October", or Today or Yesterday.
    function heading(doc: DocumentSummary): string {
        if (doc.doc_type !== 'journal') return doc.title;
        const short = formatJournalTitle(doc.title, today);
        if (short === 'Today' || short === 'Yesterday') return short;
        return (longJournalTitle(doc.title) ?? doc.title).replace(` ${today.getFullYear()}`, '');
    }

    // The other tags each note carries, beside this one.
    let tagsByDoc = $state<TagsByDocument>(NO_TAGS);
    $effect(() => {
        void $indexRevision;
        let live = true;
        void loadTagsByDocument().then((loaded) => {
            if (live) tagsByDoc = loaded;
        });
        return () => {
            live = false;
        };
    });
    const otherTags = (doc: DocumentSummary) => tagsOf(tagsByDoc, doc.id).filter((t) => t !== name);

    // What each journal opens with, so a day says something more than its date.
    let previews = $state<Map<string, string>>(new Map());
    $effect(() => {
        const ids = tagged.journals.map((doc) => doc.id);
        void $indexRevision;
        let live = true;
        loadPreviews(ids)
            .then((loaded) => {
                if (live) previews = loaded;
            })
            .catch(() => {});
        return () => {
            live = false;
        };
    });

    function counts(doc: DocumentSummary): { text: string; tone: 'todo' | 'ok' } | null {
        const open = Math.max(doc.todo_count - doc.completed_todo_count, 0);
        if (open > 0) return { text: `${open} open`, tone: 'todo' };
        if (doc.todo_count > 0) return { text: `${doc.todo_count} done`, tone: 'ok' };
        return null;
    }

    function plural(n: number, one: string, many: string): string {
        return `${n} ${n === 1 ? one : many}`;
    }

    let summary = $derived.by(() => {
        if (tagged.loading && tagged.isEmpty) return 'Looking for notes...';
        if (tagged.failed) return '';
        const parts = [];
        if (tagged.notes.length > 0) parts.push(plural(tagged.notes.length, 'note', 'notes'));
        if (tagged.journals.length > 0)
            parts.push(plural(tagged.journals.length, 'journal', 'journals'));
        return parts.join(' and ');
    });

    let renaming = $state(false);
    let renameValue = $state('');
    let renameError = $state('');
    let renameBusy = $state(false);

    function startRename() {
        renameValue = name;
        renameError = '';
        renaming = true;
    }

    function closeRename() {
        if (renameBusy) return;
        renaming = false;
        renameError = '';
    }

    // Every other tag there is, so the dialog can say when a rename would merge
    // two tags together rather than just move one. Loaded when the dialog
    // opens, not with the page: it is needed for a warning, not for the list.
    let existingTags = $state<string[]>([]);

    $effect(() => {
        if (!renaming) return;
        let live = true;
        void loadAllTags().then((tags) => {
            if (live) existingTags = tags.map((tag) => tag.name);
        });
        return () => {
            live = false;
        };
    });

    // What the rename would actually write, shown before it is run: the name is
    // normalized, so "Deep Work" becomes "deep work", and a user who is not
    // told that reads it as the app having mangled their typing.
    let renamePreview = $derived(normalizeTagName(renameValue));
    let mergesInto = $derived(
        renamePreview !== '' && renamePreview !== name && existingTags.includes(renamePreview),
    );

    async function confirmRename() {
        if (renameBusy) return;
        renameBusy = true;
        renameError = '';
        try {
            const result = await renameTag(name, renameValue);
            renaming = false;
            if (result.documents === 0) {
                toasts.info(`No note mentions #${result.from} any more.`);
            } else {
                const notes = result.documents === 1 ? 'note' : 'notes';
                toasts.success(
                    `Renamed #${result.from} to #${result.to} in ${result.documents} ${notes}.`,
                );
            }
            if (result.failed > 0) {
                const left = result.failed === 1 ? 'note' : 'notes';
                toasts.error(`#${result.from} could not be changed in ${result.failed} ${left}.`);
            }
            // The page is about a tag that no longer exists under this name.
            await openTag(result.to);
        } catch (error) {
            // A rule the user broke (an empty name, the name it already has) is
            // theirs to fix, so it stays in the dialog. Anything else is ours,
            // and the console has the detail.
            if (error instanceof TagRenameError) {
                renameError = error.message;
            } else {
                console.error('[tags] rename failed:', error);
                renameError = 'Could not rename the tag. Nothing else was changed.';
            }
        } finally {
            renameBusy = false;
        }
    }
</script>

<section class="detail" aria-label="Notes tagged {name}">
    <header class="head">
        <div class="grow">
            <h2 class="name" style={tagHueStyle(name)}><span class="hash">#</span>{name}</h2>
            {#if summary}<p class="pg-sub">{summary}</p>{/if}
        </div>
        <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- resolved, with a query added -->
        <a class="btn" href="{resolve('/todos')}?tag={encodeURIComponent(name)}"
            ><Icon name="todos" size={16} />Its todos</a
        >
        <button class="btn" onclick={startRename}><Icon name="edit" size={16} />Rename</button>
    </header>

    <div class="rows">
        {#if tagged.failed}
            <p class="note error">
                Could not read the notes for this tag right now. They are unchanged.
            </p>
        {:else if tagged.loading && tagged.isEmpty}
            <p class="note">Loading...</p>
        {:else if tagged.isEmpty}
            <p class="note">
                Nothing mentions <code>#{name}</code> any more. A tag exists for as long as a note carries
                it, so this one is gone once you leave the page.
            </p>
        {:else}
            {#if tagged.notes.length > 0}
                <h3 class="grp-h">Notes</h3>
                {#each tagged.notes as doc (doc.id)}
                    {@const c = counts(doc)}
                    <div class="dr">
                        <button class="dr-open" onclick={() => openDocument(doc.id)}>
                            <Icon name="note" size={16} />
                            <span class="nm">{doc.title}</span>
                        </button>
                        {#each otherTags(doc).slice(0, 3) as tag (tag)}
                            <TagPill name={tag} onclick={() => openTag(tag)} />
                        {/each}
                        {#if c}<span class="badge {c.tone}">{c.text}</span>{/if}
                    </div>
                {/each}
            {/if}
            {#if tagged.journals.length > 0}
                <h3 class="grp-h">Journals</h3>
                {#each tagged.journals as doc (doc.id)}
                    {@const c = counts(doc)}
                    {@const day = heading(doc)}
                    <div class="dr">
                        <button class="dr-open" onclick={() => openDocument(doc.id)}>
                            <Icon name="journals" size={16} />
                            <span class="nm day" class:today={day === 'Today'}>{day}</span>
                            <span class="preview">{previews.get(doc.id) ?? ''}</span>
                        </button>
                        {#if c}<span class="badge {c.tone}">{c.text}</span>{/if}
                    </div>
                {/each}
            {/if}
        {/if}

        <p class="footnote">
            A tag cannot be deleted, because there is no list of tags to delete it from. Remove the
            chip from the notes above and the tag goes with it.
        </p>
    </div>
</section>

{#if renaming}
    <Modal title={`Rename #${name}`} onClose={closeRename}>
        <input
            type="text"
            bind:value={renameValue}
            placeholder="New name..."
            class="modal-input"
            onkeydown={(e) => e.key === 'Enter' && confirmRename()}
        />
        <p class="modal-hint">
            {#if renamePreview && renamePreview !== renameValue.trim()}
                This will be stored as <strong>#{renamePreview}</strong>. Tags have one spelling.
            {:else}
                Every note that mentions #{name} will be changed.
            {/if}
        </p>
        {#if mergesInto}
            <p class="modal-hint warn">#{renamePreview} already exists. The two will merge.</p>
        {/if}
        {#if renameError}
            <p class="modal-error">{renameError}</p>
        {/if}
        {#snippet actions()}
            <button class="modal-btn secondary" data-secondary onclick={closeRename}>Cancel</button>
            <button class="modal-btn" onclick={confirmRename} disabled={renameBusy}>
                {renameBusy ? 'Renaming...' : 'Rename'}
            </button>
        {/snippet}
    </Modal>
{/if}

<style>
    .detail {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        min-height: 0;
    }

    .head {
        display: flex;
        align-items: flex-end;
        flex-wrap: wrap;
        gap: 10px;
        padding: 28px 36px 18px;
    }

    .grow {
        flex: 1 0 auto;
    }

    .name {
        margin: 0;
        font-size: 30px;
        line-height: 36px;
        font-weight: 650;
        letter-spacing: -0.026em;
        overflow-wrap: anywhere;
    }

    .name .hash {
        color: var(--tag-hue, var(--tag-1));
    }

    a.btn {
        text-decoration: none;
    }

    .rows {
        flex: 1;
        overflow-y: auto;
        padding: 0 22px 48px;
    }

    .grp-h {
        padding-left: 14px;
    }

    .dr {
        display: flex;
        align-items: center;
        gap: 10px;
        min-height: 48px;
        padding: 4px 14px;
        position: relative;
        border-radius: 10px;
    }

    /* A line between two rows, which a lit row hides on both sides. */
    .dr + .dr::before {
        content: '';
        position: absolute;
        top: 0;
        left: 14px;
        right: 14px;
        height: 1px;
        background: var(--border-color);
    }

    .dr:hover {
        background: var(--bg-hover);
    }

    .dr:hover::before,
    .dr:hover + .dr::before {
        display: none;
    }

    .dr-open {
        flex: 1;
        min-width: 0;
        display: flex;
        align-items: center;
        gap: 12px;
        min-height: 40px;
        padding: 0;
        border: none;
        background: none;
        color: var(--text-primary);
        font-size: 14px;
        text-align: left;
        cursor: pointer;
    }

    .dr-open :global(.icon) {
        flex-shrink: 0;
        color: var(--text-muted);
    }

    .nm {
        min-width: 0;
        font-weight: 550;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .nm.day {
        flex: none;
        width: 160px;
    }

    .nm.today {
        color: var(--info-text);
    }

    .preview {
        flex: 1;
        min-width: 0;
        font-size: 13.5px;
        color: var(--text-muted);
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .note {
        margin: 24px 14px;
        font-size: 14px;
        color: var(--text-muted);
        line-height: 1.6;
    }

    .note.error {
        color: var(--status-error);
    }

    .note code {
        background: var(--code-bg);
        color: var(--text-primary);
        padding: 1px 5px;
        border-radius: var(--radius-sm);
    }

    .footnote {
        margin: 32px 14px 0;
        padding-top: 12px;
        border-top: 1px solid var(--border-color);
        font-size: 12px;
        color: var(--text-muted);
        line-height: 1.6;
    }

    /* A phone: its bar names the tag, and the day's words give their room
       to the day. */
    @media (max-width: 699px) {
        .name {
            display: none;
        }

        .head {
            padding: 16px 16px 12px;
        }

        .rows {
            padding: 0 4px 120px;
        }

        .preview {
            display: none;
        }
    }

    .modal-input {
        width: 100%;
        padding: 8px 12px;
        border: 1px solid var(--border-light);
        border-radius: var(--radius-md);
        font-size: 14px;
        box-sizing: border-box;
        background: var(--bg-secondary);
        color: var(--text-primary);
    }

    .modal-input::placeholder {
        color: var(--text-muted);
    }

    .modal-hint {
        margin: 10px 0 0 0;
        font-size: 13px;
        color: var(--text-secondary);
        line-height: 1.4;
    }

    .modal-hint.warn {
        color: var(--status-pending);
    }

    .modal-error {
        margin: 10px 0 0 0;
        font-size: 13px;
        color: var(--status-error);
    }

    .modal-btn {
        padding: 6px 16px;
        background: var(--btn-primary-bg);
        color: var(--on-accent);
        border: none;
        border-radius: var(--radius-md);
        cursor: pointer;
        font-size: 14px;
    }

    .modal-btn:hover {
        background: var(--btn-primary-hover);
    }

    .modal-btn:disabled {
        opacity: 0.6;
        cursor: default;
    }

    .modal-btn.secondary {
        background: transparent;
        color: var(--text-primary);
        border: 1px solid var(--border-color);
    }

    .modal-btn.secondary:hover {
        background: var(--bg-hover);
    }
</style>
