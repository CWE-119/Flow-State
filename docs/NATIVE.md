# Native Rust development build

The new `crates/` workspace runs without React, Electron, Node, or a local web server. The existing application remains available while native parity is completed. This is a development build, not a finished replacement release. See [the prioritized platform plan](PLATFORM_PLAN.md).

## Run and validate

```sh
cargo run -p focusflow-desktop -- --db /path/to/native-workspace.db
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo run -p focusflow-desktop -- smoke
```

Use Rust 1.92 or newer (required by the locked dependency set). This checkout is validated on Rust 1.99.1; the lower declared toolchain compatibility has not been tested. Linux builds need the usual native windowing/graphics dependencies and ALSA development libraries for optional audio input. No microphone is opened until Start is selected.

## Migrate safely

Close the old app before migrating when possible. Use a **new destination**:

```sh
cargo run -p focusflow-desktop -- migrate /path/to/electron.db /path/to/native-copy.db
cargo run -p focusflow-desktop -- --db /path/to/native-copy.db check
cargo run -p focusflow-desktop -- --db /path/to/native-copy.db
```

Migration uses SQLite backup, validates table counts and database integrity, and refuses overwrites. Native startup refuses an original legacy database; migrate a copy first. Keep the original and a separate backup until you have verified your own content.

## Available in the native build

- Familiar FOCUS dashboard and theme palette, stopwatch, task/reminder entry, activity grid.
- Markdown notes with a nested Explorer, SQLite full-text search, autosave, recovered drafts, revisions, and native text clipboard.
- Study workspaces, readings, workload-bounded plans, source notes, spaced recall, workspace-attributed focus time.
- Canvas LMS and Google Calendar import; optional alerts while running. A failed partial fetch does not replace existing deadlines.
- Configurable OpenAI-compatible, Ollama and Anthropic streaming adapters. Context is explicitly chosen and output can be copied or saved for review.
- Drawing boards with ink, erasing, text, images, undo and redo, and SVG/JSON export. ASCII diagrams have templates and lossless text/SVG export.
- Selected-note bundles, Markdown export, verified SQLite backup and copy migration.
- Explicit WebAssembly text-transform plugins with output preview and bounded execution.

## Connections

Use Connections in the clock card or Settings. Profiles store configuration, not secret values. Supply credentials for the session or name an environment variable. Do not paste credentials into shared notes or commit them. Canvas uses a token; Google supports an access token, a configured refresh-token flow, or API keys for public calendars. The application does not yet implement a complete interactive OAuth authorization wizard.

Network adapters are covered by fixture/mock tests; those are not proof of successful access to your institution or account. Local notes, plans, timer and recall work without any connection. Notifications require the app to be running; there is no background system scheduler yet.

## Plugin example

Load `examples/plugins/ascii-uppercase/plugin.json` in Plugins. Its WAT module transforms selected input and cannot import host/WASI functions. ABI version 1 exports memory, `alloc(i32) -> i32`, and `transform(ptr, len) -> i64` with output pointer in the high 32 bits and length in the low 32 bits. Manifests declare `selected-text`; the host enforces a 16 MiB memory ceiling, fuel budget, and input/output limits. Results require an explicit copy or save action.

## Notes Explorer

Click a folder to expand or collapse its branch. Right-click a folder to create a note or subfolder inside it. Search retains the folder path for each matching note. Use the arrow keys to navigate a focused tree and Enter to open a note. Ctrl/Cmd+P opens a note by title, and Ctrl/Cmd+B hides or shows the Explorer.

The note header shows its folder path. Open the **Note** menu to move or pin it, edit tags, copy Markdown, view revisions, or move it to Trash. Choose **Theme → Graphite** for the dark palette from the Explorer preview.

## Drawing canvas

Open **Tools → Canvas** or press Ctrl/Cmd+Shift+B. The canvas opens the most recently saved board on its first visit. Use **Open board** to switch boards. **Draw**, **Erase**, **Text**, and **Select** use the same D, E, T, and V shortcuts as the React canvas. Scroll to zoom and middle-drag or use **Pan** to move the view. Select a text or image object to edit its position, size, or rotation. Use **Copy board** or **Copy object**, then paste onto a canvas. SVG is for sharing and printing, while Board JSON retains editable objects.

Legacy React drawings open as editable copies and keep the original record intact. The first edit autosaves as a new native board. Native copies subsequently save to their own record. PNG and JPEG images render when embedded in the drawing. External image references remain in Board JSON and need a local embedded replacement to export SVG. Legacy strokes use their original sampled points with round joins, so their curves can differ from the original smoothing.

## Remaining compatibility work

Do not delete the React app yet. Native Markdown rendering does not match the old rich editor in every feature; annotation records are preserved in migration and still need native editing support. The native canvas exports SVG and JSON. PNG export and pixel-identical legacy rendering remain open. Math/Mermaid, attachments, task categories, GitHub continuity, full ASCII catalog search, cross-device conflict resolution, and realtime sharing still need work. Exported note bundles do not bundle external files. Exact UI parity and accessibility still require workflow and visual review across screen sizes. The native app is not claimed to be faster until benchmarked.

## Reliability update

Native schema 2 adds recoverable Trash. Moving a saved note to Trash hides it from lists, search and note exports while retaining annotations, revisions, drafts, flashcards and workspace links. Restore it from **Notes → Trash**. Existing schema 1 native copies upgrade when opened; older binaries refuse schema 2. Keep verified backups before upgrades. This cannot reconstruct related data already removed by the older physical-delete implementation.

Task, reminder, workspace, reading, folder and recall forms now retain input until their save is acknowledged. Edits typed during an in-flight save stay in the form. Rejected form input is retained for correction. Unrelated command failures no longer clear pending note/timer saves. Search, workspace-note and history responses are checked against the current selection.

New calendar profiles have persistent independent identifiers, allowing multiple accounts on the same Canvas host or Google `primary` calendar. Existing profiles keep their legacy identity; create a new profile for another account. Canvas requests unfinished planner items using the [documented incomplete-items filter](https://developerdocs.instructure.com/services/canvas/resources/planner). A calendar refresh only removes its own missing records, preserving an event still referenced by another profile.
