# Native Rust development build

The `crates/` workspace runs without React, Electron, Node, or a local web server. See the [React parity audit](REACT_PARITY.md) and [platform plan](PLATFORM_PLAN.md) for the status of the native replacement.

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
- Task categories, due dates, yearly and weekly recurrence options, and editing or removing reminders from the dashboard. Quick Add follows the active category filter. Imported ISO timestamps retain their local calendar date.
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

Notes always open as rendered pages. **Edit** or Ctrl/Cmd+E opens a separate source window and updates the reading view as you type. In that window, **Insert** formats your selection or adds Markdown for a link, equation, table, or other block. **Outline** jumps to sections. Use `[[Note title]]` for a link, `[[Folder/Note title|label]]` to disambiguate titles, and **Backlinks** to see notes that link to the page. **Note** holds properties, history, recall card creation, capture, copying, and Trash. **Note → Reading focus** hides the workspace chrome. Press Escape or use **Exit focus** to return.

Inline `$…$` and display `$$…$$` math render using RaTeX. Long or unsupported formulas retain copyable source. Tables, tasks, code blocks, quotes, and external HTTP(S) links render in the note. The reader caches parsed documents and renders bounded equation textures off the GUI thread. [RaTeX documentation](https://github.com/erweixin/RaTeX)

### Study templates

| Template | Workflow |
| --- | --- |
| Clinical concept review | Organize mechanism, anatomy, concept comparisons, and recall prompts using de-identified study material. |
| Design decision | Capture requirements, alternatives, trade-offs, and verification. |
| Laboratory notebook | Record measurement units, uncertainties, equations, and reproducible results. |
| Worked proof | Separate assumptions, definitions, proof steps, and checks. |
| Paper review | Link sources and trace each claim to a page, figure, or other evidence. |

Open the templates from the Notes landing page or **Note → New from template**. Use **Note → Create recall card** to keep a card linked to its saved source note.

### Handwriting capture

1. Run [Ollama](https://docs.ollama.com/capabilities/vision) on your device with an installed vision model. The app accepts a local model name or an existing loopback Ollama profile.
2. Choose **Note → Capture handwriting** or press Ctrl/Cmd+Shift+H to pick a PNG or JPEG. From Canvas, choose **Transcribe ink** to use the current board’s freehand strokes.
3. Select **Transcribe locally**, review the editable Markdown against the source, then copy it, create a note, or append it to the current note.

The app sends just the prepared image and transcription prompt to the loopback endpoint. Use a locally downloaded model and de-identified educational material. Accuracy depends on the model, handwriting, and image quality. API fixtures verify the request and streaming response. Live recognition was not tested with an installed vision model.

## Keyboard and appearance

Open **More → Commands & shortcuts**, press F1, or press Ctrl/Cmd+K. Search by command, shortcut, or note title. Use ↑ and ↓ to select a result and Enter to run it. Ctrl/Cmd+P searches note titles alone.

| Shortcut | Action |
| --- | --- |
| Ctrl/Cmd+Shift+D / N / B | Open Focus, Notes, or Canvas |
| Ctrl/Cmd+B | Toggle the Explorer in Notes or the note graph |
| Ctrl/Cmd+Shift+F | Toggle reading focus in an open note |
| Ctrl/Cmd+Shift+J / R | Quick-add a task or create a reminder |
| Ctrl/Cmd+Shift+Space | Start or pause the focus timer |
| Ctrl/Cmd+Shift+S | Save the current focus session |

Expand Tasks or Reminders in place using the card’s expand control. Press Escape to collapse it. The timer status appears at the bottom of the workspace while running or paused.

Choose **More → Appearance** to use a bundled workspace palette, follow the system’s light or dark preference, or match Omarchy colors. On Linux, System reads the desktop Settings portal on Wayland and X11. Omarchy reads the active palette under `$XDG_STATE_HOME/omarchy/current/theme/colors.toml` (normally under `~/.local/state`) or the older XDG config location. The app refreshes the chosen desktop appearance automatically and uses your workspace palette when no desktop preference is available. [XDG Settings portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) · [Omarchy theme format](https://learn.omacom.io/books/2/pages/92)

## Drawing canvas

Open **Canvas** or press Ctrl/Cmd+Shift+B. The canvas opens the most recently saved board on its first visit. Use **Open board** to switch boards. **Draw**, **Erase**, **Text**, and **Select** use the same D, E, T, and V shortcuts as the React canvas. Scroll to zoom and middle-drag or use **Pan** to move the view. Select a text or image object to edit its position, size, or rotation. Use **Copy board** or **Copy object**, then paste onto a canvas. SVG is for sharing and printing, while Board JSON retains editable objects.

Legacy React drawings open as editable copies and keep the original record intact. The first edit autosaves as a new native board. Native copies subsequently save to their own record. PNG and JPEG images render when embedded in the drawing. External image references remain in Board JSON and need a local embedded replacement to export SVG. Legacy strokes use their original sampled points with round joins, so their curves can differ from the original smoothing.

## Remaining compatibility work

See the [feature-by-feature React parity audit](REACT_PARITY.md) for the remaining differences and validation scope.

## Encrypted workspace recovery

Open **Share & backups → Encrypted backups & sync**. Daily local snapshots can use the device key next to the backup directory. Keep that key with local recovery copies. Portable backups use your passphrase and can be restored on another device. Native FocusFlow can open a portable encrypted backup from React.

A restore preview shows counts for the local workspace and the backup. Confirm before restoring. FocusFlow verifies the local snapshot still matches the preview and writes an encrypted recovery copy before replacing workspace data.

For private GitHub sync, enter an owner, repository, token and backup passphrase, then choose **Compare native workspace**. Upload or restore after reviewing the difference. Native sync writes `focusflow/workspace.native.enc.json`. **Preview React backup** reads the original React file. The GitHub token and passphrase are supplied for the current session. [GitHub repository contents API](https://docs.github.com/en/rest/repos/contents?apiVersion=2026-03-10)

## Reliability update

Native schema 2 adds recoverable Trash. Moving a saved note to Trash hides it from lists, search and note exports while retaining annotations, revisions, drafts, flashcards and workspace links. Restore it from **Notes → Trash**. Existing schema 1 native copies upgrade when opened; older binaries refuse schema 2. Keep verified backups before upgrades. This cannot reconstruct related data already removed by the older physical-delete implementation.

Task, reminder, workspace, reading, folder and recall forms now retain input until their save is acknowledged. Edits typed during an in-flight save stay in the form. Rejected form input is retained for correction. Unrelated command failures no longer clear pending note/timer saves. Search, workspace-note and history responses are checked against the current selection.

New calendar profiles have persistent independent identifiers, allowing multiple accounts on the same Canvas host or Google `primary` calendar. Existing profiles keep their legacy identity; create a new profile for another account. Canvas requests unfinished planner items using the [documented incomplete-items filter](https://developerdocs.instructure.com/services/canvas/resources/planner). A calendar refresh only removes its own missing records, preserving an event still referenced by another profile.
