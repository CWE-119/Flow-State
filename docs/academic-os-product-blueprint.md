# Personal Academic Operating System

## Product vision, feature specification, architecture and development roadmap

## 1. Core product philosophy

**Study → Understand → Document → Recall → Apply → Master**

Build a personal academic operating system, not merely a Markdown editor. Combine knowledge management, technical documentation, active learning, intelligent scheduling and self-discipline. Discourage passive note collection and encourage active knowledge construction.

## 2. Product ecosystem

| Engine | Responsibility |
|---|---|
| Knowledge | Notes, concepts and knowledge lifecycle |
| Engineering | Technical canvas and scientific documentation |
| Intelligence | Contextual AI and diagnostics |
| Learning | Recall, validation and mastery |
| Planning | Workload estimation and adaptive routines |
| Discipline | Alarms, challenges and accountability |

Desktop is the creation and deep-learning environment; mobile is the consumption, revision and accountability companion.

## 3. Desktop application

### 3.1 Engineering canvas

- [x] Integrate hybrid inspired by [CircuiTikZ Designer](https://github.com/Circuit2TikZ/CircuiTikZ-Designer) & [TikZMaker](https://tikzmaker.com/editor): preview renders diagrams directly on the app's background with the source block underneath; double-clicking a `circuitikz`/`tikz` diagram or block turns that area into a sleek inline visual canvas right inside the note without switching tabs, while Markdown Edit mode shows raw code cleanly.
- [x] Provide unified, extensible editing modes for circuits, mathematical diagrams, geometry, flowcharts, network topologies, freehand annotations, function plots and scientific illustrations. *(Circuits, TikZ blocks/arrows, Geometry, Network Topologies, Mermaid/DBML/WaveDrom/Schemdraw, 2D/3D function plots, 3D OpenSCAD CAD, freehand boards, and note preview annotations are all implemented.)*
- [x] Generate TikZ/CircuitTikZ source from graphical designs; support copying and pasting source into notes.
- [x] Render diagrams directly in Markdown (`circuitikz`, `tikz`, `geometry`, `network`, `mermaid`, `dbml`, `wavedrom`, `schemdraw`, `svg`, `plot`, `openscad`, and `RaTeX` math).
- [x] Reopen diagrams for editing; synchronize supported source constructs bidirectionally with the visual editor while preserving unsupported raw TikZ lines.
- [x] Export SVG, PNG, PDF and LaTeX. *(Diagrams export SVG, PNG, and standalone `.tex`; full notes export Markdown, standalone LaTeX articles, and typeset PDFs via `tectonic`/`latexmk`/`xelatex`/`pdflatex`.)*

Store a structured diagram model alongside generated source. Arbitrary TikZ cannot reliably be reconstructed as editable graphical objects; initially restrict bidirectional editing to supported constructs. Verify both projects' licensing and integration feasibility before implementation.

### 3.2 Unified linter engine

| Linter | Responsibility |
|---|---|
| Markdown | Formatting, headings, syntax |
| LaTeX | Invalid commands, missing braces |
| TikZ | Syntax and compilation errors |
| CircuitTikZ | Invalid components and connections |
| Code | Language-specific diagnostics |
| References | Broken links and citations |
| Knowledge | Undefined concepts and inconsistent terminology |
| Accessibility | Alternative text and readability |

Provide a Problems panel with errors, warnings, suggestions, file names and line numbers. Prefer deterministic parsers and language servers. AI diagnostics are optional suggestions, not authoritative errors.

### 3.3 Lightweight contextual AI

An inline editor assistant, not a large chatbot. Support text, code and LaTeX completion, mathematical notation, terminology explanations, grammar correction, contextual linking, question generation and missing-explanation suggestions. Tab accepts suggestions; Escape dismisses them. Never silently modify notes.

| Tier | Technology | Purpose |
|---|---|---|
| 0 | Rules and parsers | Deterministic completion |
| 1 | Small local model | Fast inline suggestions |
| 2 | Local embeddings | Relevant note retrieval |
| 3 | Optional larger model | Complex reasoning and question generation |

## 4. Knowledge construction system

Students should study first, understand the material, reconstruct it in their own words, tidy up their notes and only then publish refined knowledge. Raw material belongs in a temporary inbox.

1. **Capture:** Collect raw lecture notes, PDFs, references and unfinished ideas.
2. **Understand:** Study material, solve examples and investigate unclear concepts.
3. **Reconstruct:** Explain the subject in your own words, preferably without looking at the original.
4. **Refine:** Correct mistakes and add formulas, diagrams and examples.
5. **Publish:** Move refined material into the permanent knowledge library.
6. **Validate:** Answer questions and solve problems based on the notes.
7. **Retain:** Schedule reviews based on demonstrated understanding.

### 4.1 Knowledge lifecycle

Captured → Processing → Structured → Validated → Mastered. Mastered notes may return to review when knowledge decays.

### 4.2 Concept-level mastery

Track individual concepts, not just entire documents. Example: vector operations 95%, matrix multiplication 85%, linear independence 70%, eigenvalues 45%, eigenvectors 55%. Recommend weak topics next.

Estimate mastery from recall accuracy, problem-solving accuracy, response time, repeated mistakes, difficulty and performance across multiple reviews. Reading alone should not substantially increase mastery. Scores are estimates, not proof of understanding.

## 5. Intelligent time management engine

### 5.1 User configuration

Collect sleep start/end, university start/end, optional work start/end, commute, meals, personal time, maximum daily study, preferred session duration, rest days, exams and deadlines. Example: sleep 23:00–07:00, university 09:00–15:00, commute 45 minutes, maximum study 4 hours, sessions 45 minutes.

### 5.2 Academic workload estimation

Every task has a deadline, estimated and actual effort, importance, syllabus scope, prerequisites, current mastery and remaining work. Example: exam in 12 days, 10 available study days, 18 hours remaining, mastery 42%; target 1h 48m/day. Allocate 6h conceptual learning, 7h problem solving, 3h recall and 2h mock examination.

### 5.3 Capacity planner

Daily available capacity = 24 hours − sleep − university − work − personal commitments. Required daily study = remaining effort / available study days. Reserve contingency and recovery time. If workload exceeds capacity, reprioritize, reduce scope or extend deadlines; never silently reduce sleep. A workload above 80% of available capacity can trigger a warning (initial heuristic, configurable).

### 5.4 Behaviour-based adaptation

Learn from actual session duration, completion, accuracy and performance by time of day. Schedule demanding work in productive windows and lighter revision in lower-energy windows. Redistribute unfinished tasks, accommodate unexpected commitments, reserve contingency time and detect unrealistic workloads. Do not infer reliable patterns from sparse data.

## 6. Strict Mode: discipline and accountability

### 6.1 Morning activation protocol

| Time (example) | Stage |
|---|---|
| 07:00 | Mobile wake-up alarm |
| 07:03 | Desktop presence verification |
| 07:03–07:13 | Preparation: wash, drink water, get ready |
| 07:13–07:38 | Five or six timed adaptive questions |
| 07:38–07:43 | Correct mistakes and demonstrate understanding |
| 07:43 | Daily briefing and study objectives |

The user originally proposed an alarm that cannot be stopped until they wake, use the computer and solve questions correctly, with an alarm at each question timeout for approximately 30 minutes. Refine this into an opt-in commitment protocol: timed prompts, challenge completion tracking, bounded alarm duration and safe dismissal. Separate sound dismissal from academic challenge completion. Incorrect answers trigger feedback and retries rather than indefinite ringing.

### 6.2 Question challenge system

| Question | Purpose | Time |
|---|---|---|
| 1 | Basic recall | 1 min |
| 2 | Previously forgotten concept | 3 min |
| 3 | Recent lecture | 4 min |
| 4 | Practical application | 5 min |
| 5 | Weakest concept | 5 min |
| 6 | Cumulative challenge | 7 min |

Total: 25 minutes. Increase difficulty gradually. Select questions using mastery, review due dates and recent study material.

### 6.3 Answer validation

| Type | Validation |
|---|---|
| Multiple choice | Deterministic |
| Numerical | Numerical tolerance |
| Mathematical expression | Symbolic equivalence |
| Programming | Sandboxed unit tests |
| Fill in the blank | Accepted variants |
| Conceptual explanation | Rubric-based evaluation |
| Diagram | Structured component validation |

Accept equivalent expressions such as `(x+1)^2` and `x^2+2x+1`. Use AI only where deterministic validation is inadequate; provide correction and review for disputed grading.

### 6.4 Discipline levels

- Gentle: standard reminders and optional challenges.
- Focused: acknowledgement and scheduled revision.
- Strict: desktop verification, timed questions and accountability tracking.
- Commitment: precommitted routine, limited snoozing and recorded overrides.

### 6.5 Safety and platform constraints

Always allow emergency dismissal, illness and accessibility accommodations, configurable volume, maximum alarm duration and offline fallback. An override may leave the challenge incomplete but must not disable essential device use. iOS, Android and desktop platforms cannot guarantee an unstoppable alarm; permissions, shutdowns and synchronization failures must be handled. Protect sleep and allow users to opt out.

## 7. Recall Pulse: surprise recall

Present short questions from previously studied material, e.g. explain the difference between INNER JOIN and LEFT JOIN. Show reference answers and feedback. Activate during breaks, transitions, completed tasks or dedicated recall windows. Remain silent during deep focus, exams, lectures, meetings and sleep. Allow global and per-session disablement.

## 8. Mobile companion

Keep the app lightweight, fast and offline-capable. Four principal views: Today (study target, upcoming deadlines), Knowledge (search and rendered notes), Strict Mode (alarm and desktop verification), Routine (daily schedule).

| Feature | Desktop | Mobile |
|---|---|---|
| Markdown rendering | Yes | Yes |
| Full Markdown editing | Yes | No |
| Engineering canvas | Yes | View only |
| LaTeX rendering | Yes | Yes |
| AI editor completion | Yes | No |
| Knowledge search | Yes | Yes |
| Exams and deadlines | Yes | Yes |
| Calendar/deadline widgets | Yes | Yes |
| Active recall | Yes | Yes |
| Morning challenge | Yes | Alarm control |
| Strict alarm | Companion | Yes |
| Offline reading | Yes | Yes |
| Analytics | Full | Summary |

## 9. Additional learning features

### 9.1 Knowledge dependency graph

Represent academic prerequisites, not merely backlinks. Example: vectors and matrices → linear transformations → eigenvalues/eigenvectors. Distinguish mastered, learning, weak and pending concepts. Diagnose prerequisite gaps before repeatedly testing advanced topics.

### 9.2 Mistake journal

Record original question, incorrect answer, correct answer, reason, related concepts, repetition count and next review. Categorize conceptual misunderstanding, calculation error, memory failure, misreading and incorrect methodology.

### 9.3 Academic debt

Track unprocessed notes, unresolved concepts, overdue reviews and estimated recovery effort. Example: 8 unprocessed notes, 12 unresolved concepts, 6 overdue reviews, 5.5h recovery effort. Schedule a realistic recovery allocation, e.g. 45 minutes daily, rather than continually adding tasks.

### 9.4 Examination preparation mode

| Relative date | Focus |
|---|---|
| 14 days before | Syllabus coverage |
| 7 days before | Weak concepts |
| 3 days before | Timed practice exams |
| 1 day before | Light revision and sufficient rest |
| Exam day | Short recall and preparation |

Adapt intervals to subject, available time and actual preparation.

## 10. Software architecture

Local-first desktop and mobile clients share a domain model, validation and events. Engines: document, diagram, diagnostics, learning, scheduling, accountability, search and AI orchestration. Persistence: Markdown, SQLite, assets and event log. Optional synchronization service handles cross-device sync, backups and challenge coordination.

### 10.1 Native technology stack (current implementation & optimization base)

Build and optimize directly on top of the existing native Rust workspace in `crates/` (the legacy Electron + React app has been moved to `web/` and is not the primary target).

| Layer | Current Native Implementation | Next Optimization / Addition |
|---|---|---|
| Desktop UI | Rust + `eframe` / `egui` (`crates/desktop`) | Keep zero-WebView, single-binary, low-RAM footprint |
| Core & Domain | Rust (`flowstate-domain`, `flowstate-application`, `linter`, `completion`, `intelligence`, `planner`, `plugins`) | Add mobile sync & optional accountability/advanced intelligence plugins |
| Text editor | Native `egui::TextEdit` + `syntect` syntax highlighting + block-anchor bidirectional sync scroll + Tier-0/1 inline completion | Optional inline diagnostic squiggles |
| Canvas | Native `egui::Painter` vector boards (`canvas.rs`) + inline CircuiTikZ/TikZ/Geometry/Network canvas (`circuit_canvas.rs`) | Expand scientific illustration primitives |
| Markdown | `pulldown-cmark` 0.13 (cached AST per note revision) | Incremental block reparsing |
| Math rendering | Native `RaTeX` (`ratex-parser`/`layout`/`render`, embedded fonts) + derivation step checker | Keep offline zero-JS rendering |
| Diagrams | Native CircuiTikZ/TikZ/Geometry/Network engine (`circuit.rs`, `circuitikz.rs`), `mermaid-rs-renderer`, `dbml-rs`, WaveDrom, Schemdraw, ASCII diagrams, 2D/3D plots, OpenSCAD CAD | Optional sandboxed TeX worker for arbitrary LaTeX packages |
| Local database | SQLite (`rusqlite`, WAL, FTS5 `native_notes_fts`, encrypted backups, persisted JSON plugin stores in `native_settings`) | Optional cross-device sync for mobile companion |
| Full-text search | SQLite FTS5 (`native_notes_fts`) | Concept-level and diagnostic indexing |
| Scheduling | `flowstate-domain::study` + Phase 4 `planner` plugin (protected sleep, fixed commitments, workload estimation, constraint routine solver, knowledge debt) | Behaviour-based adaptation (Phase 7 plugin) |
| Spaced repetition | SM-2 flashcards + Phase 3 `intelligence` plugin (FSRS stability/decay, Question Bank, Grader, Concept Mastery, Mistake Journal, Prerequisite DAG) | Exam preparation countdown mode (Phase 7 plugin) |
| Local AI | `crates/ai` streaming adapters (Ollama + vision OCR, OpenAI-compatible, Anthropic) + Tier-0/1 inline Tab/Esc/Ctrl+Space completion | Optional local embeddings (Tier 2) |
| Plugins | Built-in toggleable feature plugins (`flowstate-domain::plugins`) + sandboxed WebAssembly (`crates/plugins`) | Gate every heavy & specialized roadmap phase as modular plugins |
| Sync & continuity | Encrypted local backups + private GitHub sync (`continuity.rs`) | Optional cross-device sync for mobile companion |
| Mobile | Not yet started | Lightweight native companion consuming shared domain/sync |

Native alarms likely require platform-specific Kotlin and Swift integrations. Sandbox TeX compilation and code execution. Keep academic metadata separate from portable Markdown notes.

### 10.2 Modular plugin architecture (Core vs Built-in Plugins)

Not every user needs every heavy or specialized Academic OS subsystem. Core stays lean and always on; specialized and heavy modules are implemented as toggleable built-in plugins (`flowstate-domain::plugins::FeaturePlugin`) managed under **More → Plugins** (with presets: *Core notes only*, *Engineering*, *Research & study*, *Full workspace*).

| Module | Tier | Weight | Scope (Current + Planned) |
|---|---|---|---|
| Markdown, LaTeX, Explorer, Lifecycle States, FTS5, Tasks, Backups | **Core** | Light | Always enabled |
| `technical-diagrams` | **Plugin** | Medium | CircuiTikZ/TikZ visual canvas, Mermaid, DBML, WaveDrom, Schemdraw, ASCII diagrams |
| `cad-openscad` | **Plugin** | Heavy | Parametric OpenSCAD 3D solid engine, viewport, orthographic sheets, STL/SVG export |
| `interactive-plots` | **Plugin** | Medium | 2D calculus sliders, vector fields, polar curves, 3D surface plots |
| `code-runner` | **Plugin** | Light | Local Python/JS/Bash/R/Julia fenced code execution |
| `academic-linter` | **Plugin** | Medium | 8-category deterministic linter + Problems panel (`Ctrl/Cmd+Shift+M`) |
| `ai-assistant` | **Plugin** | Heavy | AI sidebar (Ollama/OpenAI/Anthropic), handwriting OCR, future inline completion |
| `drawing-canvas` | **Plugin** | Medium | Freehand whiteboard canvas + PNG/SVG export |
| `learning-intelligence` | **Plugin** | Light | Active recall, Exam Coach, Question Bank, Validation Engine, Concept Mastery (FSRS decay), Mistake Journal, Prerequisite Graph (Phase 3) |
| `academic-planner` | **Plugin** | Light | Study workspaces, Calendar/Canvas sync, Fixed Commitments & Protected Sleep, Workload Estimator, Constraint-Based Routine Scheduler, Knowledge Debt Recovery (Phase 4) |
| `strict-accountability` *(planned)* | **Plugin (opt-in)** | Medium | Future Morning Protocol, Timed Challenges, Discipline Levels, Recall Pulse (Phase 6) |

### 10.3 Core domain entities

```text
Workspace
├── Subject
│   ├── Topic
│   │   ├── Concept
│   │   ├── Note
│   │   ├── Diagram
│   │   ├── Question
│   │   └── Prerequisite
│   ├── Examination
│   └── Assignment
├── Learning
│   ├── StudySession
│   ├── ReviewSession
│   ├── QuestionAttempt
│   ├── MasteryState
│   └── MistakeRecord
├── Planning
│   ├── Commitment
│   ├── Availability
│   ├── Deadline
│   ├── StudyBlock
│   └── Routine
└── Accountability
    ├── AlarmSchedule
    ├── ChallengeSession
    ├── DevicePresence
    ├── CommitmentPolicy
    └── OverrideEvent
```

## 11. Development roadmap (audited against native `crates/`)

### Phase 1 — Knowledge foundation
- [x] Markdown editor and renderer (`document.rs`, `reader.rs`, `pulldown-cmark`, `RaTeX`, `syntect`, callouts, tables, outline, reading focus)
- [x] Subject and topic organization (nested Explorer folders, Study workspaces, tags, wikilinks, backlinks, note graph)
- [x] Local storage and asset management (SQLite WAL, revisions, drafts, Trash, embedded images, BibTeX/RIS & Crossref DOI citations, encrypted backups)
- [x] Full-text search (SQLite FTS5 `native_notes_fts` + quick-open palette)
- [x] Knowledge lifecycle states (`KnowledgeStage`: Captured → Processing → Structured → Validated → Mastered, persisted in SQLite/vault/share bundles/encrypted backups, editable in note header & menu, filterable in Explorer, and checked by linter `KNOW004`)
- [x] Page design and connected pages (`note_style.rs`, `note_query.rs`: typeface, paper, tint, grain, numbered headings, margin notes; properties, embeds, link previews, `notes` tables, lists and boards)
- [x] Practice questions inside notes (`quiz.rs`) and Ask beside a paragraph
- [x] Two-way Markdown notes folder (`crates/storage/src/mirror.rs`) and compact version history (`crates/storage/src/upkeep.rs`)
- [x] Graphs from equations and tables (`crates/desktop/src/plots/`) and page annotations (`crates/desktop/src/annotations/`)

### Phase 2 — Technical workspace
- [x] Unified engineering canvas (`technical-diagrams`, `interactive-plots`, `cad-openscad`, `drawing-canvas` plugins: freehand boards, interactive 2D/3D math plots, 3D OpenSCAD CAD, ASCII diagrams, and inline CircuiTikZ/TikZ/Geometry/Network visual editor with double-click activation)
- [x] CircuitTikZ integration (inline double-click canvas directly inside notes, native `circuit.rs` preview, passive/power/logic/nodes palettes, SVG/PNG/`.tex` export)
- [x] TikZ integration (inline TikZ, Geometry — triangles, right angles, angle arcs, points, vectors, dashed/dimension lines — and Network Topology — client, router, switch, server, database, cloud — with bidirectional sync and lossless raw-line preservation)
- [x] Diagram source synchronization (exact fenced-block byte-range replacement preserving surrounding Markdown and raw TikZ lines)
- [x] Extensible linter engine (`academic-linter` plugin: deterministic `LintEngine` + `LintRule` trait covering Markdown, LaTeX via `RaTeX`, TikZ, CircuiTikZ, Code/JSON/DBML/Mermaid, References, Knowledge, and Accessibility; Problems panel with `Ctrl/Cmd+Shift+M`, jump-to-line, and `flowstate lint` CLI)
- [x] Lightweight AI completion (`completion.rs` + `ai-assistant` plugin: instant offline Tier-0 completion for LaTeX, CircuiTikZ/TikZ/Geometry/Network, `[[wiki links]]`, `[@citations]`, glossary terms, and fenced blocks with `Tab`/`Esc`, plus explicit `Ctrl+Space` Tier-1 AI continuation)
- [x] Circuit canvas group editing, clipboard, wiring checks, DC operating point and SPICE netlist (`circuit_canvas.rs`, `circuit_check.rs`)

### Phase 3 — Learning intelligence
- [x] Question bank (`learning-intelligence` plugin, `crates/domain/src/intelligence.rs`, `crates/desktop/src/intelligence.rs`: Multiple Choice, Numeric with unit/tolerance, Short Answer, and Proof/Derivation prompts linked to concepts, workspaces, and notes)
- [x] Question validation engine (deterministic grader supporting fraction/scientific/unit numeric parsing, sign-flip detection, keyword coverage, proof step check + self-grade confirmation, automatic mastery update & mistake logging)
- [x] Active recall sessions (workspace-filtered review sessions linked to notes and glossary terms)
- [x] Spaced repetition (SM-2 flashcards in `flowstate_domain::review` + FSRS-inspired stability/difficulty & forgetting-curve decay in `flowstate_domain::intelligence`)
- [x] Concept mastery tracking (attempt-validated 0–100% mastery with FSRS retrievability decay, accuracy, response time, and weakest-first ready-to-study recommendations)
- [x] Mistake journal (auto-captured on misses & manual logging, 5 categories, repetition counters, root-cause notes, due-review tracking, one-click retry & auto-resolve)
- [x] Knowledge dependency graph (cycle-safe directed prerequisite DAG with layered visualization, mastery status coloring, and recursive prerequisite gap diagnosis)

### Phase 4 — Academic planning
- [x] Exams and deadlines (Canvas LMS & Google Calendar sync, local reminders, desktop warnings, Activity grid)
- [x] Fixed commitments (`academic-planner` plugin, `crates/domain/src/planner.rs`, `crates/desktop/src/planner.rs`: protected sleep start/end, recurring weekly University/Work/Commute/Meals/Personal/Exercise blocks, rest days, contingency buffer, max daily study cap, one-click sync to Study Availability)
- [x] Workload estimation (automatic remaining effort & Blueprint §5.2 four-part mix — Conceptual, Problem Solving, Active Recall, Mock Exam — driven by syllabus scope, workspace concept mastery, pending prerequisites, and imported deadlines)
- [x] Constraint-based scheduling (daily capacity = 24h − sleep − fixed commitments − buffer, concrete free clock windows that never cut sleep or overlap commitments, configurable >80% overload & feasibility warnings)
- [x] Adaptive routine generation (7-day / 14-day session-sized study routine rotating Debt Recovery, Conceptual, Problem Solving, Active Recall, and Mock Exam slots with one-click Apply to Study Plan)
- [x] Knowledge debt tracking (tracks unprocessed `Captured`/`Processing` notes, unresolved concepts, overdue flashcards/questions, open mistakes, and overdue study blocks with recovery effort & realistic daily recovery allocation)

### Phase 5 — Mobile companion
- [ ] Offline Markdown renderer
- [ ] Knowledge search
- [ ] Cross-device synchronization *(Desktop-to-desktop encrypted GitHub sync exists in `continuity.rs`; mobile companion sync remains)*
- [ ] Deadline and exam widgets
- [ ] Routine dashboard
- [ ] Mobile recall sessions

### Phase 6 — Accountability
- [ ] Native alarm integrations
- [ ] Desktop presence verification
- [ ] Morning activation protocol
- [ ] Timed question challenges
- [ ] Discipline levels
- [ ] Emergency overrides
- [ ] Recall Pulse

### Phase 7 — Advanced intelligence
- [ ] Behaviour-based scheduling
- [ ] Performance forecasting
- [ ] Examination preparation mode
- [ ] Personalized learning recommendations
- [ ] Adaptive workload calibration

## 12. Competitive positioning

| Capability | Obsidian | Notion | Anki | Proposed app |
|---|---|---|---|---|
| Knowledge management | Strong | Strong | Limited | Core |
| Technical documentation | Strong | Moderate | Limited | Core |
| Engineering canvas | Plugin-dependent | Limited | No | Core |
| Spaced repetition | Plugin-dependent | Limited | Strong | Core |
| Concept mastery | Plugin-dependent | Limited | Card-based | Core |
| Adaptive scheduling | Plugin-dependent | Limited | Review-based | Core |
| Cross-device accountability | Not core | Not core | Not core | Core |
| Morning learning protocol | Not core | Not core | Not core | Core |
| Academic dependency graph | Customizable | Limited | Limited | Core |

Conceptual positioning only; not an exhaustive current competitor or plugin audit. The advantage should be the interconnected feedback loop, not the number of features.

## 13. Example daily product experience

| Time | Activity |
|---|---|
| 07:00 | Mobile alarm and desktop cognitive activation |
| 07:40 | Personalized daily briefing |
| 09:00 | University and raw information capture |
| 16:00 | Study difficult concepts and solve problems |
| 17:30 | Construct refined Markdown notes and diagrams |
| 18:30 | Validate understanding with questions |
| 20:00 | Review weak and forgotten material |
| 22:00 | Reflect and adjust tomorrow's schedule |
| 23:00 | Recovery and sleep |

## 14. Final product vision

**Category:** Local-first Academic Operating System.

**Audience:** University students, engineering students, computer science students, researchers and serious independent learners.

**Mission:** Transform information into structured knowledge, structured knowledge into understanding, and understanding into long-term mastery.

### Core principles

- Understanding over memorization.
- Knowledge construction over passive collection.
- Active recall over passive reading.
- Mastery over hours spent studying.
- Consistency over temporary motivation.
- Adaptive planning over rigid schedules.
- Sustainable discipline over punishment.
- User ownership over platform dependency.
- AI assistance over AI dependency.

### Central feedback loop

Place the Learning Engine at the centre of the application. Notes, AI, scheduler, mobile and strict alarm consume its information. When a student answers a question incorrectly, update concept mastery, record the mistake, schedule another review and adjust the study plan automatically.

### Open decisions and validation

The technology stack, feature names, discipline levels and phases are proposed design decisions, not confirmed requirements. Validate external editor licenses, integration feasibility, round-trip TikZ limitations, native alarm permissions, cross-device synchronization and grading reliability before implementation. All example schedules, mastery scores and workloads are illustrative.
