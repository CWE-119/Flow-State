# React to Rust parity audit

The Rust app covers daily focus, tasks, reminders, notes, basic drawing and study. Several React workflows still need a native equivalent. Keep the React app available when you rely on annotations, rich embeds, Markdown vault import or encrypted continuity.

## Planning and dashboard

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Focus stopwatch and session history | Start, pause, reset and save work. The timer stays visible across pages and can attribute sessions to a study workspace. React's separate note timer and note-title attribution remain open. |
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
| Folder management | Native nested Explorer supports creation, expansion and note move by menu. Folder colors, rename, deletion, manual ordering and drag-and-drop movement still need coverage. |
| Note metadata and navigation | Native creation, pinning, tags, daily notes, templates and search work. Important marks, viewed timestamps and the React recent-note list lack native controls. |
| Markdown authoring and preview | The native reader renders headings, lists, tables, code, links, quotes and equations. Source editing, insertion shortcuts and a separate reading focus mode are available. Syntax highlighting, callouts, inline images, video embeds, paper backgrounds and broad diagram fence rendering still need work. Mermaid and DBML render as source code. |
| Autosave, recovery and revisions | Native SQLite autosave, revision conflict checks, draft recovery, versions and recoverable Trash are covered by tests. |
| Wiki links and references | Native note links, aliases, folder-qualified paths and backlinks work. Folder destinations, heading jumps from wiki targets, create-missing-note links, the outgoing and broken link panels and unlinked mentions remain open. |
| Graph | Native click-to-open graph shows up to 200 notes. It lacks React's pan, zoom, filtering, local graph, ghost nodes and pinning. The current graph only matches titles, so folder-qualified links and duplicate titles can produce incomplete or incorrect edges. The reader resolves qualified links separately. |
| Preview annotations | SQLite migration and note bundles preserve the stored annotation payloads. The native reader has no editor or rendering layer for those annotations. Standalone canvas objects and handwriting transcription are separate workflows. |
| Markdown vault import and export | Native export writes individual Markdown files. React directory import, subfolder grouping and annotation sidecar round-tripping lack a native equivalent. Native note bundles can carry annotations. |
| Standalone canvas | Native ink, eraser, selection, objects, image import, pan/zoom, undo/redo, autosave, clipboard and editing copies of React boards are available. PNG export, multi-object transformation and matching legacy stroke smoothing remain open. Native exports SVG and editable JSON. |
| ASCII diagrams | Native templates, import, editable monospace source, clipboard and lossless text/SVG export are available. The external catalog opens in the browser. In-app catalog search and import remain open. |

## Study and continuity

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Course and research workspaces | Native workspace creation/editing, source notes, readings, bounded study plans and workspace-attributed timers work. Existing deadline or session link management, unlinking and deleting workspaces or readings still need coverage. |
| Study planning | Native backward scheduling respects the daily budget shared across courses. React's earliest-start control, explicit stale-deadline warnings and fuller management of generated blocks remain open. |
| Recall | Native card creation with source notes, answer reveal, four grades and due review work. Workspace filtering and assignment, existing-card editing and management remain open. |
| Glossary | React's Noted words panel, inline definitions and glossary-linked card creation have no native interface. The glossary rows and existing relationships survive copy migration. |
| Data migration, local backup and note sharing | Native SQLite backup and copy migration validate results and protect existing destinations. Native note bundles support selected sharing. This covers a different scope from a whole-workspace continuity export. |
| Encrypted continuity | React has scheduled encrypted snapshots, passphrase export/import, restore preview and private GitHub sync with explicit conflict resolution. Those workflows still need a native implementation. |
| Distribution | The native binary builds and runs from source. The original Windows installer and portable release workflow and Electron auto-update still need native counterparts. |

## Verification

- The React release check passed 19 frontend tests, 15 API/backend tests and a production build. ESLint and TypeScript checks also passed.
- All 63 Rust tests passed with Clippy and the desktop smoke test. The new rendering check covered all 11 native pages at 520 and 1280 points wide. Planning fixtures cover migrating a categorized React task with an ISO date, preserving its repeat rule, editing and completing it without duplicate occurrences, local reminder date grouping and independent Quick Add and edit drafts.
- The CLI migrated a database initialized by the React backend. The native integrity check passed and the source database checksum matched before and after migration.
- Google and Canvas requests were exercised against fixtures. Real account sign-in, installed package updating, audio devices and handwriting recognition accuracy require separate live checks.

See the [native guide](NATIVE.md) for current controls and the [platform plan](PLATFORM_PLAN.md) for the remaining work.
