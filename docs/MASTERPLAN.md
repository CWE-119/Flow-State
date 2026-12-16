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

## Phase 4: Parametric CAD in Markdown

- [ ] ` ```openscad ` blocks are interpreted natively for a subset: variables, `$fn`,
      `cube`, `sphere`, `cylinder` (including `r1`/`r2` and `center`), `translate`,
      `rotate`, `scale`, `mirror`, `union`, `difference`, `intersection`, `for` ranges and
      lists, `module` definitions, and arithmetic with built-in functions.
- [ ] A signed-distance (SDF) evaluator gives exact booleans. It provides a shaded 3D
      preview that you can drag to orbit, plus top, front and side views with
      overall dimensions.
- [ ] Parameters: top-level `name = number;` lines become sliders, as in the web demo.
      There are Copy generated code and Reset buttons, and Apply writes the values back
      into the note.
- [ ] Engineering numbers: bounding box, net volume (sampled), and mass from a material
      (`// material: aluminium 6061` or `density = 2.70;` in g/cm³) with a built-in
      density table.
- [ ] Export: STL through marching cubes, plus SVG views. "Render with OpenSCAD" builds
      an exact STL or 3MF when the binary is installed.
- [ ] "New engineering project" creates a folder with Requirements, Specifications,
      Calculations, Material selection, Manufacturing and CAD notes.

## Phase 5: Exam coach (local AI study planner)

- [ ] **Behaviour profile** from data the app already has. Recent focus minutes per day,
      planned versus completed blocks, missed and overdue blocks, the usual study hours,
      session length, and recall mastery.
- [ ] **Plan to an exam** with a protected revision window, set in months and days.
      Learning must finish before the window. The window is only for practice, past
      papers, recall and mock exams. The default window scales with the time left:
      ≥6 months → 8 weeks, 3–6 months → 4 weeks, 1–3 months → 2 weeks, otherwise a third.
- [ ] **How long and how much**. Daily minutes for each phase, adjusted by the user's real
      completion rate so the plan is achievable. It is capped by availability.
- [ ] **When**. Blocks are suggested at the hours the user actually studies best.
- [ ] **Warnings**, for example:
  - you won't finish learning before revision starts at your current pace;
  - a missed-block streak;
  - an overloaded day;
  - the revision window is too short;
  - weak cards right before the exam;
  - an exam with no plan.
- [ ] **Apply** creates "Learn" and "Revise" study blocks through the existing planner.
      **Rebalance** re-plans the remaining work when the user falls behind.
- [ ] **Local AI coach**. It receives only the numeric summary (no note text) and writes
      a weekly routine and advice, streamed from the local model. The user decides what
      to apply.

## Phase 6: Later

- CadQuery through Python cells when installed; STEP import through OpenSCAD/FreeCAD.
- Units-aware calculation blocks (`80 mm * 40 mm * 5 mm → cm³`).
- A three-dimensional assembly viewer with exploded views.

## Quality bar for every phase

- Unit tests for parsers and planners. Ignored screenshot tests for visual review.
- `cargo fmt`, `cargo clippy -D warnings`, and `cargo test --workspace` stay green.
- Help (F1) and `docs/NATIVE.md` describe the feature the day it ships.

<!-- FlowState · crafted by I.E.S.S.A.C -->
