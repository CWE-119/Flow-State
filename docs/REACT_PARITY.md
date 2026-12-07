# React to Rust parity audit

The Rust app covers daily focus, tasks, reminders, notes, drawing, study and encrypted continuity. This audit records feature differences that still affect migration.

## Planning and dashboard

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Focus stopwatch and session history | The shared native stopwatch stays visible across pages, starts from Notes or a study block, and records attribution to a note or study workspace. Activity shows saved sessions for the selected day. |
| Task entry, completion, priority and due dates | The dashboard and Tasks page support entry, editing, completion and removal. Imported date-only values and ISO timestamps both work. Quick Add keeps a separate draft from the full editor. |
| Categories and repeat settings | Native filters, assignment, creation, rename, recolor and removal use the original SQLite fields. Native completion schedules the next dated occurrence using the stored interval, weekdays, count limit or end date. The React release stores repeat rules and does not automatically create occurrences. |
| Reminders | Create, edit, complete and delete from Focus or edit an existing reminder from Activity. Activity groups imported reminders by local date. The React seven-day presentation, in-app alerts and per-day marker styling still differ. |
| Activity, deadlines and statistics | Native year navigation, effective deadlines, reminder details, summary cards and saved focus time are available. React's individual session details and richer deadline/reminder markers still need equivalents. |
| Canvas LMS and Google Calendar | Native read-only import supports multiple profiles, pagination, failed-refresh isolation and optional desktop alerts while running. Both apps accept manually configured Google credentials. React encrypts stored connection secrets locally. Native credentials are session values or environment variables. Live accounts need validation. |
| Clock and audio | Native clock and source-selectable audio bars and ASCII visualization work at the UI level. Browser media capture prompts and system-audio routing vary by platform. Audio hardware needs live verification. |
| Themes, shortcut help and navigation | Native bundled palettes, system and Omarchy appearance, keyboard search and the command guide are available. React's Help article and showcase routes remain web features. |

## Notes and drawing

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Folder management | Native nested Explorer supports creation, expansion, rename, colors, parent changes, sibling ordering and dragging notes into folders. Removing a folder moves its notes to Trash. Restored notes return to the workspace root. |
| Note metadata and navigation | Native creation, pinning, important marks, tags, daily notes, templates, recent notes and search are available. |
| Markdown authoring and preview | The native reader renders headings, lists, tables, code, links, quotes, equations, Mermaid, DBML and embedded PNG/JPEG images. Linked images open in the browser. Source editing, insertion shortcuts and reading focus are available. Syntax highlighting, callouts, video playback and paper backgrounds still need coverage. |
| Autosave, recovery and revisions | Native SQLite autosave, revision conflict checks, draft recovery, versions and recoverable Trash are covered by tests. |
| Wiki links and references | Native links resolve note titles, paths, folders and heading anchors. The References panel shows outgoing links, missing links, backlinks and unlinked mentions. A missing note can be created from its link. |
| Graph | Native search, folder filters, local graph, missing-link nodes, orphan filtering, pan, zoom, focus pinning, hover previews and double-click navigation are available. A graph displays up to 250 notes. Links with ambiguous bare titles never pick a note arbitrarily. |
| Preview annotations | Native rendering and editing use the same annotation sidecar as React. The reader supports pen, highlighter, lines, rectangles, ellipses, text, layer order, visibility, locks, movement and undo/redo. The native eraser removes whole marks. |
| Markdown vault import and export | Native import accepts selected files or a vault folder with nested folders and annotation sidecars. Export uses Markdown, sidecars and a manifest that preserves note names, tags, importance, pinning and folder paths on reimport. |
| Standalone canvas | Native ink, eraser, selection, objects, image import, pan/zoom, undo/redo, autosave, clipboard and editing copies of React boards are available. Export supports PNG, SVG and editable JSON. Multi-object transformation and matching legacy stroke smoothing remain open. |
| ASCII diagrams | Native templates, import, editable monospace source, clipboard and lossless text/SVG export are available. The external catalog opens in the browser. In-app catalog search and import remain open. |

## Study and continuity

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Course and research workspaces | Native workspace and reading creation, editing and removal are available. Workspace links connect existing notes, deadlines and focus sessions. Unlinking leaves the underlying records available. |
| Study planning | Native backward scheduling uses a chosen earliest start and the daily budget shared across courses. Generated blocks can be completed or removed. Blocks keep their source deadline and flag changes to that date. |
| Recall | Native card creation, source-note links, workspace assignment and filtering, library editing, answer reveal and four grades are available. Editing a card keeps its review schedule. |
| Glossary | The native glossary supports finding and editing terms, inline definition tooltips in notes, and glossary-linked recall cards. |
| Data migration, local backup and note sharing | Native SQLite backup and copy migration validate results and protect existing destinations. Native note bundles support selected sharing. This covers a different scope from a whole-workspace continuity export. |
| Encrypted continuity | Native daily local snapshots, passphrase export, React backup import, restore previews and manual private GitHub sync are available. Restore and conflict operations check versions and keep an encrypted recovery copy. Native sync uses a separate repository file and supports read-only previews of the React file. GitHub credentials are supplied per session. |
| Distribution | The native binary builds and runs from source. The original Windows installer and portable release workflow and Electron auto-update still need native counterparts. |

## Verification

- The React release check passed 19 frontend tests, 15 API/backend tests and a production build. ESLint and TypeScript checks also passed.
- All 63 Rust tests passed with Clippy and the desktop smoke test. The new rendering check covered all 11 native pages at 520 and 1280 points wide. Planning fixtures cover migrating a categorized React task with an ISO date, preserving its repeat rule, editing and completing it without duplicate occurrences, local reminder date grouping and independent Quick Add and edit drafts.
- The CLI migrated a database initialized by the React backend. The native integrity check passed and the source database checksum matched before and after migration.
- Google and Canvas requests were exercised against fixtures. Real account sign-in, installed package updating, audio devices and handwriting recognition accuracy require separate live checks.

See the [native guide](NATIVE.md) for current controls and the [platform plan](PLATFORM_PLAN.md) for the remaining work.
