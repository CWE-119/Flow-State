# FocusFlow: learning workflow and optimization plan

## Product decision

Optimize for completing learning work, not maximizing feature count. Preserve the existing FOCUS dashboard, typography, themes, square cards, notes navigation, and keyboard habits. Add depth inside workspaces and optional panels. A new framework alone is not evidence of better performance or usability.

The core loop is **capture → connect → plan → focus → recall → adjust**. Every feature should reduce friction in that loop or improve data ownership and reliability.

## Three use cases, one shared workspace model

| Audience | Main job | Workspace contents | Useful outcome |
| --- | --- | --- | --- |
| Student | Prepare for assignments and exams | Course deadlines, lecture notes, readings, study blocks, recall cards | Know what to study next and whether it is understood |
| Engineer | Learn and apply technical concepts | Specifications, derivations, diagrams, experiments, design decisions | Trace decisions to evidence and reproduce results |
| Researcher | Turn sources into defensible findings | Papers, source references, questions, evidence notes, experiments | Distinguish source claims, interpretation, and unresolved questions |

Do not build separate applications for each audience. Use workspace kinds, templates, and optional capabilities on common entities. Freeform notes must remain useful without setup.

## Priority order and acceptance criteria

### P0 — Safe native migration and familiar UI

- Compare native screenshots and keyboard workflows with the React reference at several sizes. Preserve layout, themes, clipboard behavior, selection, navigation, and focus. Exact parity is an acceptance goal, not a claim about the current prototype.
- Migrate by verified SQLite copy, including WAL data and unknown tables. Never upgrade the original Electron database in place. Test cancellation, disk-full failure, schema errors, and restore.
- Finish native coverage of existing annotations, canvas PNG export, note attachments, Mermaid and GitHub continuity before making Rust the default distribution. See the [React parity audit](REACT_PARITY.md).
- Save acknowledgements must control form resets. Maintain drafts, conflict messages, revisions, and recoverable deletes. Test close-during-save and concurrent edits.
- Test access with keyboard only, screen readers, high contrast, scaling, and non-Latin input. Font appearance is not accessibility validation.

### P1 — A coherent daily study workflow

- Add a small “Next study action” inside the existing Study schedule area: overdue/current blocks, due recall, then upcoming work. Show why it was suggested; allow override.
- Keep deadline import distinct from planning. Store the provider event ID on generated plans; reconcile changed dates without silently moving or duplicating the user's work.
- Support per-day availability, buffers, estimate uncertainty, and rescheduling missed blocks. Current planning respects shared daily capacity but schedules backwards and does not yet optimize spacing or recovery days.
- Link sessions, notes, readings, and recall cards to workspaces. Measure focused time independently of planned minutes and completed blocks. Current native session attribution uses the existing workspace_sessions table.
- Make notifications useful: deduplicate across restarts, quiet hours, snooze, completed-assignment filtering, source freshness, and clear disconnected-account states. Native alerts currently require the application to be running.
- Add a weekly review: planned versus actual time, overdue work, retrieval accuracy, and estimates to adjust. Do not treat streaks or time spent as proof of mastery.

### P2 — Depth for technical learning and research

- The Notes reader uses a single rendered page with a separate editing window. The Explorer organizes pages, the Outline navigates headings, and backlinks show incoming references. Keep note-specific actions in the Note menu and work planning in Study.
- The native command picker shares its bindings with keyboard dispatch. Reading focus, expandable planning cards, and the persistent timer indicator bring common web workflows into the desktop layout. Workspace palettes, the Linux desktop preference, and Omarchy colors use the same native style tokens.
- Native templates cover clinical concepts, design decisions, lab work, proofs, and paper review. Each uses one Markdown document model with sections, equations, tables, and links. Keep source URLs and page references beside claims.
- Capture selected photos or canvas ink for local handwriting transcription. Review the editable output before inserting it. Validation with real vision models and diverse handwriting remains a separate task.
- Source library: DOI and BibTeX/RIS import/export, attachment ownership, citation keys, duplicate detection, PDF page anchors and annotations. Preserve offline access and export metadata.
- Recall: generate draft questions from selected material, retain source links, require review before adding cards, provide error explanations and topic-level progress.
- Canvas supports undo and redo, text and images, pan and zoom, clipboard, SVG export, and editable copies of legacy drawings. Add connectors, grouping, an accessible object list, and PNG export.
- ASCII diagrams: lossless monospace editing, templates, text/SVG export, links to the ASCII Diagrams catalog. A full searchable catalog import is separate work; preserve attribution and inspect its data/license before bundling.
- AI: explain selections, compare sources, quiz, propose study plans, and suggest edits with previews. Explicit context, provider choice, cancellation, and usage visibility. Source-backed output needs actual references, not plausible-looking citations. Never grant workspace-wide access implicitly.

### P3 — Collaboration and extensibility

- Keep portable note bundles and Markdown exports easy. Add bundled attachments and stable IDs before claiming complete project sharing.
- Device sync requires per-record versions, tombstones, conflict resolution, retry/idempotency, and tested restore. Whole-database uploads do not provide collaborative editing.
- Realtime collaboration is a separate project requiring identity, access controls, offline merge semantics, and deployment ownership.
- Start plugins as explicit selected-text transforms with previews and resource limits. Evolve a versioned capability API only for concrete extensions. Keep network, filesystem, background execution, and UI access opt-in and constrained.

## Software architecture

Rust workspace boundaries:

- `domain`: serializable entities, validation, recall and study rules; no GUI or network.
- `storage`: SQLite transactions, FTS, revisions, migration, backup and transfer.
- `application`: commands/events and worker ownership; consistent entry point for GUI and CLI.
- `integrations`: Canvas and Google adapters with fixtureable transport and atomic batches.
- `ai`: provider adapters, explicit context, bounded streaming, cancellation.
- `plugins`: versioned manifests and isolated WebAssembly execution.
- `desktop`: egui presentation and input; delegates persistence and network work.

Keep these boundaries small. Do not split every screen into a service, add a server dependency to local workflows, or use an ECS for ordinary application state without measured benefit.

## Performance plan

Implemented so far:

- Save acknowledgements retain form input on failure and preserve typing during requests; operation-specific failures and selection checks protect concurrent UI work.
- Recoverable Trash preserves note relationships, and independent calendar profile identities prevent account collisions.
- Note saves emit a changed-note event rather than reloading all workspace tables.
- Graph links are parsed once per displayed note rather than compared against every target's body. The view is bounded to 200 nodes; search still covers the library.
- Audio FFT plans are reused rather than rebuilt per frame. Audio is opt-in.
- Storage runs on a worker, network requests run separately, and plugin execution has memory/fuel limits.

Next measurement-driven work:

1. Separate note metadata from bodies; load editor content on demand. Current startup still loads the full library.
2. Virtualize long lists, paginate history/readings, cache graph topology until edits, and update task/card/project events incrementally.
3. Coalesce search requests and reject stale responses. Bound queues and cancel superseded network requests.
4. Repaint only on input, worker events, the visible clock/timer tick, or active animation. Verify idle CPU with all optional panels closed.
5. Benchmark an explicit fixture: 10,000 notes, 100,000 cards, 20 calendars, large attachments stored outside SQLite. Record machine, release build, startup, memory, search latency, save acknowledgement, frame times, and export duration.
6. Initial targets, not measured results: p95 search below 100 ms, save acknowledgement below 150 ms, normal interactive frames below 16.7 ms, no UI-thread network/disk waits. Set memory/startup budgets after measuring realistic fixtures.

## Release gates

Native code compiling does not establish full migration readiness. Require unit/integration tests, real UI workflow checks, migration/restore fixtures, accessibility checks, platform builds, and explicit parity inventory. Live Canvas/Google/AI account tests are separate from mock transport tests. Keep the existing app available until the native release passes these gates.
