# Graph Report - focus-flow-dashboard  (2026-12-25)

## Corpus Check
- 307 files · ~452,289 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 25 file(s) not represented in the graph (top: .ttf 11, .ico 5, (none) 2)

## Summary
- 7101 nodes · 17065 edges · 274 communities (242 shown, 32 thin omitted)
- Extraction: 97% EXTRACTED · 3% INFERRED · 0% AMBIGUOUS · INFERRED: 427 edges (avg confidence: 0.76)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `a0662049`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- api.ts
- Notes.tsx
- Input
- MarkdownEditor.tsx
- react
- dependencies
- devDependencies
- checker.rs
- main.cjs
- index.js
- FeaturePlugin
- plots/latex.rs
- deadline-integrations.test.cjs
- Index.tsx
- steps
- continuity.cjs
- Command
- DiagramBlocks.tsx
- Audio
- study-continuity.test.cjs
- circuitikz.rs
- outline.rs
- react
- use-toast.ts
- domain/src/linter.rs
- release-check.mjs
- categories.integration.test.cjs
- mod.rs
- Base
- schemdraw.rs
- deadline-providers.cjs
- desktop/src/linter.rs
- IntersectionObserverMock
- ComponentKind
- Page
- tailwindcss
- DrawCmd
- Block
- integrations/src/lib.rs
- desktop/src/annotations.rs
- Personal Academic Operating System
- steps
- reader.rs
- storage/src/continuity.rs
- duration
- Event
- Store
- circuit_check.rs
- compilerOptions
- ink.rs
- domain/src/canvas.rs
- study_week.rs
- keymap.rs
- domain/src/lib.rs
- App
- desktop/src/continuity.rs
- desktop/src/learning.rs
- features.rs
- desktop/src/canvas.rs
- graph.rs
- legacy.sql
- Explorer
- domain/src/planner.rs
- NodeKind
- graphics.rs
- backend/package.json
- ai/src/handwriting.rs
- Citation
- Expr
- scripts
- integrations/src/catalog.rs
- App
- mirror.rs
- desktop/src/handwriting.rs
- record
- steps
- vault.rs
- Form
- Icon
- study.rs
- github.rs
- Snapshot
- Action
- desktop/src/tasks.rs
- sketch.rs
- Store
- study_sources.rs
- plugins/src/lib.rs
- arc
- explorer.rs
- Button
- main.rs
- Native Rust development build
- calculus.rs
- PROJECT_GUIDE.md
- components.json
- Parser
- appearance.rs
- desktop/src/planner.rs
- canvas_render.rs
- App
- Gesture
- circuit.rs
- circuit_canvas.rs
- GlossaryText.tsx
- note_query.rs
- README.md
- Operation
- tools.rs
- math.rs
- Flow State: learning workflow and optimization plan
- compilerOptions
- Func
- document.rs
- note
- completion.rs
- ref_path
- .problems_panel
- planning_compatibility.rs
- wavedrom.rs
- InlineHost<'a>
- domain/src/coach.rs
- LinterCategory
- Vim
- formula.rs
- Study, research, and continuity
- Interpreter
- syntax.rs
- desktop/src/intelligence.rs
- updates.rs
- .canvas
- Block
- utils.ts
- view.rs
- compilerOptions
- CircuitTool
- caveman.md
- .show_with_circuit
- Graphs you can play with
- fitting.rs
- note_style.rs
- .marks
- Shape
- motion.rs
- Shape
- ink.rs
- .call
- Features
- .commit_diagram
- Expr
- CommitmentKind
- spec.rs
- Node
- local_ai.rs
- Pattern
- RichText
- Token
- React to Rust parity audit
- annotations/tests.rs
- App
- workspace.rs
- use-categories.ts
- export.rs
- vim.rs
- Value
- .path
- plots.rs
- blocks.rs
- cells.rs
- solid.rs
- Element
- scad.rs
- P
- domain/src/citations.rs
- .library
- Tool
- Motion
- settings.rs
- hashmap
- Pen
- Notes Explorer
- Severity
- Tok
- widgets.rs
- flow.rs
- dock.rs
- latex.rs
- App
- read.rs
- assistant.rs
- domain/src/intelligence.rs
- Grid
- tests.rs
- Stmt
- Tok
- Stroke
- paper.rs
- MistakeCategory
- Part
- .explorer_tree
- FlowState masterplan: engineering notes, local AI, and exam coaching
- Contributing to FlowState
- quiz.rs
- project.rs
- layout.rs
- flowstate-desktop
- tag_chip
- NoteStyle
- releases.rs
- Tint
- study_review.rs
- .explorer_contents
- Document
- Axis
- .save_annotations
- handles
- .get
- friendly_day
- Write
- events.rs
- draw
- Aabb
- render
- Kind
- desktop/src/glossary.rs
- electron
- note-showcase.md
- TableLook
- related.rs
- 11. Development roadmap (audited against native `crates/`)
- deserialize
- instant
- .read_note
- Diagrams
- .segments
- web/package.json
- NotesContext.tsx
- 3. Desktop application
- page-sample.md
- Board
- settings.rs
- speed.rs
- @radix-ui/react-collapsible
- tabs.rs
- CitationKind
- Highlights
- editor-tour.md
- Study & Academic OS
- cors@^2.8.5
- sqlite3@^6.0.1
- Usage examples
- Delimiter
- Heading
- QuestionKind
- 14. Final product vision
- repository
- input-otp
- @radix-ui/react-dropdown-menu
- @radix-ui/react-menubar
- @radix-ui/react-slider
- @radix-ui/react-slot
- @radix-ui/react-toggle-group
- @tanstack/react-query
- vaul
- express@^5.2.1
- application/src/lib.rs
- .capacity_and_routine_view
- Bar
- .glossary_page
- Store
- Align

## God Nodes (most connected - your core abstractions)
1. `App` - 124 edges
2. `cn()` - 106 edges
3. `Command` - 102 edges
4. `Button` - 76 edges
5. `react` - 75 edges
6. `Icon` - 60 edges
7. `Event` - 57 edges
8. `ActiveCircuit` - 48 edges
9. `Document` - 48 edges
10. `Func` - 48 edges

## Surprising Connections (you probably didn't know these)
- `3.1 Engineering canvas` --references--> `dbml()`  [INFERRED]
  docs/academic-os-product-blueprint.md → web/src/components/editor/CodeBlock.tsx
- `App` --references--> `Dock`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/dock.rs
- `App` --references--> `Exam`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/exam.rs
- `App` --references--> `Change`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/vim/keymap.rs
- `Reading` --references--> `Citation`  [INFERRED]
  crates/domain/src/study.rs → crates/domain/src/citations.rs

## Import Cycles
- 1-file cycle: `crates/ai/src/lib.rs -> crates/ai/src/lib.rs`
- 1-file cycle: `crates/desktop/src/appearance.rs -> crates/desktop/src/appearance.rs`
- 1-file cycle: `crates/desktop/src/catalog.rs -> crates/desktop/src/catalog.rs`
- 1-file cycle: `crates/desktop/src/coach.rs -> crates/desktop/src/coach.rs`
- 1-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/reader.rs`
- 2-file cycle: `crates/desktop/src/formula.rs -> crates/desktop/src/formula/read.rs -> crates/desktop/src/formula.rs`
- 2-file cycle: `crates/desktop/src/formula/calculus.rs -> crates/desktop/src/formula/read.rs -> crates/desktop/src/formula/calculus.rs`
- 2-file cycle: `crates/desktop/src/note_style.rs -> crates/desktop/src/paper.rs -> crates/desktop/src/note_style.rs`
- 2-file cycle: `crates/desktop/src/reader/blocks.rs -> crates/desktop/src/shortcuts.rs -> crates/desktop/src/reader/blocks.rs`
- 2-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/reader/blocks.rs -> crates/desktop/src/reader.rs`
- 3-file cycle: `crates/desktop/src/formula.rs -> crates/desktop/src/formula/read.rs -> crates/desktop/src/formula/calculus.rs -> crates/desktop/src/formula.rs`
- 3-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/shortcuts.rs -> crates/desktop/src/reader/blocks.rs -> crates/desktop/src/reader.rs`
- 5-file cycle: `crates/desktop/src/document.rs -> crates/desktop/src/note_style.rs -> crates/desktop/src/settings.rs -> crates/desktop/src/reader/layout.rs -> crates/desktop/src/reader.rs -> crates/desktop/src/document.rs`

## Communities (274 total, 32 thin omitted)

### Community 0 - "api.ts"
Cohesion: 0.14
Nodes (27): Clock(), deadlineDate(), DeadlinesContext, DeadlinesProvider(), formatDeadlineRange(), formatRelativeDue(), readStore(), useDeadlines() (+19 more)

### Community 1 - "Notes.tsx"
Cohesion: 0.07
Nodes (56): @radix-ui/react-dialog, formatUpdated(), NoteRow, NoteRowProps, NotesList(), stripMarkdown(), AlertDialogAction, AlertDialogCancel (+48 more)

### Community 2 - "Input"
Cohesion: 0.08
Nodes (71): class-variance-authority, date-fns, lucide-react, motion, CategoryManager(), CategoryManagerProps, ColorSwatches(), ContributionGrid() (+63 more)

### Community 3 - "MarkdownEditor.tsx"
Cohesion: 0.05
Nodes (84): vitest, AnnotationOverlay(), AnnotationOverlayProps, genId(), CodeBlock, CodeBlockProps, DBML_ALIASES, getIsDarkTheme() (+76 more)

### Community 4 - "react"
Cohesion: 0.13
Nodes (20): react, AudioVisualizer(), parseCssHsl(), SourceType, VizMode, LatexTemplate, LatexTemplatesProps, FireGrid() (+12 more)

### Community 5 - "dependencies"
Cohesion: 0.04
Nodes (56): cmdk, embla-carousel-react, @hookform/resolvers, katex, next-themes, @radix-ui/react-accordion, @radix-ui/react-alert-dialog, @radix-ui/react-aspect-ratio (+48 more)

### Community 6 - "devDependencies"
Cohesion: 0.06
Nodes (39): autoprefixer, concurrently, electron-builder, electron-is-dev, eslint, @eslint/js, eslint-plugin-react-hooks, eslint-plugin-react-refresh (+31 more)

### Community 7 - "checker.rs"
Cohesion: 0.15
Nodes (15): assignment(), check(), close(), compare(), Comparison, Different, Equal, Unknown (+7 more)

### Community 8 - "main.cjs"
Cohesion: 0.08
Nodes (16): electron-updater, addModuleLookupPaths(), { app, BrowserWindow, ipcMain, Menu, desktopCapturer }, { autoUpdater }, fs, localApiToken, path, { randomBytes } (+8 more)

### Community 9 - "index.js"
Cohesion: 0.09
Nodes (27): registerContinuity(), handler(), app, cors, db, DEADLINE_SOURCES, deadlineMaintenance, displayWikiTarget() (+19 more)

### Community 10 - "FeaturePlugin"
Cohesion: 0.06
Nodes (24): FeaturePlugin, AcademicLinter, AcademicPlanner, AiAssistant, .ALL, CadOpenScad, CodeRunner, DrawingCanvas (+16 more)

### Community 11 - "plots/latex.rs"
Cohesion: 0.07
Nodes (56): closing_differential(), environment_end(), parse_tokens(), Symbols, apart(), calculus_shows_what_it_is_about(), Choice, commas() (+48 more)

### Community 12 - "deadline-integrations.test.cjs"
Cohesion: 0.11
Nodes (18): localOnly(), createIntegrationService(), decrypt(), encrypt(), key(), crypto, fs, registerDeadlineIntegrations() (+10 more)

### Community 13 - "Index.tsx"
Cohesion: 0.08
Nodes (31): sonner, ActiveTimerIndicator(), ActiveTimerIndicatorProps, DayData, ActiveNoteSession(), Stats(), Timer(), TimerDigit() (+23 more)

### Community 14 - "steps"
Cohesion: 0.07
Nodes (28): concurrency, cancel-in-progress, group, run, GH_TOKEN, WIN_CSC_KEY_PASSWORD, WIN_CSC_LINK, jobs (+20 more)

### Community 15 - "continuity.cjs"
Cohesion: 0.12
Nodes (15): createContinuityService(), crypto, express, fs, githubRequest(), path, { promisify }, scrypt (+7 more)

### Community 16 - "Command"
Cohesion: 0.02
Nodes (77): Command, Backlinks, Backup, Changes, Compact, CompleteStep, CreateCard, CreateFolder (+69 more)

### Community 17 - "DiagramBlocks.tsx"
Cohesion: 0.18
Nodes (12): mermaid, mermaid@^11.17.2, DbmlDiagramComponent(), DbmlField, DbmlRef, DbmlTable, hashString(), MermaidDiagramComponent() (+4 more)

### Community 19 - "study-continuity.test.cjs"
Cohesion: 0.23
Nodes (15): fail(), integer(), openDatabase(), sqlite3, textValue(), createStudyService(), planStudy(), { randomUUID } (+7 more)

### Community 20 - "circuitikz.rs"
Cohesion: 0.06
Nodes (58): circuit_captions_and_decoration_keep_their_source_geometry(), CircuitNode, CircuitTemplate, clamp_coord(), clamp_point(), Cursor, Cursor<'a>, DiagramKind (+50 more)

### Community 21 - "outline.rs"
Cohesion: 0.19
Nodes (8): App, current_heading(), dash_width(), Outline, OutlineAction, Jump, NewTab, Open

### Community 22 - "react"
Cohesion: 0.18
Nodes (22): Conflict, ContinuityPanel(), ContinuityStatus, Preview, RecallPanel(), StudySummary(), WorkspacePanel(), WorkspaceView() (+14 more)

### Community 23 - "use-toast.ts"
Cohesion: 0.13
Nodes (24): Toast, ToastAction, ToastActionElement, ToastClose, ToastDescription, ToastProps, ToastTitle, toastVariants (+16 more)

### Community 24 - "domain/src/linter.rs"
Cohesion: 0.09
Nodes (34): check_code_brackets(), check_latex_braces(), check_latex_environments(), check_left_right(), check_tikz_delimiters(), CircuitTikZRule, col_to_byte(), ExternalValidators (+26 more)

### Community 25 - "release-check.mjs"
Cohesion: 0.12
Nodes (10): containsFuseHiddenFile(), outputDir, projectDir, removeTrashDir(), backendPackage, builderConfig, dbStatus, rootPackage (+2 more)

### Community 26 - "categories.integration.test.cjs"
Cohesion: 0.13
Nodes (12): { after, before, test }, assert, { createServer }, http, { mkdtempSync, rmSync }, path, request(), rootDir (+4 more)

### Community 27 - "mod.rs"
Cohesion: 0.07
Nodes (42): a_build_that_breaks_down_is_tried_again_and_then_reported(), APPLY_LINK, build_exact(), build_preview(), Built, dimension(), drawing(), dump_cad_previews() (+34 more)

### Community 28 - "Base"
Cohesion: 0.04
Nodes (48): Base, AmericanInductor, AsymFuse, Barrier, Battery, Battery1, Capacitor, ClosingSwitch (+40 more)

### Community 29 - "schemdraw.rs"
Cohesion: 0.07
Nodes (42): a_simple_loop_becomes_circuitikz(), ANCHORS, BJT, circuitikz(), controls(), decimal(), Device, device() (+34 more)

### Community 30 - "deadline-providers.cjs"
Cohesion: 0.19
Nodes (8): crypto, dns, externalId(), fetchDeadlines(), https, isoDate(), net, safeURL()

### Community 31 - "desktop/src/linter.rs"
Cohesion: 0.17
Nodes (11): build_workspace_index(), count_severities(), desktop_linter_validates_latex_and_dbml_with_real_parsers(), folder_paths(), host_validators(), lint_note(), lint_with(), lint_workspace() (+3 more)

### Community 32 - "IntersectionObserverMock"
Cohesion: 0.25
Nodes (3): @testing-library/jest-dom, @testing-library/jest-dom@^6.6.0, IntersectionObserverMock

### Community 33 - "ComponentKind"
Cohesion: 0.05
Nodes (35): DragState, Marquee, Move, Pan, PlaceComponent, Endpoint, From, To (+27 more)

### Community 34 - "Page"
Cohesion: 0.11
Nodes (19): Page, Canvas, Diagrams, Features, Glossary, Graph, Handwriting, Help (+11 more)

### Community 35 - "tailwindcss"
Cohesion: 0.40
Nodes (4): tailwindcss, tailwindcss-animate, tailwindcss-animate@^1.0.7, tailwindcss@^3.4.17

### Community 36 - "DrawCmd"
Cohesion: 0.09
Nodes (23): arrow_head(), component_primitives(), DrawCmd, Circle, Line, Polyline, Rect, Text (+15 more)

### Community 37 - "Block"
Cohesion: 0.08
Nodes (36): Block, Code, Embed, Heading, Item, Math, Notice, Paragraph (+28 more)

### Community 38 - "integrations/src/lib.rs"
Cohesion: 0.09
Nodes (26): Connection, credential(), external_id(), fetch(), fetch_note_image(), GoogleAuth, AccessToken, PublicApiKey (+18 more)

### Community 39 - "desktop/src/annotations.rs"
Cohesion: 0.06
Nodes (17): Annotations, App, blocks(), Grab, Everything, Ink, Objects, HISTORY (+9 more)

### Community 40 - "Personal Academic Operating System"
Cohesion: 0.06
Nodes (31): 10.1 Native technology stack (current implementation & optimization base), 10.2 Modular plugin architecture (Core vs Built-in Plugins), 10.3 Core domain entities, 10. Software architecture, 12. Competitive positioning, 13. Example daily product experience, 1. Core product philosophy, 2. Product ecosystem (+23 more)

### Community 41 - "steps"
Cohesion: 0.05
Nodes (48): concurrency, cancel-in-progress, group, run, env, DOTNET_ROLL_FORWARD, FLOWSTATE_RELEASE_REPOSITORY, GH_TOKEN (+40 more)

### Community 42 - "reader.rs"
Cohesion: 0.06
Nodes (30): add_related_link(), apply_inline_completion(), block_search_opens_from_the_shortcut_and_escape_returns_to_the_note(), byte_index(), circuitikz_preview_opens_inline_canvas_only_on_double_click_and_syncs(), heading_key(), HIGHLIGHT_SETTING, InlineCompletion (+22 more)

### Community 43 - "storage/src/continuity.rs"
Cohesion: 0.06
Nodes (13): CITATIONS, Envelope, MAX_SNAPSHOT_BYTES, NATIVE, REACT, CalendarSettings, CONFIG, device_key() (+5 more)

### Community 44 - "duration"
Cohesion: 0.11
Nodes (21): Catalog, Entry, capture(), capture_ink(), capture_note_design(), capture_pages(), capture_plots(), harness() (+13 more)

### Community 45 - "Event"
Cohesion: 0.06
Nodes (38): Event, Annotations, AnnotationsSaved, Backlinks, CalendarSettingsLoaded, CalendarSettingsSaved, Changes, CommandFailed (+30 more)

### Community 46 - "Store"
Cohesion: 0.11
Nodes (4): validate_title(), PlanRequest, Store, study_availability()

### Community 47 - "circuit_check.rs"
Cohesion: 0.14
Nodes (34): Analysis, a_divider_solves_with_and_without_ground(), amps(), check(), circuit(), diodes_op_amps_and_current_sources_reach_the_textbook_answer(), eliminate(), is_part() (+26 more)

### Community 48 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+12 more)

### Community 49 - "ink.rs"
Cohesion: 0.10
Nodes (22): around(), corners(), damaged_marks_never_panic(), everything_the_app_draws_survives_a_save(), finite(), hex(), Mark, MOST_MARKS (+14 more)

### Community 50 - "domain/src/canvas.rs"
Cohesion: 0.13
Nodes (15): Board, color(), hex(), legacy_import_preserves_source_and_render_order(), MAX_BOARD_BYTES, MAX_COORDINATE, MAX_NODES, MAX_POINTS (+7 more)

### Community 51 - "study_week.rs"
Cohesion: 0.27
Nodes (7): App, show_week(), week_bars(), WeeklyReview, WeekRequest, StudyDay, StudyWeek

### Community 52 - "keymap.rs"
Cohesion: 0.09
Nodes (22): Action, DeleteChar, Find, Insert, Move, Operate, Put, Redo (+14 more)

### Community 53 - "domain/src/lib.rs"
Cohesion: 0.05
Nodes (32): Change, Deadline, Drawing, DrawingSummary, DRAWN, edits(), fence_language(), Folder (+24 more)

### Community 54 - "App"
Cohesion: 0.07
Nodes (12): App, Background, Migration, Plugin, closing_with_an_unsaved_focus_timer_asks_and_saves_the_session_first(), every_native_page_draws_with_a_populated_workspace(), FRAME, HISTORY (+4 more)

### Community 55 - "desktop/src/continuity.rs"
Cohesion: 0.17
Nodes (17): App, background_sync(), backup_dir(), backup_file(), Continuity, local_key(), Preview, preview() (+9 more)

### Community 56 - "desktop/src/learning.rs"
Cohesion: 0.11
Nodes (15): capitalize(), deadline_changed(), Learning, linked_deadline(), move_request(), FocusSession, MoveStudyBlock, Project (+7 more)

### Community 57 - "features.rs"
Cohesion: 0.07
Nodes (27): CATEGORIES, Category, Destination, Example, Glossary, Handwriting, RecallTab, Settings (+19 more)

### Community 58 - "desktop/src/canvas.rs"
Cohesion: 0.10
Nodes (14): CanvasUi, key(), Loaded, Image, Import, PngExport, Raster, rotate() (+6 more)

### Community 59 - "graph.rs"
Cohesion: 0.13
Nodes (14): App, Destination, Ambiguous, Folder, Missing, Note, Graph, Index (+6 more)

### Community 60 - "legacy.sql"
Cohesion: 0.13
Nodes (26): annotations, card_reviews, categories, deadlines, drawings, flashcards, folders, glossary_terms (+18 more)

### Community 62 - "domain/src/planner.rs"
Cohesion: 0.12
Nodes (15): ACADEMIC_PLANNER_KEY, AcademicPlannerStore, capacity_protects_sleep_fixed_commitments_and_rest_days(), Commitment, compute_knowledge_debt(), ConstraintSchedule, DaySchedule, estimate_workloads() (+7 more)

### Community 63 - "NodeKind"
Cohesion: 0.05
Nodes (38): LabelAnchor, Above, Below, Center, Left, Right, NodeKind, .ALL (+30 more)

### Community 64 - "graphics.rs"
Cohesion: 0.18
Nodes (11): Board, board_png(), Cache, options(), raster(), raster_on(), rasterizes(), render_svg() (+3 more)

### Community 65 - "backend/package.json"
Cohesion: 0.14
Nodes (17): dependencies, cors@^2.8.5, dotenv@^16.0.0, express@^5.2.1, sqlite3@^6.0.1, cors, dotenv, express (+9 more)

### Community 66 - "ai/src/handwriting.rs"
Cohesion: 0.08
Nodes (34): BASE, CIRCUIT, every_mode_keeps_the_safety_rules_and_circuits_name_the_fence(), is_local(), is_loopback(), known_vision(), local_base(), local_endpoint() (+26 more)

### Community 67 - "Citation"
Cohesion: 0.14
Nodes (12): BibliographyFormat, BibTeX, Ris, Citation, Source, CitationImportReport, insert_reading(), readings() (+4 more)

### Community 68 - "Expr"
Cohesion: 0.13
Nodes (24): Expr, Assert, Binary, Bool, Call, Each, Echo, For (+16 more)

### Community 69 - "scripts"
Cohesion: 0.12
Nodes (17): scripts, build, build:dev, build:electron, build:electron:all, build:electron:linux, build:electron:mac, build:electron:win (+9 more)

### Community 70 - "integrations/src/catalog.rs"
Cohesion: 0.11
Nodes (12): svg(), svg_preserves_spaces_and_escapes_markup(), TEMPLATES, Author, Issued, LIMIT, lookup_accepts_records_with_unknown_dates_and_null_fields(), lookup_maps_citation_fields_and_checks_the_requested_doi() (+4 more)

### Community 71 - "App"
Cohesion: 0.08
Nodes (13): back_and_forward_follow_the_pages_visited(), App, Dashboard, dashboard_column(), PlanningCard, Reminders, Tasks, ReminderAction (+5 more)

### Community 72 - "mirror.rs"
Cohesion: 0.07
Nodes (39): clear_empty(), disconnect(), Disk, Changed, Emptied, Same, Unreadable, file_name() (+31 more)

### Community 73 - "desktop/src/handwriting.rs"
Cohesion: 0.09
Nodes (21): Mode, .ALL, Auto, Circuit, Math, Text, App, canvas_capture_crops_ink_and_rejects_a_fully_erased_page() (+13 more)

### Community 74 - "record"
Cohesion: 0.09
Nodes (11): Store, record(), Store, initialize(), insert_task(), load_task(), repeat_task(), Store (+3 more)

### Community 75 - "steps"
Cohesion: 0.07
Nodes (26): DOTNET_ROLL_FORWARD, jobs, native, os, name, runs-on, steps, strategy (+18 more)

### Community 76 - "vault.rs"
Cohesion: 0.11
Nodes (8): collect_markdown(), Entry, markdown_file(), MAX_BYTES, MAX_DEPTH, MAX_NOTES, read_bounded(), regular_file()

### Community 77 - "Form"
Cohesion: 0.06
Nodes (29): Form, Card, EditFolder, Folder, Glossary, MoveStudyBlock, Project, QuickTask (+21 more)

### Community 78 - "Icon"
Cohesion: 0.04
Nodes (46): Icon, Back, Calendar, Check, Clock, Close, Copy, Curve (+38 more)

### Community 79 - "study.rs"
Cohesion: 0.09
Nodes (20): App, AvailabilityDraft, AvailabilityEditor, date_overrides(), overbooked_dates(), next_action(), next_action_prioritizes_missed_work_and_respects_workspace(), NextAction (+12 more)

### Community 80 - "github.rs"
Cohesion: 0.15
Nodes (8): CONTENT, LIMIT, Metadata, REACT_CONTENT, RemoteBackup, Repository, request(), response()

### Community 81 - "Snapshot"
Cohesion: 0.18
Nodes (7): cipher(), columns(), quoted(), read_tables(), replace_tables(), Snapshot, Store

### Community 82 - "Action"
Cohesion: 0.04
Nodes (52): App, Action, AiConnections, Annotate, Assistant, Back, Block, Commands (+44 more)

### Community 83 - "desktop/src/tasks.rs"
Cohesion: 0.29
Nodes (7): App, category_color(), pick_category(), quick_add_keeps_the_full_editor_draft_and_uses_the_current_category(), recurrence_options(), Tasks, Task

### Community 84 - "sketch.rs"
Cohesion: 0.11
Nodes (50): quadrature(), a_differential_equation_follows_its_start(), a_disc_is_traced_with_its_area(), a_pole_or_a_jump_is_not_a_zero_line(), Along, at(), border(), complex_text() (+42 more)

### Community 85 - "Store"
Cohesion: 0.05
Nodes (13): normalize_tags(), MAX_ENCRYPTED_BYTES, Row, folder(), insert_folder(), Store, card(), CARD_COLUMNS (+5 more)

### Community 86 - "study_sources.rs"
Cohesion: 0.21
Nodes (9): App, CitationLookup, matches_query(), reading_note(), SourceAction, CopyBibTeX, Edit, Remove (+1 more)

### Community 87 - "plugins/src/lib.rs"
Cohesion: 0.18
Nodes (7): denies_host_imports(), fuel_stops_infinite_plugins(), Manifest, MAX_TEXT, Plugin, plugin(), transforms_text_without_host_access()

### Community 88 - "arc"
Cohesion: 0.11
Nodes (16): a_burst_of_autosaves_stores_one_version(), a_refresh_carries_only_the_notes_that_changed(), changed(), compacting_thins_old_versions_and_keeps_the_latest(), data_version(), KEEP_VERSION, MANY, Refresh (+8 more)

### Community 89 - "explorer.rs"
Cohesion: 0.11
Nodes (18): ACTION, collapsed_and_filtered_subtrees_keep_the_correct_branches(), COMPACT_WIDTH, DraggedNote, Entry, Folder, FIELD_PADDING, INDENT (+10 more)

### Community 90 - "Button"
Cohesion: 0.04
Nodes (82): @testing-library/react, App(), Canvas, FocusShowcase, GraphShowcase, Help, Notes, NotesShowcase (+74 more)

### Community 91 - "main.rs"
Cohesion: 0.11
Nodes (19): compile_resources(), escape_rc_path(), find_rc_exe(), main(), parse_version(), Action, Backup, Check (+11 more)

### Community 92 - "Native Rust development build"
Cohesion: 0.10
Nodes (20): Available in the native build (Phases 1–4 · `v2.4.0`), Connections, Drawing canvas, Encrypted workspace recovery, Fixed commitments, adaptive routine & knowledge debt, Keyboard and appearance, Migrate safely, Native packages and updates (+12 more)

### Community 93 - "calculus.rs"
Cohesion: 0.11
Nodes (35): add(), areas_roots_and_paths_are_accurate(), call(), derivative(), derivatives_agree_with_small_steps(), differentiate(), div(), formulas_are_rearranged_for_any_letter() (+27 more)

### Community 94 - "PROJECT_GUIDE.md"
Cohesion: 0.07
Nodes (26): Automated release flow, Build types, Manual fallback, Signing, Troubleshooting, Verify the real updater path, Windows releases and auto-updates, Automatic and manual local backups (+18 more)

### Community 95 - "components.json"
Cohesion: 0.12
Nodes (16): aliases, components, hooks, lib, ui, utils, rsc, $schema (+8 more)

### Community 96 - "Parser"
Cohesion: 0.17
Nodes (6): logarithm(), names_a_function(), Parser, Read, Sign, Unknown

### Community 97 - "appearance.rs"
Cohesion: 0.11
Nodes (19): App, Appearance, DesktopAppearance, DesktopColors, omarchy_palette(), OmarchyColors, parse_palette(), ProbeRequest (+11 more)

### Community 98 - "desktop/src/planner.rs"
Cohesion: 0.10
Nodes (8): category_color(), WEEKDAY_NAMES, RoutineCategory, ActiveRecall, Conceptual, DebtRecovery, MockExam, ProblemSolving

### Community 99 - "canvas_render.rs"
Cohesion: 0.23
Nodes (13): color_image(), decode_image(), decode_image_bytes(), embedded_images_preserve_alpha_and_reject_external_or_oversized_input(), eraser_removes_alpha_instead_of_painting_background(), import_image(), local_import_normalizes_to_portable_png(), MAX_BYTES (+5 more)

### Community 100 - "App"
Cohesion: 0.09
Nodes (5): App, App, latex_row(), outline_inputs(), template_card()

### Community 101 - "Gesture"
Cohesion: 0.10
Nodes (17): Annotations, covered(), Gesture, Draw, Erase, Loop, Move, None (+9 more)

### Community 102 - "circuit.rs"
Cohesion: 0.07
Nodes (35): bare_environments_are_fenced_but_fenced_ones_are_left_alone(), build(), every_template_draws_cleanly(), fence_environments(), fence_environments_with_map(), FONT, hex(), INK (+27 more)

### Community 103 - "circuit_canvas.rs"
Cohesion: 0.09
Nodes (27): ActiveCircuit, CircuitOutcome, color_hex(), compact_caption(), delete_selected(), dist(), dist_to_segment(), export_menu() (+19 more)

### Community 104 - "GlossaryText.tsx"
Cohesion: 0.27
Nodes (14): buildTermRegex(), escapeRegex(), GlossaryText(), glossifyChildren(), parse(), Piece, splitPlain(), TermChip() (+6 more)

### Community 105 - "note_query.rs"
Cohesion: 0.12
Nodes (22): blank_front_matter(), body(), compare(), front_matter(), front_matter_is_strict_about_what_it_takes(), MAX_ROWS, note(), queries_filter_sort_and_group() (+14 more)

### Community 106 - "README.md"
Cohesion: 0.14
Nodes (10): Documentation & Layout, Download, License, Run, Verify & CLI, See it live, Turn off what you don't need, npm packages in the local backend (124), npm packages in the web and Electron app (567) (+2 more)

### Community 107 - "Operation"
Cohesion: 0.20
Nodes (10): Operation, Annotation, CalendarSettings, DeleteNote, Draft, Drawing, Note, OpenDrawing (+2 more)

### Community 108 - "tools.rs"
Cohesion: 0.09
Nodes (26): Annotations, App, arrow_button(), Ask, Done, Read, Reload, button() (+18 more)

### Community 109 - "math.rs"
Cohesion: 0.16
Nodes (10): Cache, Entry, every_latex_template_renders_inline_and_as_a_block(), Formula, formula_key(), fraction_and_integral_render_as_transparent_pixels(), png(), render() (+2 more)

### Community 110 - "Flow State: learning workflow and optimization plan"
Cohesion: 0.18
Nodes (11): Flow State: learning workflow and optimization plan, P0 — Safe native migration and familiar UI, P1 — A coherent daily study workflow, P2 — Depth for technical learning and research, P3 — Collaboration and extensibility, Performance plan, Priority order and acceptance criteria, Product decision (+3 more)

### Community 111 - "compilerOptions"
Cohesion: 0.12
Nodes (15): compilerOptions, allowImportingTsExtensions, isolatedModules, lib, module, moduleDetection, moduleResolution, noEmit (+7 more)

### Community 112 - "Func"
Cohesion: 0.05
Nodes (34): erf(), Func, Abs, Acos, Acosh, Arg, Asin, Asinh (+26 more)

### Community 113 - "document.rs"
Cohesion: 0.07
Nodes (29): ASK_LINK, band(), band_toned(), Callout, callout_header(), callout_style(), EMBED_DEPTH, EMBED_LIMIT (+21 more)

### Community 115 - "completion.rs"
Cohesion: 0.12
Nodes (18): active_fence_language(), CIRCUIT_TO_PARTS, CompletionKind, Ai, Circuitikz, Citation, Glossary, Latex (+10 more)

### Community 116 - "ref_path"
Cohesion: 0.25
Nodes (5): vite, @vitejs/plugin-react-swc, vite@^8.2.0, @vitejs/plugin-react-swc@^4.3.3, chunkGroups

### Community 117 - ".problems_panel"
Cohesion: 0.26
Nodes (3): App, problems_panel_renders_diagnostics_and_jumps_to_exact_line(), line_col_to_char_offset()

### Community 118 - "planning_compatibility.rs"
Cohesion: 0.15
Nodes (3): add_workspace(), citation_snapshots_restore_relationships_and_open_earlier_native_snapshots(), import_deduplicates_dois_without_discarding_distinct_works_or_overwriting_files()

### Community 119 - "wavedrom.rs"
Cohesion: 0.07
Nodes (37): BRICK, cells(), data_fill(), DISPLAY, dots_extend_the_previous_state(), FONT, Group, groups_gaps_and_arrows_are_handled() (+29 more)

### Community 121 - "domain/src/coach.rs"
Cohesion: 0.07
Nodes (38): Advice, App, Coach, COACH_PROMPT, hour_label(), learn_title(), revise_title(), summary() (+30 more)

### Community 122 - "LinterCategory"
Cohesion: 0.08
Nodes (23): AccessibilityRule, clean_well_formed_note_produces_zero_errors_or_warnings(), CodeRule, disabled_categories_and_line_col_offset_work_with_unicode(), empty_sets(), LaTeXRule, lifecycle_linter_warns_when_validated_note_has_todos(), LintEngine (+15 more)

### Community 123 - "Vim"
Cohesion: 0.15
Nodes (5): Edit, Edit<'a>, editor_settings_validate_and_save_custom_keys_across_restarts(), Input, Vim

### Community 124 - "formula.rs"
Cohesion: 0.09
Nodes (25): a_function_inside_itself_keeps_its_counters_apart(), choose(), Condition, ENDLESS, factorial(), gamma(), Kind, Integral (+17 more)

### Community 125 - "Study, research, and continuity"
Cohesion: 0.12
Nodes (13): Backend endpoints, Canvas LMS, End dates, Activity, and connections, Google Calendar, Sync and storage, Suggested research and education roadmap, Active recall, Backups and restore drills (+5 more)

### Community 126 - "Interpreter"
Cohesion: 0.19
Nodes (13): binary(), Interpreter, point(), Value, Bool, Class, Drawing, Element (+5 more)

### Community 127 - "syntax.rs"
Cohesion: 0.13
Nodes (10): cache_id(), cache_key(), Cached, code_is_shown_at_once_and_gets_its_colors_later(), highlight(), job(), KEPT, Request (+2 more)

### Community 128 - "desktop/src/intelligence.rs"
Cohesion: 0.11
Nodes (13): concept_title(), QuestionKindDraft, .ALL, MultipleChoice, Numeric, Proof, ShortAnswer, status_color() (+5 more)

### Community 129 - "updates.rs"
Cohesion: 0.09
Nodes (24): an_update_replaces_the_program_file_in_one_step(), App, CheckResult, CREDIT, EXECUTABLE, executable(), Install, install_release() (+16 more)

### Community 131 - "Block"
Cohesion: 0.16
Nodes (14): Block, bounds(), bracketed(), called(), Definition, is_name(), Item, outside() (+6 more)

### Community 132 - "utils.ts"
Cohesion: 0.11
Nodes (25): konva, konva@^10.2.0, CanvasStage(), CanvasStageProps, LoadedImage, CanvasToolbar(), CanvasToolbarProps, colors (+17 more)

### Community 133 - "view.rs"
Cohesion: 0.13
Nodes (23): Buffers, CREASE_DEGREES, cross(), dot(), F3, normalize(), png(), Prepared (+15 more)

### Community 134 - "compilerOptions"
Cohesion: 0.18
Nodes (10): compilerOptions, allowJs, noImplicitAny, noUnusedLocals, noUnusedParameters, paths, skipLibCheck, strictNullChecks (+2 more)

### Community 135 - "CircuitTool"
Cohesion: 0.11
Nodes (21): CircuitTool, Component, Delete, Node, Pan, Select, group_tools(), PaletteGroup (+13 more)

### Community 137 - ".show_with_circuit"
Cohesion: 0.16
Nodes (17): ask_button(), BlockHeight, blocks_far_out_of_view_only_take_up_their_room(), board(), HeightCache, Heights, inline(), inline_equation_plot() (+9 more)

### Community 138 - "Graphs you can play with"
Cohesion: 0.11
Nodes (18): A simple curve, Area between curves, Calculus: slope, tangent and area, Complex numbers, Differential equations, Graphs you can play with, Heights, slopes and flow, Inequalities (+10 more)

### Community 139 - "fitting.rs"
Cohesion: 0.16
Nodes (31): best(), exponential(), Fit, fit(), logarithmic(), mix(), Model, noise_does_not_earn_a_bigger_model_and_bad_points_are_refused() (+23 more)

### Community 140 - "note_style.rs"
Cohesion: 0.10
Nodes (23): BODY_SIZE, Face, .ALL, Garamond, Grotesk, Inter, Mono, family() (+15 more)

### Community 142 - "Shape"
Cohesion: 0.10
Nodes (27): Affine, .IDENTITY, convex(), directions(), hull(), minkowski(), primitive_distances_are_exact(), Shape (+19 more)

### Community 143 - "motion.rs"
Cohesion: 0.18
Nodes (23): following_line(), Kind, kind(), Punctuation, Space, Word, last_on_line(), line_end() (+15 more)

### Community 144 - "Shape"
Cohesion: 0.07
Nodes (25): Shape, Area, Curve, Data, Dots, Field, Fit, Flow (+17 more)

### Community 145 - "ink.rs"
Cohesion: 0.13
Nodes (34): a_ribbon_is_one_connected_strip(), arrow(), arrow_head(), catmull_rom(), closed(), constrained(), curve(), cut() (+26 more)

### Community 146 - ".call"
Cohesion: 0.23
Nodes (8): call_objects(), Function, Interpreter, intersection(), Module, Param, regular(), Scope

### Community 147 - "Features"
Cohesion: 0.29
Nodes (7): Active recall and glossary, Connected Markdown notes, Course and research workspaces, Features, Focus, tasks, and Activity, Local storage and continuity, Visual canvas

### Community 148 - ".commit_diagram"
Cohesion: 0.26
Nodes (11): ActiveCircuit, move_all(), Point, projection(), reconnect(), Route, Direct, Horizontal (+3 more)

### Community 149 - "Expr"
Cohesion: 0.14
Nodes (18): Expr, Add, Call, Div, Factorial, Mul, Neg, Num (+10 more)

### Community 150 - "CommitmentKind"
Cohesion: 0.17
Nodes (10): PlannerUi, CommitmentKind, .ALL, Commute, Exercise, Meals, Personal, University (+2 more)

### Community 151 - "spec.rs"
Cohesion: 0.19
Nodes (22): axes_may_have_other_letters(), axis_names(), constant(), content(), curves_run_over_the_letter_they_name(), data_matrices_sequences_and_space_are_read(), differential_equations_know_their_starts(), every_kind_of_line_is_read() (+14 more)

### Community 152 - "Node"
Cohesion: 0.07
Nodes (32): Gate, And, Buffer, Nand, Nor, Not, Or, Xnor (+24 more)

### Community 153 - "local_ai.rs"
Cohesion: 0.14
Nodes (12): BASE_URL, CHAT_SETTING, LocalAi, Pull, pull_progress(), setup_card(), Status, Checking (+4 more)

### Community 154 - "Pattern"
Cohesion: 0.10
Nodes (16): page(), Pattern, Cornell, Crosses, Dots, Graph, Grid, Hex (+8 more)

### Community 155 - "RichText"
Cohesion: 0.13
Nodes (15): accent(), apply(), card(), DANGER, display(), every_font_shows_the_symbols_of_study_notes(), IMPORTANT, install_fonts() (+7 more)

### Community 156 - "Token"
Cohesion: 0.16
Nodes (17): value(), Reader, split(), Syntax, Latex, Plain, Token, Begin (+9 more)

### Community 157 - "React to Rust parity audit"
Cohesion: 0.33
Nodes (6): Notes and drawing, Notion-style workflows, Planning and dashboard, React to Rust parity audit, Study and continuity, Verification

### Community 158 - "annotations/tests.rs"
Cohesion: 0.23
Nodes (10): a_stroke_is_drawn_saved_undone_and_drawn_again(), Desk, holding_the_pen_still_makes_a_clean_line(), ink_stays_beside_its_paragraph_when_the_note_changes(), selected_ink_moves_copies_and_disappears(), text_is_typed_straight_onto_the_page(), the_margins_and_the_space_below_the_text_take_ink_too(), the_right_button_rubs_out_only_what_it_touches() (+2 more)

### Community 159 - "App"
Cohesion: 0.10
Nodes (7): App, App, App, pick_workspace(), App, App, section()

### Community 160 - "workspace.rs"
Cohesion: 0.14
Nodes (10): counts(), migrate_copy(), MigrationReport, migrated_iso_tasks_keep_categories_and_recurrence_on_edit_and_completion(), backup_is_independent_and_export_refuses_overwrite(), legacy_source_is_rejected_until_explicitly_copied(), migration_preserves_unknown_tables_and_wal_without_overwriting_source(), note() (+2 more)

### Community 161 - "use-categories.ts"
Cohesion: 0.14
Nodes (18): AnimatedTodoProps, Category, CATEGORY_COLORS, clearLegacyTaskCategoryMap(), fetchCategories(), isCategory(), Listener, listeners (+10 more)

### Community 162 - "export.rs"
Cohesion: 0.13
Nodes (18): engine(), ENGINES, escape(), has_svg_converter(), latex(), listing_language(), markdown_becomes_a_latex_article(), note_only_syntax_exports_as_plain_latex() (+10 more)

### Community 163 - "vim.rs"
Cohesion: 0.11
Nodes (16): character_search_respects_lines_operators_repeats_and_literal_counts(), editor_input(), linewise_put_preserves_final_newline_and_word_objects_accept_counts(), Mode, Insert, Normal, Visual, Find (+8 more)

### Community 164 - "Value"
Cohesion: 0.17
Nodes (15): Args, binary(), compare(), lookup(), multiply(), negate(), radius(), Value (+7 more)

### Community 165 - ".path"
Cohesion: 0.20
Nodes (10): Builder, length_in(), Lexer, Named, NodeSpec, number(), options(), read_loop() (+2 more)

### Community 166 - "plots.rs"
Cohesion: 0.08
Nodes (38): pretty(), a_graph_is_worked_out_again_only_when_something_changed(), animate(), arrow(), chip(), current_source(), DARK, dashed_line() (+30 more)

### Community 167 - "blocks.rs"
Cohesion: 0.13
Nodes (17): App, block_at(), BlockAction, Copy, Down, DropBefore, Duplicate, Recall (+9 more)

### Community 168 - "cells.rs"
Cohesion: 0.15
Nodes (18): cells_run_with_a_time_limit_and_report_errors(), controls(), decode(), execute(), execute_for(), installed(), interpreter(), key() (+10 more)

### Community 169 - "solid.rs"
Cohesion: 0.17
Nodes (14): a_plate_with_a_hole_meshes_to_the_right_volume(), build(), capped_cone(), dot2(), FAR, Grid, Mesh, mesh() (+6 more)

### Community 170 - "Element"
Cohesion: 0.18
Nodes (17): add(), coordinate(), Element, Form, Bipole, Current, form(), Device (+9 more)

### Community 171 - "scad.rs"
Cohesion: 0.16
Nodes (19): a_parametric_plate_has_the_right_volume(), assignment(), errors_name_the_line_and_notes_list_what_is_skipped(), evaluate(), facets(), MAX_DEPTH, MAX_ITEMS, MAX_STEPS (+11 more)

### Community 172 - "P"
Cohesion: 0.15
Nodes (20): add(), bend(), bezier(), Frame, identity(), length(), lerp(), mul() (+12 more)

### Community 173 - "domain/src/citations.rs"
Cohesion: 0.09
Nodes (22): field(), bibliography_round_trip_keeps_citation_metadata_and_multiline_titles(), BibliographyImport, bibtex_entry(), BIBTEX_LINK_ESCAPE, citation_key(), compact(), DOI_ESCAPE (+14 more)

### Community 176 - ".library"
Cohesion: 0.31
Nodes (3): App, App, example()

### Community 177 - "Tool"
Cohesion: 0.10
Nodes (16): Kit, Dash, Dashed, Dotted, Solid, Tool, Arrow, Ellipse (+8 more)

### Community 178 - "Motion"
Cohesion: 0.10
Nodes (18): Motion, BackBigWord, BackWord, BigWord, Down, EndBigWord, EndWord, FirstLine (+10 more)

### Community 179 - "settings.rs"
Cohesion: 0.33
Nodes (6): App, badge(), divider(), group(), row(), status()

### Community 180 - "hashmap"
Cohesion: 0.27
Nodes (8): App, card(), Exam, exams_draw_the_weakest_cards_first(), mastery(), QUESTIONS, weakest(), Card

### Community 181 - "Pen"
Cohesion: 0.30
Nodes (11): diode(), draw_gate(), draw_node(), draw_symbol(), Fill, Ink, None, Paper (+3 more)

### Community 182 - "Notes Explorer"
Cohesion: 0.08
Nodes (25): Annotate a note, Built-in Linter & Problems Panel, CAD models (OpenSCAD), Circuits, Geometry & Network diagrams (CircuiTikZ / TikZ), Code cells, plots and export, Edit and live preview, Editor tour, Equations (+17 more)

### Community 183 - "Severity"
Cohesion: 0.40
Nodes (4): Severity, Error, Suggestion, Warning

### Community 184 - "Tok"
Cohesion: 0.31
Nodes (10): lex(), Line, split(), Tok, Format, Name, Num, Op (+2 more)

### Community 185 - "widgets.rs"
Cohesion: 0.16
Nodes (21): callout(), check(), chip(), chip_width(), danger_button(), dashed_rect(), draw(), dropdown() (+13 more)

### Community 186 - "flow.rs"
Cohesion: 0.21
Nodes (13): a_saved_flow_reads_back_and_damage_is_ignored(), align(), Block, by(), Flow, ink_follows_its_paragraph(), ink_in_a_folded_section_is_hidden_and_comes_back(), Move (+5 more)

### Community 187 - "dock.rs"
Cohesion: 0.09
Nodes (19): a_pane_shares_wide_windows_and_takes_over_narrow_ones(), App, bar(), contained(), deleting_a_note_asks_in_the_bar_and_escape_says_no(), Dock, harness(), Pane (+11 more)

### Community 188 - "latex.rs"
Cohesion: 0.18
Nodes (9): at(), math_at(), placeholder(), placeholders_select_the_first_short_argument(), Span, spans(), t(), Template (+1 more)

### Community 190 - "read.rs"
Cohesion: 0.09
Nodes (23): Func2, Atan2, Choose, Max, Min, Mod, GREEK, in_degrees() (+15 more)

### Community 191 - "assistant.rs"
Cohesion: 0.13
Nodes (10): Assistant, Message, Event, Finished, PRACTICE_EXAM, Scope, None, Note (+2 more)

### Community 192 - "domain/src/intelligence.rs"
Cohesion: 0.15
Nodes (12): AttemptInput, Concept, feedback_loop_updates_mastery_logs_mistakes_and_diagnoses_prerequisites(), LEARNING_INTELLIGENCE_KEY, LearningIntelligenceStore, normalize_text(), parse_numeric_input(), PrerequisiteEdge (+4 more)

### Community 193 - "Grid"
Cohesion: 0.11
Nodes (11): ActiveCircuit, color(), overlay(), panel(), drawn_vertices_are_snap_targets_on_both_sides_of_zero(), Grid, Diamond, Isometric (+3 more)

### Community 194 - "tests.rs"
Cohesion: 0.13
Nodes (17): a_group_moves_rotates_and_pastes_as_one_drawing(), branch_splits_a_wire_but_crossing_it_does_not(), capture_circuit(), drag_starts_on_pressed_pin_and_uses_actual_release_position(), dragging_a_box_selects_and_shift_extends(), editor(), empty_boundary_is_selectable_at_its_edges_only(), move_rotate_and_duplicate_preserve_named_gate_pins() (+9 more)

### Community 195 - "Stmt"
Cohesion: 0.24
Nodes (9): Arg, Call, Children, Name, Stmt, Assign, Function, Include (+1 more)

### Community 196 - "Tok"
Cohesion: 0.20
Nodes (11): describe(), lex(), parse(), Tok, End, Ident, Num, Str (+3 more)

### Community 197 - "Stroke"
Cohesion: 0.12
Nodes (19): arrow(), bind(), Binding, CHARACTER_SEARCH, EDITING, EXTENDED_MOTIONS, Keymap, Match (+11 more)

### Community 198 - "paper.rs"
Cohesion: 0.12
Nodes (18): contrast(), every_paper_keeps_its_text_readable(), legible(), line_colors(), LINES, luminance(), palette(), Press (+10 more)

### Community 199 - "MistakeCategory"
Cohesion: 0.12
Nodes (14): IntelligenceUi, MistakeFilter, All, Category, Due, Unresolved, MistakeCategory, .ALL (+6 more)

### Community 200 - "Part"
Cohesion: 0.12
Nodes (16): Part, Arrow, Arrows, Band, Dot, Fill, Heat, Line (+8 more)

### Community 201 - ".explorer_tree"
Cohesion: 0.23
Nodes (14): Action, CopyLink, DeleteNote, EditFolder, MoveNote, NewFolder, NewNote, Open (+6 more)

### Community 202 - "FlowState masterplan: engineering notes, local AI, and exam coaching"
Cohesion: 0.18
Nodes (11): Diagram studio, FlowState masterplan: engineering notes, local AI, and exam coaching, Note page. Done, Phase 1: Circuits (CircuiTikZ). Done, Phase 2: Local AI by default, handwriting to Markdown, LaTeX and circuits. Done, Phase 3: Engineering diagrams. Done, Phase 4: Parametric CAD in Markdown. Done, Phase 5: Exam coach (local AI study planner). Done (+3 more)

### Community 203 - "Contributing to FlowState"
Cohesion: 0.25
Nodes (8): Contributing to FlowState, Licence of contributions, Making a change, Native app (Rust), Privacy and safety, Reporting a problem, Third-party code, Web and Electron app

### Community 204 - "quiz.rs"
Cohesion: 0.16
Nodes (9): Attempt, questions_are_read_and_checked(), Quiz, show(), si(), ValidationOutcome, Correct, Incorrect (+1 more)

### Community 205 - "project.rs"
Cohesion: 0.29
Nodes (5): CALCULATIONS, MANUFACTURING, MATERIALS, REQUIREMENTS, SPECIFICATIONS

### Community 206 - "layout.rs"
Cohesion: 0.09
Nodes (17): App, cursor(), last_blocks_and_the_text_cursor_stay_in_view(), Lead, Caret, Preview, Source, live_preview_renders_the_current_keystroke_and_preserves_undo_across_resizes() (+9 more)

### Community 207 - "flowstate-desktop"
Cohesion: 0.48
Nodes (7): flowstate-ai, flowstate-application, flowstate-desktop, flowstate-domain, flowstate-integrations, flowstate-plugins, flowstate-storage

### Community 208 - "tag_chip"
Cohesion: 0.33
Nodes (6): tag_chip(), tag_color(), TagClick, Clicked, None, Remove

### Community 209 - "NoteStyle"
Cohesion: 0.18
Nodes (6): App, line_swatches(), NoteStyle, preset_card(), sheet_swatches(), tile()

### Community 210 - "releases.rs"
Cohesion: 0.24
Nodes (12): Asset, check(), download(), ignores_electron_and_preview_versions_and_builds_trusted_asset_links(), PACKAGE_LIMIT, packages_must_match_their_checksum(), Published, Release (+4 more)

### Community 211 - "Tint"
Cohesion: 0.13
Nodes (16): annotation(), color(), Hue, hue(), Ink, Paper, Rgb, pencil() (+8 more)

### Community 212 - "study_review.rs"
Cohesion: 0.21
Nodes (5): moving_a_block_checks_shared_capacity_current_deadline_and_stale_edits(), persisted_availability_controls_both_planning_and_moves(), Store, study_store(), weekly_stats_keep_course_focus_and_recall_separate()

### Community 214 - "Document"
Cohesion: 0.10
Nodes (11): Finding, callout_and_legacy_video_render_without_enabling_raw_html(), Document, every_block_knows_its_own_line(), headings_record_nested_extent_and_wikilinks_keep_alias(), highlights_tags_properties_and_folds_are_parsed(), identical_diagrams_edit_the_clicked_block_only(), list_items_keep_their_markers_and_depth_for_highlighted_lists() (+3 more)

### Community 215 - "Axis"
Cohesion: 0.18
Nodes (9): axes_keep_round_steps_and_survive_zooming(), Axis, Between, between(), Jump, Pole, Steep, pi_step() (+1 more)

### Community 217 - "handles"
Cohesion: 0.29
Nodes (3): Fit, handles(), resized()

### Community 218 - ".get"
Cohesion: 0.18
Nodes (6): a_kept_graph_goes_below_its_equation(), decorate(), EquationPlots, equations_and_numeric_tables_index_inline_plots_with_note_variables(), fingerprints(), Showing

### Community 220 - "Write"
Cohesion: 0.18
Nodes (11): Built-in linter & problems, Callouts, Design your page, Draw on the page, Knowledge lifecycle & inline completion, Links between notes, Properties, embeds and live lists, Symbols (+3 more)

### Community 221 - "events.rs"
Cohesion: 0.21
Nodes (3): a_project_creates_its_folder_and_notes_and_opens_the_chosen_one(), refreshed(), the_worker_follows_the_notes_folder_on_its_own()

### Community 222 - "draw"
Cohesion: 0.31
Nodes (3): draw(), Easel, sticky()

### Community 224 - "render"
Cohesion: 0.33
Nodes (8): dbml_svg(), DiagramTheme, draw_blocks(), every_block_in_the_editor_tour_draws(), mermaid_svg(), render(), renders_mermaid_dbml_and_board_png(), svg_blocks_match_active_app_background_without_external_files()

### Community 225 - "Kind"
Cohesion: 0.16
Nodes (15): cache_key(), Kind, Circuit, Dbml, EmbeddedImage, Mermaid, RemoteImage, Schemdraw (+7 more)

### Community 226 - "desktop/src/glossary.rs"
Cohesion: 0.22
Nodes (3): definitions_match_words_and_choose_longer_phrases(), GlossaryIndex, GlossaryUi

### Community 227 - "electron"
Cohesion: 0.40
Nodes (3): electron, { contextBridge, ipcRenderer }, electron@^44.2.0

### Community 228 - "note-showcase.md"
Cohesion: 0.50
Nodes (3): A note is a page, not a text box, Other notes, live, Practise in place

### Community 229 - "TableLook"
Cohesion: 0.50
Nodes (4): TableLook, Gradient, Grid, Lines

### Community 230 - "related.rs"
Cohesion: 0.18
Nodes (11): a_changed_or_deleted_note_leaves_no_words_behind(), Entry, Index, note(), READ, Related, related(), SHARED (+3 more)

### Community 231 - "11. Development roadmap (audited against native `crates/`)"
Cohesion: 0.25
Nodes (8): 11. Development roadmap (audited against native `crates/`), Phase 1 — Knowledge foundation, Phase 2 — Technical workspace, Phase 3 — Learning intelligence, Phase 4 — Academic planning, Phase 5 — Mobile companion, Phase 6 — Accountability, Phase 7 — Advanced intelligence

### Community 232 - "deserialize"
Cohesion: 0.22
Nodes (3): Connections, Preferences, SyncResult

### Community 233 - "instant"
Cohesion: 0.24
Nodes (6): compatible_stream_sends_only_explicit_context(), handwriting_sends_one_explicit_png_to_loopback(), hosted_vision_sends_the_image_as_a_data_url_only_when_chosen(), ollama_ndjson_and_anthropic_sse_are_supported(), server(), truncated_stream_is_not_reported_as_success()

### Community 234 - ".read_note"
Cohesion: 0.27
Nodes (7): App, tab(), TabAction, Beside, Close, CloseOthers, Open

### Community 235 - "Diagrams"
Cohesion: 0.22
Nodes (9): Circuits, Databases, Diagrams, Drawings and sketches, Flowcharts, sequences and charts, Geometry & force diagrams, Network topologies, Schemdraw (+1 more)

### Community 236 - ".segments"
Cohesion: 0.39
Nodes (6): InkSegment, Cubic, Line, Quad, Stroke, stroke_svg()

### Community 237 - "web/package.json"
Cohesion: 0.04
Nodes (44): clsx, @radix-ui/react-checkbox, @radix-ui/react-context-menu, @radix-ui/react-navigation-menu, @radix-ui/react-radio-group, @radix-ui/react-scroll-area, @radix-ui/react-toggle, @radix-ui/react-tooltip (+36 more)

### Community 238 - "NotesContext.tsx"
Cohesion: 0.24
Nodes (13): Folder, getFolderId(), getNoteFolderId(), getNoteId(), IndexedNoteReferences, normalizeId(), Note, NotesContext (+5 more)

### Community 239 - "3. Desktop application"
Cohesion: 0.40
Nodes (5): 3.1 Engineering canvas, 3.2 Unified linter engine, 3.3 Lightweight contextual AI, 3. Desktop application, dbml()

### Community 241 - "Board"
Cohesion: 0.28
Nodes (7): canvas_paste_edit_autosave_and_reopen_use_desktop_event_loop(), empty_board(), CanvasObject, CanvasObjectKind, Image, Text, Board

### Community 242 - "settings.rs"
Cohesion: 0.17
Nodes (13): Protocol, Anthropic, Ollama, OpenAiCompatible, FONT_SETTING, host(), is_offline(), open_folder() (+5 more)

### Community 243 - "speed.rs"
Cohesion: 0.33
Nodes (8): body(), FOLDERS, frame(), measure_speed(), NOTES, seed(), settle(), Timing

### Community 245 - "tabs.rs"
Cohesion: 0.25
Nodes (4): MAX_TABS, SESSION_SETTING, sessions_restore_tabs_and_the_active_note(), Tabs

### Community 246 - "CitationKind"
Cohesion: 0.25
Nodes (8): CitationKind, Article, Book, Chapter, Conference, Misc, Report, Thesis

### Community 247 - "Highlights"
Cohesion: 0.25
Nodes (8): Circuits, diagrams and 3D parts inside the note, Equations you can play with, Fast on old hardware, Highlights, Notes that connect, Paper you can write on, Studying, planned, Your files stay yours

### Community 248 - "editor-tour.md"
Cohesion: 0.25
Nodes (7): Build and compute, CAD parts, Code that runs, Equations, Graph an equation, Math, The step checker

### Community 249 - "Study & Academic OS"
Cohesion: 0.29
Nodes (7): Academic planning & knowledge debt, Learn and remember, Modular built-in plugins, Practise inside a note, Study & Academic OS, Work from the keyboard, Your files and backups

### Community 253 - "Usage examples"
Cohesion: 0.33
Nodes (6): 1. Prepare for an exam without last-minute cramming, 2. Build connected lecture notes, 3. Turn a definition into a review habit, 4. Organize a research reading project, 5. Move to another device safely, Usage examples

### Community 254 - "Delimiter"
Cohesion: 0.40
Nodes (5): Delimiter, CloseDisplay, CloseInline, OpenDisplay, OpenInline

### Community 255 - "Heading"
Cohesion: 0.40
Nodes (5): Heading, Down, Nowhere, To, Up

### Community 256 - "QuestionKind"
Cohesion: 0.29
Nodes (5): QuestionKind, MultipleChoice, Numeric, Proof, ShortAnswer

### Community 257 - "14. Final product vision"
Cohesion: 0.50
Nodes (4): 14. Final product vision, Central feedback loop, Core principles, Open decisions and validation

### Community 258 - "repository"
Cohesion: 0.67
Nodes (3): repository, type, url

### Community 270 - "Bar"
Cohesion: 0.40
Nodes (5): Bar, Plain, Schottky, Tunnel, Zener

### Community 273 - "Align"
Cohesion: 0.50
Nodes (4): Align, Center, Left, Right

## Knowledge Gaps
- **916 isolated node(s):** `flowstate-ai`, `Auto`, `Text`, `Math`, `Circuit` (+911 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 2338 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **32 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Expr` connect `Expr` to `Func`, `formula.rs`, `read.rs`?**
  _High betweenness centrality (0.278) - this node is a cross-community bridge._
- **Are the 30 inferred relationships involving `App` (e.g. with `Desk` and `.wait()`) actually correct?**
  _`App` has 30 INFERRED edges - model-reasoned connections that need verification._
- **What connects `flowstate-ai`, `Auto`, `Text` to the rest of the system?**
  _916 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `api.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.1350806451612903 - nodes in this community are weakly interconnected._
- **Why does `scripts` connect `scripts` to `web/package.json`, `Expr`?**
  _High betweenness centrality (0.253) - this node is a cross-community bridge._
- **Should `Notes.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.0684811237928007 - nodes in this community are weakly interconnected._
- **Why does `test` connect `Expr` to `scripts`?**
  _High betweenness centrality (0.253) - this node is a cross-community bridge._