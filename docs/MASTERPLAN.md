# FlowState masterplan: engineering notes, local AI, and exam coaching

This plan covers the next set of native features. Everything renders inside the app without
a browser, TeX installation, or cloud account. Optional tools such as OpenSCAD or Python are
only used when they are installed and the user clicks a button.

## Principles

- **Notes stay plain Markdown.** Diagrams, circuits and CAD models are fenced code blocks
  (` ```circuitikz `, ` ```wavedrom `, ` ```schemdraw `, ` ```openscad `, ` ```svg `). They
  survive copy/paste, Git and the web app, and they export to LaTeX.
- **Local first.** The default AI is a local Ollama model on `127.0.0.1`. Cloud providers
  stay available, but the user must choose them, and the app says what will be sent.
- **No silent execution.** Previews come from native interpreters that cannot run code.
  Real Python (Schemdraw, CadQuery) and the OpenSCAD binary only run after a click.
- **Explain, don't guess.** When a preview can't draw something, it says what was skipped
  instead of failing silently.

## Phase 1: Circuits (CircuiTikZ). Done

- [x] Native parser for the `circuitikz` path language. It covers `\draw`, `to[...]`, `--`,
      `-|`, `|-`, `++` and `+` relative points, `(a -| b)`, `$(a)!0.5!(b)$`, `node`,
      `coordinate`, `cycle`, `rectangle`, `circle`, units and simple arithmetic.
- [x] Every bipole on the Overleaf page: resistors, capacitors, inductors, diodes, sources,
      meters, switches, fuses and lines. Also monopoles (grounds, vcc/vee, antennas),
      the op amp, BJTs, MOSFETs and logic ports with named anchors.
- [x] Labels `l`, `a`, `v`, `i` with `^`, `_`, `<`, `>`, plus poles `*-o`, `invert`, `mirror`
      and `[american]`/`[european]` styles. LaTeX labels go through the native math renderer.
- [x] Bare `\begin{circuitikz}` environments in Markdown preview too. Export writes the
      real environment plus `\usepackage{circuitikz}`.
- [x] A Circuits group in the LaTeX dropdown with nine starter circuits.

## Phase 2: Local AI by default, handwriting to Markdown, LaTeX and circuits. Done

- [x] Detect a local Ollama server (`/api/tags`) and list its installed vision models.
      Pick the best one automatically (qwen2.5vl, llama3.2-vision, gemma3, minicpm-v,
      llava, granite3.2-vision).
- [x] Setup guidance when Ollama is missing: the install link and
      `ollama pull qwen2.5vl:7b`. A "Download model" button (Ollama `/api/pull`) runs only
      when clicked and shows progress.
- [x] One transcription prompt for mixed pages. Prose becomes Markdown, equations become
      `$…$`/`$$…$$`, and hand-drawn circuits become ` ```circuitikz ` blocks restricted
      to the components the preview supports.
- [x] Recognition modes: Auto, Text, Math, Circuit. Circuit mode uses a stricter prompt.
- [x] The review step previews the result (math, circuits, step check) before it goes
      into a note.
- [x] Other configured providers (OpenAI-compatible or Anthropic with vision) are an
      explicit option, with a "this image leaves your computer" notice.

## Phase 3: Engineering diagrams. Done

- [x] **WaveDrom**: a native WaveJSON renderer. It covers signals, clocks (`p n P N`),
      levels, data (`= 2–9` with `data`), `x`, `z`, gaps (`|`), groups, `period`, `phase`,
      `head`/`foot` text and `hscale`, plus `reg` bit fields. Node arrows (`edge`) are
      listed as not drawn yet.
- [x] **Schemdraw**: a native interpreter for the common subset. It covers
      `with schemdraw.Drawing() as d:`, `d += elm.X().right().label(...)`, `.at()`,
      `.to()`, `.tox()`, `.toy()`, `.length()`, `.dot()`, `.reverse()`, `.theta()`,
      `d.push()`/`d.pop()`, named elements and anchors. It reuses the circuit symbol
      library by translating to CircuiTikZ, so LaTeX export keeps it. "Render with
      Python" runs real Schemdraw when installed, on click.
- [x] **SVG** blocks render directly. External references stay blocked.
- [x] **Math delimiters**: `\[…\]` and `\(…\)` render like `$$…$$` and `$…$`, which is
      common in AI and pasted output.

## Phase 4: Parametric CAD in Markdown. Done

- [x] ` ```openscad ` blocks are interpreted natively: variables, `$fn`, modules with
      `children()`, functions and function literals, `if`/`for`/`let`/`intersection_for`,
      list comprehensions, built-in functions, 3D and 2D primitives, `linear_extrude`
      and `rotate_extrude`, every transform, booleans, `offset`, `hull` and `minkowski`.
      What the preview leaves out is listed under the part; errors name the line.
- [x] A signed-distance evaluator gives exact booleans, meshed with surface nets. A
      software renderer shades the part with outlines; drag to orbit, plus top, front and
      right views with overall dimensions.
- [x] Parameters: top-level numbers become sliders (OpenSCAD Customizer ranges, groups
      and labels). Copy code, Reset, and Apply writes the values back into the note.
- [x] Engineering numbers: bounding box, volume, and mass from a material
      (`// material: Aluminium 6061` or `density = 2.70;` in g/cm³) with a 20-material
      density table and a picker.
- [x] Export: STL, and an A4 SVG drawing sheet (third-angle views at a standard scale,
      dimensions, 3D view, title block). "Render with OpenSCAD" builds the exact mesh
      when the binary is installed.
- [x] "New engineering project" creates a folder with Requirements, Specifications,
      Calculations, Material selection, Manufacturing and CAD model notes.

## Phase 5: Exam coach (local AI study planner). Done

- [x] **Behaviour profile** from data the app already has: focus minutes per day over four
      weeks, active days, session length, planned versus completed block minutes, the
      missed-day streak, overdue minutes, the hours focus sessions usually start, and
      due and weak recall cards.
- [x] **Plan to an exam** with a protected revision window, set in months and days.
      Learning finishes before the window; the window is only for practice, past papers,
      recall and mock exams. The default window scales with the time left:
      ≥6 months → 8 weeks, 3–6 months → 4 weeks, 1–3 months → 2 weeks, otherwise a third.
- [x] **How long and how much**: even minutes per study day for learning and for revision,
      within the daily budget or weekly availability, after blocks already planned, and
      compared with what the user's real completion rate yields.
- [x] **When**: the plan suggests the hours the user focuses best.
- [x] **Warnings**: behind pace, no learning time left, a short revision window, a
      missed-day streak, overdue blocks, an overloaded day, weak cards close to the exam,
      and an imported exam with no plan.
- [x] **Apply** creates "Learn · …" and "Revise · …" blocks through the existing planner.
      **Rebalance missed learning** moves missed Learn blocks into the days before
      revision in one transaction.
- [x] **AI coach**: **Ask the coach** sends only the numeric summary (no note text, no
      titles) to the local model, or the chosen connection, and streams a week's routine
      and advice. The user decides what to apply.

## Phase 6: Later

- CadQuery through Python cells when installed; STEP import through OpenSCAD/FreeCAD.
- Units-aware calculation blocks (`80 mm * 40 mm * 5 mm → cm³`).
- A three-dimensional assembly viewer with exploded views.

## Quality bar for every phase

- Unit tests for parsers and planners. Ignored screenshot tests for visual review.
- `cargo fmt`, `cargo clippy -D warnings`, and `cargo test --workspace` stay green.
- Help (F1) and `docs/NATIVE.md` describe the feature the day it ships.

## Note page. Done

- [x] Page design in Settings and a drop-down menu, with eight presets, 20 paper colours, 14 patterns, four typefaces, size, width, tint, grain, paper, margin
      line, numbered headings and table styles.
- [x] Properties, embeds with a loop guard, link previews, highlights, inline tags, folded
      callouts and margin notes.
- [x] `notes` query blocks as a table, list or board.
- [x] `question` blocks with on-device checking, and Ask beside a paragraph.
- [x] Vectors, implicit curves and regions in plots.
- [x] Graphs from equations and tables, with sliders, best fits, 3D views and **Keep in note**.
- [x] Annotations anywhere on the page that follow the text they belong to.
- [x] No floating windows: questions, settings and tools have a place in the page.
- [x] Two-way notes folder with Markdown files, and version history that stays small.
- [ ] Editing table cells and board cards in Preview.
- [ ] Inserting a figure from a code cell into the note.

## Diagram studio

Use [DiagramTeX](https://diagramtex.com/) as the reference for what a student should be
able to draw and export. Keep the diagram editable inside the note, with local files,
keyboard controls, immediate feedback, and a narrow layout for split-screen studying.

| Workflow | Available in the inline editor | Still to implement |
| --- | --- | --- |
| Circuits | Pin and wire snapping, bent routes, junctions, connected moves, rotation, numeric positioning, wiring checks, DC operating point, SPICE netlist | Net highlighting, obstacle avoidance, configurable component libraries, transistor models, AC and transient analysis |
| Drawing | Searchable symbols, arrows, labels, four grid layouts, box selection, group move, rotate, copy and paste, undo | Saved groups, alignment, layers, constraints, curves, fills, and per-object style controls |
| Study diagrams | Editable examples for a commutative square, binary tree, state machine, Bell pair, timing trace, wireframe cube, benzene, and Karnaugh map | Domain-specific editing, validation and package exports for each, plus Feynman diagrams |
| Data | Interactive plots and surfaces in separate plot blocks, signal descriptions in WaveDrom | Editable chart data, plot and solid objects inside a mixed diagram, and a table designer |
| Documents | Each diagram lives in a Markdown note and can be moved between notes as source | Multi-page canvases, print margins, artboards, and shared objects across pages |
| Interchange | Bounded TeX import, source and image copy, SVG, PNG, standalone TeX and optional PDF | Preserve arbitrary TikZ macros and original command order (part spelling, direction and options are kept) through visual edits |

For verification, use the [wiring exercise](NATIVE.md#wire-and-edit-a-schematic) on a
fresh note. Move the same part several times and undo it. Reopen the note and check both
ends of every lead. Repeat with two identical diagrams in the note, editing only the second.
Capture both editor widths with the ignored `capture_circuit` test and a fresh
`FLOWSTATE_SCREENSHOT_DIR` directory.

<!-- FlowState · crafted by I.E.S.S.A.C -->
