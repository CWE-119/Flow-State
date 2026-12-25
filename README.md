<div align="center">
  <img src="web/public/flow-state.svg" width="112" alt="Flow State logo" />
  <h1>Flow State</h1>
  <p>A fast, local notebook for technical study: notes, live graphs, circuits, 3D parts and a study plan in one native app.</p>

  [![Latest release](https://img.shields.io/github/v/release/CWE-119/focus-flow-dashboard?style=flat-square)](https://github.com/CWE-119/focus-flow-dashboard/releases)
  [![Native build](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml/badge.svg)](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml)
  ![Visitor count](https://visitor-badge.laobi.icu/badge?page_id=CWE-119.focus-flow-dashboard)
</div>

![A note on squared paper with handwriting, an arrow and a sticky note](docs/screenshots/annotations.webp)

Write in Markdown, draw on the page, turn equations into live graphs, build circuits and 3D parts, and plan the week you study them in. Flow State is one native program with no browser inside it. It works offline, and your work stays in a SQLite database on your computer. AI, calendar imports and encrypted GitHub sync are optional.

## Highlights

### Equations you can play with

![A capacitor equation opened as a graph with sliders](docs/screenshots/equation-graph.webp)

Select **Visualize** under any equation. Every letter becomes a slider, and you choose what runs along each axis. Flow State marks roots and turning points, reads values and slopes under the pointer, and writes the graph into the note when you want to keep it. Tables of measurements get the same treatment with automatic best fits.

Write a `plot` block for the rest: derivatives, integrals, tangents, limits, inequalities, polar and parametric curves, vector fields, differential equations, matrices, complex numbers, contours, and surfaces and solids you can turn.

### Paper you can write on

| Blueprint paper | Papers and patterns |
| --- | --- |
| ![A note on blueprint paper](docs/screenshots/blueprint.webp) | ![The page menu with presets, papers and patterns](docs/screenshots/note-design.png) |

- 8 presets, 20 paper colours and 14 patterns, from Seyès and Cornell to millimetre, isometric and staves. Text, links, ink and graphs adapt to the paper.
- Pen, highlighter, shapes, text and sticky notes anywhere on the page. Ink moves with the paragraph it belongs to.
- Hold the pen still to straighten a line or shape. Select, recolour, resize or lock what you drew, or let the offline AI read your handwriting.
- The editor itself stays plain: Markdown on the left, the page on the right.

### Circuits, diagrams and 3D parts inside the note

![The inline circuit editor with its wiring check](docs/screenshots/circuit-editor.png)

- Double-click a `circuitikz`, `tikz`, `geometry` or `network` diagram to edit it in place. Wires snap to pins and stay attached when parts move.
- **Check** finds wiring problems and solves DC voltages, currents and power. Export a SPICE netlist, SVG, PNG or TeX.
- `openscad` blocks become 3D parts with sliders, volume and mass for 20 materials, drawing sheets and STL export.
- WaveDrom, Schemdraw, Mermaid, DBML, SVG and ASCII diagrams draw natively, without a browser or a TeX installation.

### Notes that connect

![Markdown and its live preview side by side](docs/screenshots/split-editor.webp)

- `[[Links]]`, backlinks, hover previews, `![[embeds]]`, tags, a note graph, and suggestions for related notes.
- Properties and live queries that show notes as a table, list or board.
- A glossary, BibTeX and RIS citations, DOI lookup, and export to Markdown, LaTeX and PDF.
- Offline completion with Tab, block search with `/`, Vim mode, tabs, a second note beside the first, and a linter for Markdown, LaTeX, diagrams and references.
- A step checker that points out slips in a derivation without giving the answer away.

### Your files stay yours

- Choose a **notes folder** and every note is a Markdown file too. Edit it with any program, keep it in Git, or sync it. Changes flow both ways, and a conflict keeps both versions.
- Full-text search, version history, recoverable Trash and drafts.
- Encrypted backups, and optional encrypted sync through a private GitHub repository.

### Studying, planned

- Spaced-repetition cards, a question bank with checked units and tolerances, and practice exams on your weakest topics.
- Concept mastery that rises only when you answer, a mistake journal, and a map of what to learn first.
- A planner that works around your sleep, lectures and commitments, estimates workload, and warns when a week is too full.
- A focus timer, tasks, reminders, and deadlines from Canvas and Google Calendar.

### Fast on old hardware

Measured on a six-core Ryzen 5 3500 with 2,000 notes, before and after the latest round of work:

| Action | Before | Now |
| --- | --- | --- |
| Open a 5 KB note | 121 ms | 2 ms |
| Open a 100 KB note | 163 ms | 39 ms |
| Draw a 100 KB note, per frame | 12 ms | 1 ms |
| Type in a 100 KB note, per key | 39 ms | 9 ms |
| Database growth over 200 autosaves of a long note | 16 MB | 0.35 MB |

## Download

Get native Linux, macOS, and Windows (per-user MSI without UAC + portable ZIP) installers from [GitHub Releases](https://github.com/CWE-119/focus-flow-dashboard/releases).

## Turn off what you don't need

Notes, equations, search, tasks and backups are always on. Everything else can be switched per workspace under **More → Plugins**, with one-click presets (**Core notes only**, **Engineering**, **Research & study**, **Full workspace**):

| Built-in plugin | Weight | Scope |
| --- | --- | --- |
| `technical-diagrams` | Medium | Inline CircuiTikZ/TikZ/Geometry/Network visual canvas, Mermaid, DBML, WaveDrom, Schemdraw, ASCII |
| `cad-openscad` | Heavy | Parametric OpenSCAD 3D solid engine, shaded viewport, orthographic sheets, STL/SVG export |
| `interactive-plots` | Medium | Graphs from equations, tables and `plot` blocks, with sliders, best fits and 3D surfaces |
| `code-runner` | Light | Local Python/JS/Bash/Ruby/Lua/Perl/R/Julia fenced code execution |
| `academic-linter` | Medium | 8-category deterministic linter & Problems panel (`Ctrl/Cmd+Shift+M`) |
| `ai-assistant` | Heavy | Ollama/OpenAI/Anthropic sidebar, `Ctrl+Space` inline continuation, handwriting OCR |
| `drawing-canvas` | Medium | Infinite freehand whiteboard with ink, text, images, transforms, PNG/SVG export |
| `learning-intelligence` | Light | Active recall, Question Bank, Grader, Concept Mastery, Mistake Journal, Prerequisite Graph, Exam Coach |
| `academic-planner` | Light | Study workspaces, Fixed Commitments, Protected Sleep, Workload/Routine Solver, Knowledge Debt, Calendar Sync |

Sandboxed **WebAssembly** text-transform plugins are also supported (`examples/plugins/ascii-uppercase/`).

## See it live

Press **F1** and choose **Open editor tour**, or open **More → Features**. The tour is a note with a working example of every block. **Edit a copy** lets you change them.

## Run, Verify & CLI

```bash
# Run the native desktop app
cargo run -p flowstate-desktop -- --db /path/to/native-workspace.db

# Run CLI tools against a workspace database
cargo run -p flowstate-desktop -- --db /path/to/native-workspace.db check
cargo run -p flowstate-desktop -- --db /path/to/native-workspace.db lint
cargo run -p flowstate-desktop -- smoke

# Full workspace validation
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build -p flowstate-desktop --release --locked
```

## Documentation & Layout

See the [native development & feature guide](docs/NATIVE.md), the
[Academic OS product blueprint & roadmap](docs/academic-os-product-blueprint.md), and the
[platform plan](docs/PLATFORM_PLAN.md).

| Path | Contents |
| --- | --- |
| `crates/` | Native Rust workspace: `domain`, `storage`, `application`, `desktop`, `ai`, `plugins`, `integrations` |
| `crates/desktop/assets/editor-tour.md` | Built-in live interactive showcase note rendered in the app |
| `packaging/` | Native Linux (`.tar.gz`), macOS (`.dmg`), and Windows (per-user `.msi` + `.zip`) packaging |
| `examples/plugins/` | Example sandboxed WebAssembly plugin |
| `docs/` | Product blueprint, native guide, and roadmap documentation |
| `web/` | Legacy Electron + React app (isolated, maintenance only) |

## License

Licensed under the [GNU Affero General Public License v3 or later](https://github.com/CWE-119/focus-flow-dashboard/blob/main/LICENSE) (AGPL-3.0-or-later). The EB Garamond font is by the EB Garamond Project Authors, under the [SIL Open Font License 1.1](crates/desktop/assets/fonts/EBGaramond-OFL.txt). The symbol fonts are parts of Google's Noto fonts, under the [same licence](crates/desktop/assets/fonts/Symbols-OFL.txt).

<sub>The visitor counter tracks badge loads, not unique people; GitHub Insights provides repository traffic statistics.</sub>
