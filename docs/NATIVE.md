# Native Rust development build

The `crates/` workspace runs without React, Electron, Node, or a local web server. See the [React parity audit](REACT_PARITY.md) and [platform plan](PLATFORM_PLAN.md) for the status of the native replacement.

## Run and validate

To keep the native desktop app in sync with Rust source changes, install
[`cargo-watch`](https://github.com/watchexec/cargo-watch) once and run the
development build through it:

```sh
cargo install cargo-watch
cargo watch -x 'run -p flowstate-desktop'
```

When watched source changes, `cargo-watch` stops the current debug app, rebuilds
it, and launches it again. The debug app uses the normal native user-data
directory, so it opens the same native workspace as an installed build. Launch
it with this command while developing, and close any installed copy first to
avoid running two app instances against the same workspace. This does not
replace the separately installed release binary. Save your work before changes
that trigger a restart.

Run a single debug build without watching, or validate the workspace, with:

```sh
cargo run -p flowstate-desktop -- --db /path/to/native-workspace.db
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo run -p flowstate-desktop -- smoke
```

To compare pages with the web app, render them offscreen from a disposable copy of a workspace. The test writes PNGs at 1280 and 520 points wide and opens the named note in Preview and Edit. Set `FLOWSTATE_SCREENSHOT_SEED=1` and use a new database path for a demo workspace and additional tour captures, including the 1920-point layout.

```sh
FLOWSTATE_SCREENSHOT_DB=/tmp/copy.db FLOWSTATE_SCREENSHOT_DIR=/tmp/shots \
FLOWSTATE_SCREENSHOT_NOTE="Note title" \
  cargo test -p flowstate-desktop --locked capture_pages -- --ignored
```

Use Rust 1.92 or newer (required by the locked dependency set). This checkout is validated on Rust 1.99.1; the lower declared toolchain compatibility has not been tested. Linux builds need the usual native windowing/graphics dependencies and ALSA development libraries for optional audio input. No microphone is opened until Start is selected.

## Migrate safely

Close the old app before migrating when possible. Use a **new destination**:

```sh
cargo run -p flowstate-desktop -- migrate /path/to/electron.db /path/to/native-copy.db
cargo run -p flowstate-desktop -- --db /path/to/native-copy.db check
cargo run -p flowstate-desktop -- --db /path/to/native-copy.db
```

Migration uses SQLite backup, validates table counts and database integrity, and refuses overwrites. Native startup refuses an original legacy database; migrate a copy first. Keep the original and a separate backup until you have verified your own content.

## Available in the native build (Phases 1–4 · `v2.4.0`)

- **Core workspace (always on)**: FOCUS dashboard, theme palettes (including System & Omarchy), stopwatch/focus sessions, activity grid, tasks with categories/recurrence, reminders, nested Markdown Notes Explorer, 5-stage **Knowledge lifecycle** (`Captured → Processing → Structured → Validated → Mastered`), SQLite FTS5 full-text search, autosave, recovered drafts, revisions, recoverable Trash, native `RaTeX` math + derivation step checker, BibTeX/RIS & Crossref DOI citations, selected-note bundles, Markdown/LaTeX/PDF export, verified SQLite backup, and AES-256-GCM encrypted backups + optional private GitHub sync.
- **Technical Diagrams & Engineering Studio (`technical-diagrams`, `cad-openscad`, `interactive-plots`, `code-runner`, `drawing-canvas`)**: inline double-click visual editor for CircuiTikZ, TikZ, Geometry, and Network Topology blocks directly inside notes (with theme-matched SVG backgrounds and lossless raw-line preservation), WaveDrom timing/register diagrams, Schemdraw Python schematics, Mermaid, DBML, raw SVG, ASCII diagrams, slider-driven 2D/3D math plots, built-in parametric OpenSCAD 3D CAD engine with orthographic views and STL/SVG export, executable local code cells, and infinite freehand drawing boards.
- **Diagnostics & Inline Completion (`academic-linter`, `ai-assistant`)**: deterministic 8-category linter & Problems panel (`Ctrl/Cmd+Shift+M`) + `flowstate lint` CLI; offline Tier-0 `Tab`/`Esc` completion (`[[wiki links]]`, `[@citations]`, glossary, LaTeX, fenced blocks, CircuiTikZ/TikZ/Geometry/Network) + explicit `Ctrl+Space` Tier-1 AI continuation; configurable OpenAI-compatible, Ollama, and Anthropic streaming adapters + offline handwriting OCR.
- **Learning Intelligence (`learning-intelligence`)**: Active Recall flashcards, weak-card practice exams, structured Question Bank (Multiple Choice, Numeric with unit/tolerance, Short Answer, Proof/Derivation) with deterministic grader, FSRS-decayed Concept Mastery tracker, automatic Mistake Journal (5 categories, repetition counters, retry & auto-resolve), cycle-safe Knowledge Dependency Graph with recursive prerequisite gap diagnosis, and Exam Coach.
- **Academic Planning (`academic-planner`)**: Course & research workspaces, Canvas LMS & Google Calendar sync, Fixed Commitments & Protected Sleep schedule, automatic Syllabus/Mastery Workload Estimator, Constraint-Based Adaptive Routine Generator (7/14-day clock-slotted blocks, >80% overload warnings, one-click Apply to Study Plan & Sync Availability), and Knowledge Debt recovery tracking.
- **Modular Plugins**: Built-in Feature Plugins + one-click presets (*Core notes only*, *Engineering*, *Research & study*, *Full workspace*) under **More → Plugins**, alongside sandboxed WebAssembly text-transform extensions.

## Plan and review a study week

**Study → Workspaces** lists course and research workspaces beside the create and edit form. Select one to see its linked notes, or use **Edit** to change its name, kind, or description.

Open **Study → Study plan** to see the next suggested action. It prioritizes unfinished blocks due today or earlier, then due recall cards, then upcoming study. Filter by workspace to follow one course or project.

Open **Availability** in Study Plan to set weekday limits shared across workspaces. Enter `0` for a day off, or use **Date overrides** for an exam, lab, or holiday. The planner and move dialog use the saved limits. If a new limit leaves a day over capacity, the plan flags that day and keeps the existing blocks available to move. SQLite copies carry the schedule. Encrypted portable restores use the receiving database’s availability preferences.

Open a block’s **⋯ → Move to another date** menu to reschedule it. A move checks the latest linked deadline and the unfinished workload across all workspaces. Review the date and budget before saving.

In **Study → Progress**, compare planned and recorded focus minutes by day and see how much of the plan is marked complete. Move between weeks or filter by workspace. Review grades use the card’s current workspace and the review’s local date.

### Fixed commitments, adaptive routine & knowledge debt

Under **Study & research** (gated by the **Academic Planner** plugin in **More → Plugins**):

- **Capacity & routine**: configure protected sleep hours, recurring weekly fixed commitments (university, work, commute, meals, personal, exercise), rest days, contingency buffer, session duration, and overload threshold (default 80%). Sync computed weekly capacity directly into **Study Availability**, add syllabus/exam goals to estimate Conceptual / Problem Solving / Active Recall / Mock Exam hours from live concept mastery, and generate a 7-day or 14-day clock-slotted routine with one-click **Apply routine to Study Plan** (sleep is never silently cut).
- **Knowledge debt**: tracks unprocessed `Captured`/`Processing` notes, weak/pending concepts, overdue flashcards and questions, open Mistake Journal entries, and overdue study blocks, reporting total recovery effort and scheduling a realistic daily debt recovery budget inside the adaptive routine.

## Research sources and citations

Select a workspace under **Study → Reading & sources**. Open **Bibliography** to import UTF-8 BibTeX or RIS files, export the workspace bibliography, or look up a DOI in Crossref. A lookup sends the DOI to Crossref and shows the title and citation before you add it. **Add reading** also accepts a DOI and title for manual entry.

Imports keep the common citation fields, including authors, year, venue, publisher, volume, issue, pages, DOI and web link. Existing duplicates stay in the library, and distinct works sharing a citation key get different keys. Previews abbreviate long author lists, and bibliography exports retain the full list and include plain reading links in the selected workspace. The importer reads each entry’s own fields and resolves BibTeX string abbreviations. Inherited BibLaTeX fields and local attachment paths are outside this importer’s coverage.

Find a paper by title, author, DOI or citation key. Use the source’s **⋯** menu to copy the reference or BibTeX. **Take notes** starts an evidence note with its reference and source link. Citation-bearing encrypted backups require this native version or newer. PDF viewing continues through source links. [Crossref REST API](https://www.crossref.org/documentation/retrieve-metadata/rest-api/)

## Connections

Use Connections in the clock card or Settings. Supply a credential for the session, name an environment variable, or enable **Remember this credential on this device** to encrypt it with a local key. Portable workspace backups exclude connection credentials. Canvas uses a token. Google supports an access token, a configured refresh-token flow, or API keys for public calendars. Set up OAuth credentials in Google before adding a private calendar.

Network adapters are covered by fixture/mock tests; those are not proof of successful access to your institution or account. Local notes, plans, timer and recall work without any connection. Notifications require the app to be running; there is no background system scheduler yet.

## Plugin example

Load `examples/plugins/ascii-uppercase/plugin.json` in Plugins. Its WAT module transforms selected input and cannot import host/WASI functions. ABI version 1 exports memory, `alloc(i32) -> i32`, and `transform(ptr, len) -> i64` with output pointer in the high 32 bits and length in the low 32 bits. Manifests declare `selected-text`; the host enforces a 16 MiB memory ceiling, fuel budget, and input/output limits. Results require an explicit copy or save action.

## Notes Explorer

Click a folder to expand or collapse its branch. Hover a folder to add a note or subfolder inside it, or to delete it. Hover a note to pin it, mark it important, or move it to Trash. Each delete asks for confirmation first, and Delete on a focused row does the same. A folder shows how many notes it holds, including subfolders. Pinned and important notes are marked in the tree. The tag chips under the search box filter the tree, and typing `#tag` in search does the same. Right-click a note to open it beside the current one. Search retains the folder path for each matching note. Use the arrow keys to navigate a focused tree and Enter to open a note. Ctrl/Cmd+P opens a note by title, and Ctrl/Cmd+B hides or shows the Explorer. The sidebar button sits just left of **EXPLORER**. On narrow screens, reopen the drawer with the button next to **Notes**.

### Editor tour

Open **More → Features** or press **F1** and choose **Explore features**. Select a category or search for a topic such as `vector fields`. **Try it →** jumps to a working example, and **Open →** takes you to the tool. Press Enter in the search field to open the first match.

When no note is open, **Notes** shows the editor tour. With a note open, use **F1 → Open editor tour** to browse examples without replacing your draft. Choose **Jump to** to switch sections. In a long note, hover over the marks on the right edge to see the section outline and click a heading to jump there.

**Edit a copy** creates a separate note that autosaves normally. When you open an example from Features, the cursor starts at that section in the copy. **F1 → New note from editor tour** also creates a copy. **New note** starts blank.

### Edit and live preview

Saved notes open in Preview. Choose **Edit** or press Ctrl/Cmd+E to write. With at least 960 points available for the note, Markdown appears on the left and a live preview on the right. Both panes share a single draft, title and undo history. The note area stays centered up to 1920 points wide. **Sync scroll** keeps both sides on the same text, block by block, down to the last line. Scroll either side and the other follows. Preview also follows the text cursor when you type or click, even if the source itself doesn't move. Turn it off to keep a figure in view as you type elsewhere.

Use **Split** or Ctrl/Cmd+Shift+E while editing to switch between side-by-side and full-width editing. The device remembers this choice. Narrowing the window, opening a reference note, or expanding a sidebar can reduce the space to a single pane. Ctrl/Cmd+E still switches between Edit and Preview. Widen the note area again to resume the preferred layout.

The formatting toolbar applies bold, italic, strikethrough, inline code, headings, lists, task lists, quotes, rules, wiki links, links, tables, equations and code blocks to the selection. **Insert** at the end of the toolbar lists every block.

### Equations

Write inline math as `$x^2$` or `\(x^2\)`, and display math as a `$$` or `\[ … \]` block, as AI answers and LaTeX sources often do. Preview renders KaTeX-compatible LaTeX, including matrices, `cases`, `aligned`, `\text`, and `\mathbb`. A formula that cannot be rendered appears in red; hover over it to see the error. Right-click a rendered equation to copy its LaTeX.

**∑** in the Edit toolbar opens the LaTeX templates dropdown. Each category opens as a submenu that lists templates with a rendered preview. The list includes all of the web editor's templates plus piecewise functions, aligned equations, vectors, and other notation. Type in the dropdown's search field to get a flat list of matches by name or command. Click inserts inline math, while Shift+click or **Insert as block** inserts a `$$` block. Press Enter to insert the first match. Inside an existing equation, a template adds only its command. The first short argument is selected so you can type over it. Typing `/frac` or another template name on a blank line also finds templates.

In single-pane Edit, a rendered preview appears beside the equation under the cursor and shows any LaTeX error. In split mode, the right pane displays the result. **Outline** jumps to sections. Use `[[Note title]]` for a link, `[[Folder/Note title|label]]` to disambiguate titles, and **Backlinks** to see notes that link to the page. **Note** holds properties, history, recall card creation, capture, copying, and Trash. **Note → Reading focus** hides the workspace chrome. Press Escape or use **Exit focus** to return.

Inline `$…$` and display `$$…$$` math render using RaTeX. The reader also supports highlighted code, Markdown callouts, Mermaid and DBML diagrams. Use the page menu (Ctrl/Cmd+G) to choose the paper and pattern. Embedded PNG/JPEG images render locally. HTTPS images have a **Load preview** control, and video links open in the browser. [RaTeX documentation](https://github.com/erweixin/RaTeX)

### Note header, tags and highlights

Below the title, **Pin** and **Important** toggle the note's flags, and the **Knowledge lifecycle** chip tracks progress from **Captured → Processing → Structured → Validated → Mastered** (with one-click stage advancement, return-to-review on decay, Explorer **Stage** filtering, and linter readiness check `KNOW004`). Each tag appears as a colored chip. Click a chip to filter Explorer by that tag, or its × to remove it. **+ Tag** adds a tag by typing it or by picking one already used in the workspace. The icons beside the title move the note to Trash, open version history, enter reading focus, and toggle **Highlight headings & bullet points**. That setting is on by default and is remembered. It gives sections colored bands and gives bullets and numbers circled markers. **Note** also holds it.

### Page design

![A note in the Manuscript preset with the page menu open](screenshots/note-design.png)

Press **Ctrl/Cmd+G** in a note, or select the grid button above it, to drop down the presets, papers and patterns. **All page settings** leads to **Settings → Notes**, which has every control. A change shows on the open note at once and applies to all notes on this device. The Markdown itself never changes.

Paper covers the whole Preview, from edge to edge. Edit stays plain.

| Control | Choices |
| --- | --- |
| Presets | Flow, Manuscript, Exercise book, Lab book, Cornell, Blueprint, Chalkboard, Terminal |
| Type | Inter, EB Garamond, Space Grotesk or monospace; 13–26 pt; line width |
| Headings | Coloured bands, Roman numerals in the margin, one size for every level |
| Paper | 20 colours from white to black, or your own; text, links, ink and graphs adapt to it; grain and its size |
| Pattern | Plain, lined, grid, dots, Seyès, Cornell, crosses, graph, millimetre, semi-log, isometric, iso dots, hexagons, staves; red margin line |
| Tables | Grid, lines or gradient |

### Annotate a note

![Handwriting, an arrow, a circle and a sticky note on a page](screenshots/annotations.webp)

Select the pen above a note, or press **Ctrl/Cmd+Shift+A**, to draw on the Preview. The tools appear in a bar above the page. You can draw anywhere on the sheet, including the margins and the space below the text. Ink belongs to the paragraph under it and moves along when you edit the note. It saves on its own, and **Done** or Esc leaves drawing.

| Key | Tool or action |
| --- | --- |
| P or D | Pen |
| H | Highlighter |
| E | Eraser; the right mouse button also erases |
| T / N | Text on the page / sticky note |
| L, A, R, O | Line, arrow, rectangle, ellipse; hold Shift to constrain |
| V | Select with a loop or a box |
| `[` and `]` | Thinner and thicker |
| Ctrl/Cmd+Z, Ctrl/Cmd+Shift+Z | Undo, redo |
| Ctrl/Cmd+C, X, V, D, A | Copy, cut, paste, duplicate, select all |
| Arrows, Delete | Nudge the selection (Shift for ten times as far), remove it |

Hold the pen still at the end of a stroke to turn it into a straight line, arrow or shape. Select a tool a second time for its options. A selection can be recoloured, resized, locked, moved to the front or back, copied to another note, or read as text by the offline AI.

### Properties, embeds, margin notes and queries

These work in any note and stay readable as plain text elsewhere:

| Write | Result |
| --- | --- |
| `key: value` lines between two `---` lines at the top | A table of properties. Lists and `[[links]]` work as values |
| `==text==` | Highlighted text |
| `#tag` or `#tag/part` | A tag that filters the Explorer |
| `> [!tip]- Title` | A callout that starts folded; `+` starts it open |
| `> [!side] Title` | A margin note on wide pages, above the text on narrow ones |
| `![[Note]]` or `![[Note#Heading]]` on its own line | That note or section, kept up to date. A note can't embed itself |

Hover a note link to preview the note. A `notes` block lists notes:

```notes
table status, tags, updated
from #circuits
where status != done
sort updated desc
limit 20
```

- The first line is `table`, `list` or `board by field show fields`.
- `from` takes a folder path or a `#tag`, or several separated by commas.
- `where` compares with `=`, `!=`, `<`, `>` or `contains`. Repeat the line to add conditions.
- Fields are `title`, `tags`, `folder`, `stage`, `updated`, `viewed`, `pinned`, `important`, `words` and any property. A block shows up to 200 notes.

LaTeX export turns properties into the author, date and a table. Highlights become underlines and embeds become references. Query blocks are left out.

### Practice questions and Ask

A `question` block is checked on this device. Numeric answers accept SI prefixes, so `1.2 kohm` and `1200 ohm` match. The tolerance is 1% unless you set one. Use `- [x]` and `- [ ]` lines for a multiple-choice question. A wrong answer never reveals the right one.

```question
What is $2\,k\Omega$ in parallel with $3\,k\Omega$?
answer: 1.2 kohm
tolerance: 1%
hint: Product over sum.
why: $\frac{2 \cdot 3}{2 + 3} = 1.2$
```

With the AI plugin on, point at a paragraph, list item, callout or equation and select **?** beside it to open the tutor with that part quoted. Nothing is sent until you press send.

### Step checker

Each run of display equations is checked as a derivation. A line such as `= 4x` or `&= 4x` must equal the line before it. A line that states an equation, such as `2t + 3 = 7`, must keep a solution of the equation before it. When a step doesn't follow, a note under the equation names the kind of slip: a sign, a factor, a constant, or the algebra in general. The note gives a hint, never the corrected line. **Why?** shows the numbers behind the hint. **Ask the tutor** sends the equation to your AI connection with a hint-only prompt. The header shows **N steps to recheck** in both Preview and Edit. Click it to jump to the first one. The checker runs offline. It understands arithmetic, powers, roots, fractions, trigonometric, exponential and logarithmic functions, and absolute values. It skips lines with sums, integrals, limits, inequalities or ±. Handwriting transcriptions are checked in the review step before they go into a note.

### Code cells, plots and export

A fenced code block in Python, JavaScript, Bash, Ruby, Lua, Perl, R or Julia gets a **Run** button in Preview. The code runs on this computer with that language's interpreter. Output and errors appear under the block, and a run stops after 20 seconds. Nothing runs until you press **Run**.

#### Graph an equation or a table

![A charging curve opened from its equation](screenshots/equation-graph.webp)

Select **Visualize** under a display equation. Flow State works out what can be drawn, gives each remaining letter a slider, and takes values from the note when it defines them, such as `$R = 4.7\,\mathrm{k\Omega}$`. Choose what runs up, what runs across, and optionally a third letter as depth for a 3D surface. **Keep in note** writes the graph below the equation as a `plot` block with the sliders where they are now. **Copy** puts the same block on the clipboard.

A table with numbers in its columns offers **Plot & fit**, which plots them and picks the best fit.

#### Interactive plots

In Edit, type `/plot` on a blank line and choose a starter. You can also paste this block into a note and move the slider in Preview to see how the tangent and shaded area change.

```plot
c = 1.5 from -2 to 2
y = x^3/3 - x
derivative of x^3/3 - x
tangent to x^3/3 - x at c
integral of x^3/3 - x from 0 to c
x from -2.5 to 2.5
```

Press ▶ to animate a slider. Hover over a curve to read values, drag to pan, use Ctrl+scroll or pinch to zoom, and double-click to reset the view. Points that depend on a slider can be dragged. Item colours are chosen to stay apart for colour-blind readers and adapt to light and dark paper.

Write one expression per line. Try `y < x^2` for a shaded region, `(2, 1) A` for a labeled point, or `r = cos(4*theta)` for a polar curve. Combine `field (-y, x)` and `(cos(t), sin(t))` to draw a vector field and a circular path. Any other relation between x and y also draws: `x^2 + y^2 <= 9`, `x*y = 1` or `|z - 1 + 2i| < 2` in the complex plane. Write `3i + 4j` or `vector (2, -1) v from (1, 1)` for an arrow with its length. For a 3D surface, put `z = sin(x)*cos(y)` in its own plot block and drag to rotate.

More lines a plot understands:

| Write | To draw |
| --- | --- |
| `y = {x < 0: -x, x >= 0: x^2}` | A function in pieces |
| `y' = x - y` and `y(0) = 1` | A differential equation with its slope field and a solution |
| `points (0, 1), (1, 3), (2, 7)` and `fit exponential` | Measurements with a best fit |
| `limit of sin(x)/x at 0` | A limit |
| `area between x and x^2 from 0 to 1` | An area between two curves |
| `a(n) = 1/n` | A sequence |
| `matrix [2, 1; 0, 1]` | What a matrix does to the plane |
| `contours of x^2 - y^2` | Lines of equal height |
| `flow from (1, 0)` | Where a field carries a point |
| `(cos(t), sin(t), t/4)` | A curve in space |
| `x^2 + y^2 + z^2 = 9` | A solid |
| `log x`, `equal axes`, `axes V, P` | Logarithmic axes, equal units, other letters |

#### Export

Exported plots use the slider values written in the note. To keep a particular value, change the number after `=` in the slider definition before exporting.

**Note → Export** saves the note as Markdown or as a standalone LaTeX article. In the LaTeX article, equations stay LaTeX, tables become `tabular`, code becomes `listings`, and plots become `pgfplots`. Export can also save a PDF typeset with tectonic, latexmk, xelatex or pdflatex, whichever is installed.

### Tabs, side by side, and related notes

Notes you open become tabs above the page. Middle-click or × closes a tab. Right-click a tab, or a note in Explorer, and choose **Open beside** to read a second note next to the editor. **Edit** in that pane swaps the two notes. Below 800 points of available space, the reference moves into a compact bar. Select its title to swap or × to close it. Flow State reopens your tabs and last note when it starts. Under each note, **Related notes** suggests unlinked notes that share rare words or tags, with the reason. **Link** adds them to a "Related" section.

### Study numbers, practice exams & Learning Intelligence

Under **Active recall** (gated by the **Learning Intelligence** plugin in **More → Plugins**), switch between five tabs:

- **Active recall**: spaced-repetition flashcards, study numbers, mastery by topic, and weak-card practice exams (**Start an exam**).
- **Question bank**: create and drill structured **Multiple choice**, **Numeric** (with tolerance, fractions, scientific notation, and unit checking), **Short answer** (keyword coverage), and **Proof / Derivation** questions linked to concepts, notes, and workspaces.
- **Concept mastery**: tracks mastery strictly from validated attempts with FSRS-inspired stability and time decay, accuracy, average response time, and weakest-first recommendations.
- **Mistake journal**: automatically logs missed validation attempts with category (*Conceptual*, *Calculation*, *Memory*, *Misreading*, *Methodology*), repetition counts, root-cause notes, review scheduling, and one-click retry.
- **Prerequisite graph**: cycle-safe directed prerequisite DAG showing mastered, learning, weak, and pending concepts with recursive prerequisite gap diagnosis before drilling advanced topics.

### Exam coach

**Study → Exam coach** plans to an exam. Choose an imported exam or deadline, or type the exam and its date, then enter how many hours of learning are left. The coach keeps a protected revision window before the exam, set in months and days. By default it is eight weeks when the exam is six months or more away, four weeks from three months, two weeks from one month, and otherwise a third of the time left. Learning has to finish before the window, which is only for practice, past papers, recall cards and mock exams.

- **How you study** sums up the last four weeks: focus minutes a day, active days, session length, how much of the planned block time you completed, your best hours, and due and weak recall cards.
- **Plan** shows a timeline. Learning gets even minutes per study day; revision gets three quarters of the window's free time. Both stay within your daily time or weekly availability, after blocks you already have. If you usually complete less than you plan, the coach compares the plan with what a study day really yields.
- **Warnings** flag falling behind pace, no learning time left, a revision window shorter than recommended, missed days in a row, overdue blocks, an overloaded day, weak cards close to the exam, and imported exams without a plan.
- **Apply plan** adds "Learn · …" and "Revise · …" blocks to the selected workspace. **Rebalance missed learning** moves missed Learn blocks into the days before revision starts.
- **Ask the coach** sends only the numbers, never note text or titles, to the local AI (or your chosen connection) and streams a routine for the week with advice. Nothing is applied unless you do it.

### Study templates

| Template | Workflow |
| --- | --- |
| Clinical concept review | Organize mechanism, anatomy, concept comparisons, and recall prompts using de-identified study material. |
| Design decision | Capture requirements, alternatives, trade-offs, and verification. |
| Laboratory notebook | Record measurement units, uncertainties, equations, and reproducible results. |
| Worked proof | Separate assumptions, definitions, proof steps, and checks. |
| Paper review | Link sources and trace each claim to a page, figure, or other evidence. |

Open the templates from the Notes landing page or **Note → New from template**. Use **Note → Create recall card** to keep a card linked to its saved source note.

### Circuits, Geometry & Network diagrams (CircuiTikZ / TikZ)

Write a diagram in a ```` ```circuitikz ````, ```` ```tikz ````, ```` ```geometry ````, or ```` ```network ```` block, or paste a bare `\begin{circuitikz} … \end{circuitikz}` environment into a note. Flow State draws it natively on the active app background, without a TeX installation. Double-click the rendered diagram or its code block in Preview to turn that diagram area into an interactive inline visual canvas (drag/place passive parts, sources, logic gates, nodes, geometry shapes — triangles, right angles, angle arcs, points, vectors, dimension/dashed lines — and network topology icons — client, router, switch, server, database, cloud — inspect labels, undo/redo, and export SVG/PNG/LaTeX without leaving the note). Component labels such as `$R_1$` render as LaTeX. The **∑** LaTeX dropdown has a **Circuits (CircuiTikZ)** submenu with nine starting circuits: a voltage divider, RC low-pass, RLC series, inverting amplifier, LED with resistor, switch and lamp, NPN common emitter, meters, and a logic gate. Search in the dropdown also finds them.

#### Wire and edit a schematic

[Desktop layout](screenshots/circuit-editor.png) · [Narrow layout](screenshots/circuit-editor-narrow.png)

1. In Preview, double-click a circuit, press **W**, and click a highlighted pin. Move the pointer to preview the route. Click the destination or drag directly between pins. Hold **Shift** when finishing to continue from that endpoint.
2. Press **Space** to cycle horizontal-first, vertical-first and straight wires. An endpoint on a wire makes a branch with a dot. Wires that simply cross remain separate. The route controls apply to wires. Devices and arrows connect their two endpoints directly.
3. Press **V** and drag a device to move it with its wires. Drag a selected segment’s end handle to reconnect it. **Snap** controls pin and wire attraction, grid snapping, connected movement and wire routing. **View** lets you hide the grid or choose square, 45°, triangular or isometric layouts with a step in centimeters.
4. Use **Position** to enter coordinates for a node or move a component by its start point. Arrow keys move one step, **Shift** moves five, **R** rotates a selection and **Ctrl/Cmd+D** duplicates it. Double-click a part to change its label. **Ctrl/Cmd+Z** undoes a change and **Ctrl/Cmd+Shift+Z** redoes it.
5. Drag across empty space to select everything inside the box. **Shift**-click adds or removes a part and **Ctrl/Cmd+A** selects all. A group moves, rotates, duplicates and deletes together. **Ctrl/Cmd+C**, **X** and **V** use TikZ text, so parts can go to another diagram or come from a `.tex` file.
6. Use **H** or middle-drag to pan, Ctrl+scroll or pinch to zoom and **F** to fit. **Esc** cancels a gesture before leaving the tool or closing the canvas. **Done** returns to the note.

Turn on **Check** to find loose ends, missing grounds, shorted parts and conflicting sources. Select a message to center it. When every part has a value, the canvas shows the DC voltage of each net and a table lists the voltage, current and power of each part. Diodes, Zeners and LEDs use fixed drops and op amps are ideal; the panel states each assumption. It is a DC check, not a transient or AC simulation. Transistors aren't solved. **Export → Copy SPICE netlist** continues in ngspice, LTspice or KiCad.

For dense logic circuits, the overview hides repeated gate and pin captions. Zoom in or use **View → Show all pin labels** to see them. **View → Compact symbols** gives the diagram more space. A count next to **LaTeX** marks commands that appear only in the source.

**Templates** includes electrical examples and editable TikZ drawings for decision trees, state machines, commutative squares, a Bell pair, timing, a wireframe cube, benzene and an XOR Karnaugh map. These use basic drawing elements. For interactive data and 3D surfaces, use the separate `plot` note block. For signal descriptions, use `wavedrom`.

**Import** under Templates replaces this diagram with UTF-8 `.tex`, `.tikz` or `.circuitikz` source. Undo restores the original. The canvas reads a subset of TikZ, up to 64 KiB and 512 editable elements. Some custom commands are retained only in source and visual edits can normalize styling. Keep an original copy of complex TeX. **Export** copies source or an image, saves SVG, PNG or standalone TeX and offers PDF with a local `rsvg-convert` installation. With only a TeX engine available, PDF typesets the document instead. Only typeset trusted source.

The renderer understands the common `to[…]` bipoles (resistors, capacitors, inductors, sources, diodes, LEDs, switches, lamps, fuses, meters), `node[…]` shapes (grounds, supply rails, op amps, BJTs, MOSFETs, logic gates) and their anchors, poles such as `*-o`, `coordinate`, `($(a)!0.5!(b)$)` calculations, `-|` and `|-` paths, and `l=`, `a=`, `v=` and `i=` annotations with units. It also draws filled shapes (`\fill`, `\filldraw`, `fill=gray!20`), `cycle`, arcs, curves, grids, `scope` shifts, `\foreach` loops, simple `\def` and `\newcommand` macros, gates with `number inputs=3`, and text in several lines with `align`, `font` and `\hspace*`. A whole document from `\documentclass` on works; the preview skips its preamble. Slips such as `circutikz` in the name of the block are understood. A part it does not know is drawn as a labelled box. **Note → Export → LaTeX** keeps each circuit as a real `circuitikz` environment and adds `\usepackage{circuitikz}` only when a note has circuits. [CircuiTikZ manual](https://ctan.org/pkg/circuitikz)

### Timing diagrams, Schemdraw and SVG

A ```` ```wavedrom ```` block draws a [WaveDrom](https://wavedrom.com/tutorial.html) timing diagram from WaveJSON, written as in the WaveDrom editor (unquoted keys and single quotes are fine). Clocks (`p`, `n`, `P`, `N`), levels (`0`, `1`, `l`, `h`), `x`, `z`, data boxes (`=` and `2`–`9`, labelled from `data`), gaps (`|`), groups, `period`, `phase`, `head` and `foot` text with `tick` and `tock` numbers, and `config.hscale` are drawn. A `reg` diagram draws register bit fields with `bits`, `name`, `attr`, `type` and `config.lanes`. Arrows between nodes (`node` and `edge`) are not drawn yet; the preview says so.

A ```` ```schemdraw ```` block, or a `python` block that imports schemdraw, previews a [Schemdraw](https://schemdraw.readthedocs.io) circuit without running Python. Flow State reads the common subset: `with schemdraw.Drawing() as d:` or `d += …`, element directions and lengths, `.at()`, `.to()`, `.tox()`, `.toy()`, labels (including `['+', '$v$', '-']` voltages and current labels), dots, `d.push()` and `d.pop()`, named elements and their anchors, op amps, transistors, logic gates, `for` loops and f-strings. Lines it can't read are listed under the drawing. **Render with Python** runs the block with your `python3` and the schemdraw package (installed with `python3 -m pip install schemdraw`) and shows that drawing instead; **Built-in preview** switches back. Nothing runs until you click, and a run stops after 20 seconds. **Note → Export → LaTeX** turns Schemdraw blocks into `circuitikz` figures.

A ```` ```svg ```` block shows its SVG drawing on the active app background. Images and fonts from files or the web are not loaded.

### Inline Completion & Built-in Feature Plugins

While editing a note, Flow State provides instant offline Tier-0 completion for `[[wiki links]]`, `[@citations]`, glossary terms, LaTeX commands, fenced block languages, and CircuiTikZ/TikZ/Geometry/Network syntax. Press **Tab** to accept a suggestion, **Esc** to dismiss it, or **Ctrl+Space** to request a lightweight Tier-1 AI continuation when the AI Assistant plugin and an AI connection are configured.

Heavy and specialized capabilities (Technical Diagrams, 3D CAD / OpenSCAD, Interactive Plots, Code Runner, Academic Linter, AI Assistant, Drawing Canvas, Learning Intelligence, Academic Planner) are modular built-in plugins managed under **More → Plugins**, with one-click workspace presets (*Core notes only*, *Engineering*, *Research & study*, *Full workspace*).

### Built-in Linter & Problems Panel

Press **Ctrl/Cmd+Shift+M** or click the header diagnostic badge to open the **Problems** panel. Flow State runs deterministic offline linting across Markdown structure, LaTeX math (validated with RaTeX), TikZ & CircuiTikZ semantics/connectivity, fenced code blocks (JSON, DBML, Mermaid, language tags), broken `[[wiki links]]` & footnotes, knowledge hygiene, and accessibility. Click any diagnostic to jump directly to its line in Edit mode, toggle individual rules, or run the linter headlessly via `cargo run -p flowstate-desktop -- --db /path/to/workspace.db lint`.

**Insert** in the Edit toolbar has a starting example for each of these blocks.

### CAD models (OpenSCAD)

An ```` ```openscad ```` (or ```` ```scad ````) block becomes a 3D part inside the note. Flow State runs the [OpenSCAD](https://openscad.org/documentation.html) code itself, so nothing needs to be installed:

- **Turn and zoom.** Drag the view to turn the part. Pinch or press Ctrl and scroll to zoom. Double-click, or press **Home**, to reset. **Top**, **Front** and **Right** look straight along an axis.
- **Sliders.** Top-level numbers become sliders, as in OpenSCAD's Customizer. A comment such as `width = 80; // [40:5:200] Plate width` sets the range, the step and the label. `/* [Group] */` headings group them, and anything after `/* [Hidden] */` stays hidden. `true`/`false` values get a checkbox. The part rebuilds as you drag. **Apply to note** writes the values into the code, **Reset** goes back, and **Copy code** copies the code with the new values.
- **Numbers.** The panel shows the bounding box in millimetres, the volume and the mass. The material comes from a `// material: Aluminium 6061` line, a `density = 2.70;` variable (g/cm³), or the **Material** list, which has 20 common plastics, metals and woods. Choosing a material and pressing **Apply to note** rewrites the `// material:` line.
- **Drawing views.** Top, front and right views with overall dimensions sit under the part.
- **Export.** **Save STL…** writes the mesh in millimetres for slicers and other CAD tools. **Save drawing…** writes an A4 SVG sheet: third-angle top, front and right views at a standard scale, a 3D view, dimensions, and a title block with the material, mass and volume.
- **Exact meshes.** When the `openscad` program is installed, **Render with OpenSCAD** builds the exact mesh with it (it stops after three minutes) and the numbers drop their "≈". **Built-in preview** switches back.

The built-in interpreter covers what parametric parts use: variables, `module` with `children()`, `function` and function literals, `if`, `for`, `let`, `intersection_for`, list comprehensions (`for`, `if`, `each`, `let`), ranges, `echo` and `assert`, and the usual maths, list and string functions (trigonometry in degrees, as in OpenSCAD). It draws `cube`, `sphere`, `cylinder` (cones, `d`/`r1`/`r2`, `center`), `square`, `circle`, `polygon` with `paths`, `linear_extrude` (`height`, `center`, `twist`, `scale`), `rotate_extrude` (with `angle`), `translate`, `rotate`, `scale`, `mirror`, `multmatrix`, `resize`, `color`, `union`, `difference`, `intersection`, `offset`, `hull` and `minkowski`, and the `*`, `!`, `#` and `%` modifiers.

The preview samples the shape as a distance field, so booleans are exact but sharp edges are rounded by about one grid cell (the **ⓘ** note gives the size); volume and mass are shown with "≈" and usually agree with an exact mesh to within about 1 %. Curves are smooth; a `$fn` from 3 to 24 gives faceted circles and cylinders, such as hexagonal nut traps. `minkowski()` is exact with a sphere or circle and is otherwise drawn as its convex hull. `polyhedron`, `text`, `import`, `surface`, `projection` and `include`/`use` files aren't in the built-in preview; it lists anything it left out under the part, and **Render with OpenSCAD** draws them. Errors name the line.

**Insert → OpenSCAD part** adds a starting block. **Note → New from template → New engineering project** creates a folder with six linked notes: Requirements (with a Mermaid workflow), Specifications, Calculations (beam stress, deflection and mass in LaTeX), Material selection, Manufacturing (process plan and an inspection table), and a CAD model with a parametric mounting plate. The CAD model opens first. **Note → Export → LaTeX** keeps OpenSCAD blocks as code listings.

### Handwriting capture

1. Choose **Note → Capture handwriting** or press Ctrl/Cmd+Shift+H to pick a PNG or JPEG photo. From Canvas, choose **Transcribe ink** to use the current board’s freehand strokes.
2. Pick what to recognize: **Auto** (text, equations and circuits on one page), **Text**, **Math** (derivations, symbol by symbol) or **Circuit** (a hand-drawn circuit becomes a CircuiTikZ block).
3. **Using** selects the engine. **Local AI (offline)** is the default and runs a vision model through [Ollama](https://docs.ollama.com/capabilities/vision) on this computer. If Ollama or a vision model is missing, the card under the selector shows the install steps and a **Download** button for the suggested model; nothing downloads until you click it. Any connection from **Settings → AI** can be chosen instead. An online connection shows which server receives the image before you send it.
4. Press **Recognize**, then compare the result with the photo. Switch between **Markdown** and **Preview** to check equations and circuits. Copy it, create a note, or append it to the current note.

Offline recognition sends only the prepared image and prompt to the loopback endpoint. Accuracy depends on the model, the handwriting and the image quality. Use de-identified educational material. API fixtures verify the request formats for Ollama, OpenAI-compatible and Anthropic vision requests. Live recognition was not tested with an installed vision model.

## Keyboard and appearance

Open **More → Commands & shortcuts**, press F1, or press Ctrl/Cmd+K. Search by command, shortcut, or note title. Use ↑ and ↓ to select a result and Enter to run it. Ctrl/Cmd+P searches note titles alone. Use **More → Help** or Alt+0 for the workflow guide.

| Shortcut | Action |
| --- | --- |
| Alt+Left / Alt+Right | Go back or forward when outside a text field |
| Ctrl/Cmd+, | Open Settings |
| Ctrl/Cmd+Q | Quit Flow State |
| Ctrl/Cmd+Shift+D / N / B | Open Focus, Notes, or Canvas |
| Ctrl/Cmd+B | Toggle the Explorer in Notes or the note graph |
| Ctrl/Cmd+E | Switch an open note between Edit and Preview |
| Ctrl/Cmd+G | Open the page menu: presets, paper and pattern |
| Ctrl/Cmd+Shift+A | Draw on the note |
| Ctrl/Cmd+Shift+E | Toggle live split preview while editing a wide note |
| Tab / Esc | Accept or dismiss offline Tier-0 inline completion while editing |
| Ctrl+Space | Request Tier-1 AI inline continuation while editing (requires AI plugin) |
| Ctrl/Cmd+Shift+M | Toggle the 8-category Problems linter panel |
| Double-click diagram | Open inline visual CircuiTikZ / TikZ / Geometry / Network canvas in Preview |
| Ctrl/Cmd+/ | Search for a block to insert while editing a note |
| Alt+Up / Alt+Down | Move the current Markdown block up or down in Edit |
| Alt+Shift+Down | Duplicate the current block in Edit |
| Ctrl/Cmd+Shift+F | Toggle reading focus in an open note |
| Ctrl/Cmd+Shift+J / R | Quick-add a task or create a reminder |
| Ctrl/Cmd+Shift+Space | Start or pause the focus timer |
| Ctrl/Cmd+Shift+S | Save the current focus session |

Expand Tasks or Reminders in place using the card’s expand control. Press Escape to collapse it. The timer status appears at the bottom of the workspace while running or paused.

Choose **More → Appearance** to use a bundled workspace palette, follow the system’s light or dark preference, or match Omarchy colors. On Linux, System reads the desktop Settings portal on Wayland and X11. Omarchy reads the active palette under `$XDG_STATE_HOME/omarchy/current/theme/colors.toml` (normally under `~/.local/state`) or the older XDG config location. The app refreshes the chosen desktop appearance automatically and uses your workspace palette when no desktop preference is available. [XDG Settings portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html) · [Omarchy theme format](https://learn.omacom.io/books/2/pages/92)

### Vim mode and block insertion

Press **F1**, search for **Vim and editor settings**, enable **Vim mode in notes**, and choose **Save Vim settings**. You can also open the Editor section of Settings. On narrow windows, choose Editor from the section dropdown. Vim is optional and applies only to the note body. Enter Edit to start in Normal mode. The status bar shows the current mode.

Bindings accept up to four keys, including sequences such as `gg`, named keys such as `<Left>` and some control keys such as `<C-r>`. Clear a field to disable that binding. Hover over a field to see its default. Conflicting sequences and reserved application shortcuts prevent saving. Existing custom bindings take priority over newly added defaults. Changes apply to this workspace after a successful save.

| Keys | Action |
| --- | --- |
| `h j k l`, `w b e`, `0 ^ $`, `gg G` | Move by character, line, word, or document. Use counts such as `3j` or `12G`. |
| `W B E`, `{ }` | Move by whitespace-separated words (including punctuation) or jump between paragraphs. |
| `f F t T`, `;` and `,` | Find a character forward or backward on this line. Use `t` or `T` to stop one character short. Repeat the search with `;` or reverse it with `,`. For example, `2f=` finds the second equals sign. |
| `iw aw iW aW` | Target a word on the current line in Visual mode or after an operator. Try `ciw` to replace a word or `daW` to delete a whitespace-separated word and adjoining space. Remapping the component keys also changes these sequences. |
| `i a I A o O`, then Esc | Insert text, then return to Normal mode. Ctrl/Cmd+E switches back to Preview. |
| `v V`, `d c y`, `x` | Select characters or lines, operate over a motion such as `dw`, or repeat an operator for a line such as `dd`. |
| `p P`, `u`, Ctrl+R | Put yanked or deleted text, undo, and redo. Yank also copies to the system clipboard. |

Type `/` on a blank line or press Ctrl/Cmd+/ in Edit to find headings, tasks, equations, tables, callouts, and other Markdown blocks. Use ↑ or ↓ to choose a match and Enter to insert it. The slash works in Insert mode while Vim is enabled. Escape dismisses the picker and leaves the slash in the note.

Hover over a block in Edit. Drag the six dots in the left margin to reorder the block, or click them to move, duplicate, copy Markdown, or draft a recall card. On a saved note, **Create recall card** fills the answer from that block. Supply the question and review it before saving. An existing draft stays intact. Keyboard users can also find these actions with F1.

Each top-level list, table, callout, or fenced code block moves as a unit. A heading moves independently of the paragraphs below it. The editor preserves Markdown and uses the same undo history and autosave as typing. A move can add a blank line to keep neighboring paragraphs separate.

## Settings

**Settings** (More → Settings) is split into sections listed on the left: **Appearance**, **Notes**, **Editor**, **AI**, **Calendars**, **Audio**, and **Updates & data**. The search box at the top of the list finds a setting by name, such as "vim", "font" or "model". On narrow windows the list becomes a dropdown.

- **Appearance**: theme swatches and colours.
- **Notes**: presets, paper, pattern, type, headings and tables, with a sample page beside them.
- **Editor**: the editor font size and Vim mode.
- **AI**: the status of offline AI and its vision and chat models. Each can stay on **Automatic** or use a specific installed model. **Download** fetches the suggested vision model when you click it. Below that are your other connections. **Add connection** offers presets for OpenAI, Anthropic, OpenRouter, LM Studio and Ollama, and checks the address as you type. Removing a connection asks first.
- **Updates & data** shows the installed version and the path to the workspace database. Use **More → Check for updates** to check for a new release. When the original source checkout is available, **Update from source** pulls the current branch with `git pull --ff-only`, builds a release and installs it. Choose **Restart now** to use the new version.

### Notes as files

The workspace is one SQLite database. **Settings → Updates & data → Notes folder** also keeps every note as a Markdown file in a folder you choose, in the same folders as the Explorer. It works both ways: Flow State looks for changes every three seconds, so you can edit the files in another editor, move them, rename them, or keep them in Git or a synced folder.

- Markdown files already in the folder become notes.
- When a note changes on both sides at once, both versions are kept.
- A file you delete moves its note to Trash. If more than five files and over half of the folder disappear together, Flow State writes them again instead.
- A folder that is missing, such as an unplugged drive, is left alone until it returns.
- **Stop using** ends the connection. The files stay.

### Storage and history

Version history keeps one version for each five minutes of writing, plus one whenever a large part of the text is removed. Earlier releases stored a full copy every two seconds. **Storage** shows how much the workspace, the notes and their history take up. **Clean up history…** removes the surplus copies and shrinks the file. It asks first, because removed versions cannot be brought back.

### Speed

Only the notes that changed are read again after a save. Blocks far outside the view are not drawn. Graphs are worked out again only when a slider or the view changes, and code is coloured on another thread. To measure a workspace with 2,000 notes and a 100 KB note:

```sh
cargo test --release -p flowstate-desktop --locked measure_speed -- --ignored --nocapture
```

## Drawing canvas

Open **Canvas** or press Ctrl/Cmd+Shift+B. The canvas opens the most recently saved board on its first visit. Use **Open board** to switch boards. **Draw**, **Erase**, **Text**, and **Select** use the same D, E, T, and V shortcuts as the React canvas. Scroll to zoom and middle-drag or use **Pan** to move the view. Shift-click text and images to select several objects. Drag to move them or use the selection window to rotate, resize, copy or delete them. Export PNG or SVG for sharing or use Board JSON to keep objects editable.

Legacy React drawings open as editable copies. The first edit autosaves as a new native board. Embedded PNG and JPEG images render directly. Replace external board images with embedded files before PNG or SVG export. Saved ink and exports apply the original tension to legacy stroke samples.

Use **More → ASCII diagrams → Browse ASCII Diagrams** to search the external catalog, copy the original text or create a note with the source link. [ASCII Diagrams catalog](https://asciidiagrams.github.io/)

## Remaining compatibility work

See the [feature-by-feature React parity audit](REACT_PARITY.md) for the remaining differences and validation scope.

## Encrypted workspace recovery

Open **Share & backups → Encrypted backups & sync**. Daily local snapshots can use the device key next to the backup directory. Keep that key with local recovery copies. Portable backups use your passphrase and can be restored on another device. Native Flow State can open a portable encrypted backup from React.

A restore preview shows counts for the local workspace and the backup. Confirm before restoring. Flow State verifies the local snapshot still matches the preview and writes an encrypted recovery copy before replacing workspace data.

For private GitHub sync, enter an owner, repository, token and backup passphrase, then choose **Compare native workspace**. Upload or restore after reviewing the difference. Optional periodic sync uploads changes only when GitHub still has the last verified version. Remote changes bring up a comparison for review. Native sync writes `focusflow/workspace.native.enc.json`. **Preview React backup** reads the original React file. The GitHub token and passphrase stay in memory for the current session. [GitHub repository contents API](https://docs.github.com/en/rest/repos/contents?apiVersion=2026-03-10)

## Native packages and updates

The **Native desktop packages** workflow builds Linux x64, Windows x64 and Apple Silicon packages. Workflow dispatch produces artifacts for testing. A stable `native-v` tag matching the Cargo workspace version produces release downloads with a SHA-256 checksum file. The Windows MSI installs per-user into `%LOCALAPPDATA%\Programs\Flow State` (no administrator UAC required), embeds PE version info, icon, and an `asInvoker` Win10/11 manifest, and automatically Authenticode-signs both `flowstate.exe` and the `.msi` when `WINDOWS_CERT_PFX_BASE64` and `WINDOWS_CERT_PASSWORD` repository secrets are configured. **Settings → Updates** checks the native release channel and links to the matching package. Open the downloaded package to install it. Windows installer and macOS bundle checks need their host platforms. [Native packaging workflow](../.github/workflows/native-release.yml)

## Reliability update

Native schema 2 adds recoverable Trash. Moving a saved note to Trash hides it from lists, search and note exports while retaining annotations, revisions, drafts, flashcards and workspace links. Restore it from **Notes → Trash**. Existing schema 1 native copies upgrade when opened; older binaries refuse schema 2. Keep verified backups before upgrades. This cannot reconstruct related data already removed by the older physical-delete implementation.

Task, reminder, workspace, reading, folder and recall forms now retain input until their save is acknowledged. Edits typed during an in-flight save stay in the form. Rejected form input is retained for correction. Unrelated command failures no longer clear pending note/timer saves. Search, workspace-note and history responses are checked against the current selection.

New calendar profiles have persistent independent identifiers, allowing multiple accounts on the same Canvas host or Google `primary` calendar. Existing profiles keep their legacy identity; create a new profile for another account. Canvas requests unfinished planner items using the [documented incomplete-items filter](https://developerdocs.instructure.com/services/canvas/resources/planner). A calendar refresh only removes its own missing records, preserving an event still referenced by another profile.

<!-- Flow State · crafted by I.E.S.S.A.C -->
