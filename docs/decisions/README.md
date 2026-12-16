# Decision Log

This directory tracks architecture decision records (ADRs) for Oyot: the
significant technical choices, the alternatives considered, and why we
picked what we picked. Each record is numbered and immutable once accepted

- if a decision is later reversed, add a new ADR that supersedes it rather
  than editing the old one.

## Index

| #                                                                           | Title                                                                                | Status                                                                           |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- |
| [0001](0001-mqtt-over-iroh-for-signaling.md)                                | Use MQTT over Iroh's public relay for WebRTC signaling                               | Superseded by [0022](0022-drop-the-broker-and-sync-only-on-the-local-network.md) |
| [0002](0002-signaling-retry-and-perfect-negotiation.md)                     | MQTT reconnect and perfect negotiation for peer connections                          | Accepted                                                                         |
| [0003](0003-full-document-set-sync.md)                                      | Reconcile the whole document set with a manifest + delta protocol                    | Accepted                                                                         |
| [0004](0004-manual-reconnect-and-per-direction-epoch.md)                    | Bring back a manual "Reconnect", track the epoch per direction                       | Accepted                                                                         |
| [0005](0005-attachment-sync.md)                                             | Sync image attachments as content-addressed blobs alongside the CRDT                 | Accepted                                                                         |
| [0006](0006-answer-every-sync-need.md)                                      | Every `sync-need` gets an answer (`sync-none` when there is no delta)                | Accepted                                                                         |
| [0007](0007-drop-protocol-version.md)                                       | Drop the sync protocol version and the `hello` handshake                             | Accepted                                                                         |
| [0008](0008-deletion-as-last-writer-wins.md)                                | Make deletion a last-writer-wins register                                            | Accepted                                                                         |
| [0009](0009-authenticated-signaling.md)                                     | Sign signaling messages, make node_id a public key                                   | Accepted                                                                         |
| [0010](0010-apply-remote-updates-into-the-open-document.md)                 | Apply remote updates into the open document, serialise writes per document           | Accepted                                                                         |
| [0011](0011-boot-id-for-signaling-sessions.md)                              | Identify a signaling session by boot id, not epoch alone                             | Accepted                                                                         |
| [0012](0012-deletion-propagates-transitively.md)                            | A deletion is complete, and propagates through devices that never held the document  | Accepted                                                                         |
| [0013](0013-derived-rows-are-built-wherever-content-arrives.md)             | Build derived rows wherever content arrives, not only where it is typed              | Accepted                                                                         |
| [0014](0014-the-merged-blob-is-the-only-content-store.md)                   | The merged blob is the only content store                                            | Accepted                                                                         |
| [0015](0015-the-url-is-the-open-document.md)                                | The URL says which document is open, and the shell owns startup                      | Accepted                                                                         |
| [0016](0016-binary-chunks-and-an-anonymous-dev-broker.md)                   | Binary chunk frames, and a development broker that is anonymous on purpose           | Accepted                                                                         |
| [0017](0017-a-cross-document-todo-index.md)                                 | A cross-document todo index, addressed by ordinal                                    | Accepted                                                                         |
| [0018](0018-local-network-sync-as-a-second-signaling-transport.md)          | Sync on the local network by adding a second signaling transport                     | Accepted                                                                         |
| [0019](0019-tags-as-inline-nodes-with-one-spelling.md)                      | Tags are inline nodes, and a tag has exactly one spelling                            | Accepted                                                                         |
| [0020](0020-renaming-a-tag-edits-every-note-that-carries-it.md)             | Renaming a tag edits every note that carries it, one attribute at a time             | Accepted                                                                         |
| [0021](0021-export-notes-as-a-markdown-archive.md)                          | Export every note as a Markdown archive, rendered in the webview and written in Rust | Accepted                                                                         |
| [0022](0022-drop-the-broker-and-sync-only-on-the-local-network.md)          | Drop the broker; the local network is the only way devices find each other           | Accepted                                                                         |
| [0023](0023-reach-a-peer-at-an-address-you-already-know.md)                 | Reach a peer at an address you already know, over a VPN the user already runs        | Accepted                                                                         |
| [0024](0024-back-up-the-crdt-and-import-by-merging.md)                      | Back up the CRDT itself, and import a backup by merging it like a peer               | Proposed                                                                         |
| [0025](0025-remote-backups-behind-one-trait-google-drive-first.md)          | Remote backup destinations behind one trait, Google Drive linked like an account     | Proposed                                                                         |
| [0026](0026-scheduled-backups-run-while-the-app-is-open.md)                 | Scheduled backups run while the app is open, and every attempt is recorded           | Proposed                                                                         |
| [0027](0027-pin-notes-to-the-sidebar-and-sync-the-pin.md)                   | Pin notes to the sidebar, and sync the pin like a title                              | Proposed                                                                         |
| [0028](0028-open-documents-for-reading.md)                                  | Open documents for reading, and make editing a choice                                | Proposed                                                                         |
| [0029](0029-import-markdown-files-as-notes.md)                              | Import Markdown files as notes, read in Rust and built in the webview                | Proposed                                                                         |
| [0030](0030-keep-running-in-the-tray-when-the-window-closes.md)             | Keep Oyot running in the tray when its window is closed                              | Accepted                                                                         |
| [0031](0031-move-the-sync-engine-into-rust.md)                              | Move the sync engine into Rust, and make the webview its client                      | Accepted                                                                         |
| [0032](0032-sync-over-one-tls-connection-per-device-pair.md)                | Sync over one TLS connection per device pair, not WebRTC                             | Accepted                                                                         |
| [0033](0033-hash-what-a-document-holds-not-how-it-is-encoded.md)            | Hash what a document holds, not how it is encoded                                    | Accepted                                                                         |
| [0034](0034-phones-sync-in-the-background-by-dialling-out.md)               | Phones sync in the background by dialling out on a schedule                          | Accepted                                                                         |
| [0035](0035-keyboard-shortcuts-the-user-can-change.md)                      | Keyboard shortcuts the user can change, kept per device                              | Proposed                                                                         |
| [0036](0036-colour-schemes-the-user-can-choose.md)                          | Colour schemes the user can choose, Catppuccin Macchiato by default                  | Proposed                                                                         |
| [0037](0037-let-mcp-clients-read-and-edit-notes-through-the-running-app.md) | Let MCP clients read and edit notes through the running app                          | Proposed                                                                         |
| [0038](0038-draw-mermaid-diagrams-while-reading.md)                         | Draw Mermaid diagrams while reading                                                  | Proposed                                                                         |
| [0039](0039-put-pinned-notes-in-order-by-hand.md)                           | Put pinned notes in order by hand, with a position in the pin                        | Proposed                                                                         |
| [0040](0040-indent-paragraphs-and-headings-a-step-at-a-time.md)             | Indent paragraphs and headings a step at a time                                      | Proposed                                                                         |
| [0041](0041-align-describe-and-enlarge-images.md)                           | Align, describe and enlarge images                                                   | Proposed                                                                         |
| [0042](0042-import-html-files-as-editable-notes.md)                         | Import HTML files as editable notes                                                  | Proposed                                                                         |
| [0043](0043-show-html-code-blocks-as-pages-while-reading.md)                | Show HTML code blocks as pages while reading                                         | Proposed                                                                         |
| [0044](0044-keep-content-this-build-cannot-show.md)                         | Keep content this build cannot show                                                  | Proposed                                                                         |
| [0045](0045-let-mcp-clients-save-html-pages-as-notes.md)                    | Let MCP clients save HTML pages as notes                                             | Proposed                                                                         |
| [0046](0046-attach-emails-to-notes.md)                                      | Attach emails to notes                                                               | Proposed                                                                         |
| [0047](0047-read-a-note-beside-the-notes-list-on-a-tablet.md)               | Read a note beside the notes list on a tablet                                        | Proposed                                                                         |
| [0048](0048-make-the-mcp-server-easier-for-agents.md)                       | Make the MCP server easier for agents                                                | Proposed                                                                         |

## Format

Each ADR follows a lightweight structure:

- **Status** - proposed, accepted, superseded, etc.
- **Context** - the problem and constraints that forced a decision.
- **Decision** - what we chose.
- **Alternatives considered** - what else we looked at and why it lost.
- **Consequences** - trade-offs we accepted, including known weaknesses.
