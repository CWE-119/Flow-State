# React to Rust parity audit

The Rust app covers daily focus, tasks, reminders, notes, drawing, study and encrypted continuity. This audit records feature differences that still affect migration.

## Planning and dashboard

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Focus stopwatch and session history | The shared native stopwatch stays visible across pages, starts from Notes or a study block, and records attribution to a note or study workspace. Activity shows saved sessions for the selected day. |
| Task entry, completion, priority and due dates | The dashboard and Tasks page support entry, editing, completion and removal. Imported date-only values and ISO timestamps both work. Quick Add keeps a separate draft from the full editor. |
| Categories and repeat settings | Native filters, assignment, creation, rename, recolor and removal use the original SQLite fields. Native completion schedules the next dated occurrence using the stored interval, weekdays, count limit or end date. The React release stores repeat rules and does not automatically create occurrences. |
| Reminders | Create, edit, complete and delete from Focus or edit an existing reminder from Activity. The next-seven-days view includes overdue open reminders and can be switched to all dates. Optional alerts appear in the app and as desktop notifications while it is running. |
| Activity, deadlines and statistics | Native year navigation, saved focus time, individual sessions, summary cards and date markers for deadlines and open reminders. Activity groups imported dates in local time. |
| Canvas LMS and Google Calendar | Native read-only import supports multiple profiles, pagination, failed-refresh isolation and optional alerts while running. Credentials can be supplied per session, loaded from the environment, or encrypted on the device. Google refresh-token configuration is manual. Live accounts need validation. |
| Clock and audio | Native clock and source-selectable audio bars and ASCII visualization work at the UI level. Browser media capture prompts and system-audio routing vary by platform. Audio hardware needs live verification. |
| Themes, shortcut help and navigation | Native bundled palettes, system and Omarchy appearance, keyboard search, command guide and workflow help are available. The screenshot studio stays in the web app. |

## Notes and drawing

Native Notes retains the web editor’s Edit and Preview toggle and formatting tools. Wide layouts add a live preview beside the Markdown. Compact layouts use one pane. The built-in [editor tour](NATIVE.md#editor-tour) opens when no note or previous session is active. The native dashboard keeps the web dashboard’s two-column structure on wide screens. Dashboard, Tasks, Study, and note pages were compared side by side with the web app on the same data at 1280 and 520 points wide. Native tasks show priority flags, category chips, and relative due dates. Notes show tags as chips and render tables with borders, centered equations, and Obsidian-style callouts such as `> [!tip] Title`. The web preview drops those callouts. Native Notes keeps a folder tree instead of the web’s separate folder and note list columns.

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Folder management | Native nested Explorer supports creation, expansion, rename, colors, parent changes, sibling ordering and dragging notes into folders. Removing a folder moves its notes to Trash. Restored notes return to the workspace root. |
| Note metadata and navigation | Native creation, pinning, important marks, tags, daily notes, templates, recent notes and search are available. |
| LaTeX equations | Native Preview renders inline and display math. The ∑ dropdown includes all 49 web templates in category submenus with rendered previews, search and block insertion. Native also adds structure templates, inserts into an existing equation without nesting delimiters, finds templates through `/`, and previews the equation under the cursor while editing. Every template is tested in both inline and display modes. |
| Notes Explorer and header | Native matches the web's folder hover actions and note counts, and its tag filters and editable tag chips. It adds note hover actions (pin, important, delete), a caution dialog for every delete, `#tag` search, and the heading and bullet highlight toggle with colored section bands. |
| Beyond the web app | Native adds features the web app lacks, modeled on Derive Notes: an offline step checker for derivations, runnable code cells, plot blocks, LaTeX and PDF export, related-note suggestions, tabs and a side-by-side view, session restore, hint-only tutoring, practice exams from weak cards, and study numbers. |
| Markdown authoring and preview | The native reader renders headings, lists, tables, highlighted code, links, quotes, callouts, equations, Mermaid, DBML and embedded PNG/JPEG images. HTTPS images can be previewed on request. Supported video markup opens playback in the browser. Edit supports configurable Vim bindings and searchable block insertion through `/` or Ctrl/Cmd+/. Paper styles and reading focus are available in Preview. |
| Autosave, recovery and revisions | Native SQLite autosave, revision conflict checks, draft recovery, versions and recoverable Trash are covered by tests. |
| Wiki links and references | Native links resolve note titles, paths, folders and heading anchors. The References panel shows outgoing links, missing links, backlinks and unlinked mentions. A missing note can be created from its link. |
| Graph | Native search, folder filters, local graph, missing-link nodes, orphan filtering, pan, zoom, focus pinning, hover previews and double-click navigation are available. A graph displays up to 250 notes. Links with ambiguous bare titles never pick a note arbitrarily. |
| Preview annotations | Native rendering and editing use the same annotation sidecar as React. The reader supports pen, highlighter, lines, rectangles, ellipses, text, layer order, visibility, locks, movement and undo/redo. The native eraser removes whole marks. |
| Markdown vault import and export | Native import accepts selected files or a vault folder with nested folders and annotation sidecars. Export uses Markdown, sidecars and a manifest that preserves note names, tags, importance, pinning and folder paths on reimport. |
| Standalone canvas | Native ink, eraser, image import, pan/zoom, undo/redo, autosave, clipboard and editing copies of React boards are available. Shift-click selects multiple text and image objects for group movement, rotation, scaling, copying and deletion. The saved ink preview and PNG/SVG export use the React board's stroke smoothing. Editable JSON is also available. |
| ASCII diagrams | Native templates, import, editable monospace source, clipboard and lossless text/SVG export are available. The in-app catalog searches the public dataset and preserves diagrams' whitespace and source links. |

### Notion-style workflows

The native editor supports slash insertion, dragging a block by its handle, keyboard reordering, duplication, Markdown copy and recall drafts from a block. The editor finds block boundaries in the note's Markdown. The note remains a single versioned document, so vault export, backup and sharing keep using the existing format.

The React workspace and the native app both use dedicated note, task and study records. Neither provides a Notion connector, stable per-block identities, arbitrary page properties with database views, or live co-editing. Those workflows need additional storage and synchronization support. The native [editing guide](NATIVE.md#vim-mode-and-block-insertion) lists the current shortcuts and block boundaries.

## Study and continuity

| React workflow | Rust coverage and remaining work |
| --- | --- |
| Course and research workspaces | Native workspace and reading creation, editing and removal are available. Workspace links connect existing notes, deadlines and focus sessions. Unlinking leaves the underlying records available. |
| Research citations | Native readings can carry DOI metadata and stable citation keys. Each workspace can import and export BibTeX or RIS, look up Crossref metadata, and copy references into notes. PDF source links open in the browser. |
| Study planning | Native backward scheduling uses a chosen earliest start and shared capacity across courses, with optional weekday limits and date overrides. Move, complete or remove generated blocks. Moves check current deadlines and saved availability. The plan flags overbooked days and suggests the next block or due recall. |
| Weekly progress | Native Progress compares daily scheduled minutes with recorded focus, shows block completion and overdue work, and breaks down recall grades. It supports week and workspace filters. |
| Recall | Native card creation, source-note links, workspace assignment and filtering, library editing, answer reveal and four grades are available. Editing a card keeps its review schedule. |
| Glossary | The native glossary supports finding and editing terms, inline definition tooltips in notes, and glossary-linked recall cards. |
| Data migration, local backup and note sharing | Native SQLite backup and copy migration validate results and protect existing destinations. Native note bundles support selected sharing. This covers a different scope from a whole-workspace continuity export. |
| Encrypted continuity | Native daily local snapshots, passphrase export, React backup import, restore previews and private GitHub sync are available. Optional sync checks run every 15 minutes after a successful comparison and pause when a remote change needs review. Native sync uses a separate repository file and supports read-only previews of the React file. GitHub credentials are supplied per session. |
| AI, handwriting and plugins | Native configurable AI adapters stream replies from OpenAI-compatible, Ollama and Anthropic providers with explicit note context. Local Ollama vision can transcribe an image or board ink for review. WebAssembly plugins transform selected text with bounded execution and output preview. Recognition quality and live provider access need validation. |
| Distribution | A separate native release workflow builds a Windows installer and portable ZIP, Linux archive and Apple Silicon app bundle. Native Settings checks stable releases and links to matching downloads and checksums. Installation is user-initiated. Signing and installer verification need platform validation. |

## Verification

- The React release check passed 19 frontend tests, 15 API/backend tests and a production build. ESLint and TypeScript checks also passed.
- The Rust fixtures cover all 11 pages at 520 and 1280 points wide, React task migration, recurrence, local reminder dates, drafts, encrypted settings, diagrams, annotations, archives and backup recovery. The cross-platform workflow also runs Clippy, tests, and the desktop smoke test.
- The CLI migrated a database initialized by the React backend. The native integrity check passed and the source database checksum matched before and after migration.
- Google and Canvas requests were exercised against fixtures. Real account sign-in, installed package updating, audio devices and handwriting recognition accuracy require separate live checks.

See the [native guide](NATIVE.md) for current controls and the [platform plan](PLATFORM_PLAN.md) for the remaining work.
