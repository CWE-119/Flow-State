# Graph Report - focus-flow-dashboard  (2026-12-20)

## Corpus Check
- 269 files · ~322,767 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: .ico 5, .ttf 3, (none) 2)

## Summary
- 5299 nodes · 12061 edges · 217 communities (199 shown, 18 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 263 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `4194be75`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- cn
- Notes.tsx
- Input
- MarkdownEditor.tsx
- TodoList.tsx
- web/package.json
- devDependencies
- Expr
- main.cjs
- index.js
- FeaturePlugin
- circuit_canvas.rs
- deadline-integrations.test.cjs
- api.ts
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
- App
- storage/src/continuity.rs
- duration
- Event
- Store
- reader.rs
- compilerOptions
- KnowledgeStage
- domain/src/canvas.rs
- study_week.rs
- keymap.rs
- domain/src/lib.rs
- crossref.rs
- desktop/src/continuity.rs
- .submit_form
- domain/src/citations.rs
- .fail
- graph.rs
- legacy.sql
- Explorer
- storage/src/learning.rs
- NodeKind
- graphics.rs
- backend/package.json
- ai/src/lib.rs
- storage/src/citations.rs
- Expr
- scripts
- integrations/src/catalog.rs
- App
- useAnnotations.ts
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
- streams.rs
- Store
- study_sources.rs
- plugins/src/lib.rs
- GraphView.tsx
- explorer.rs
- Button
- main.rs
- Native Rust development build
- settings.rs
- PROJECT_GUIDE.md
- components.json
- parse_draw_statement
- egui
- record
- canvas_render.rs
- assistant.rs
- Appearance
- circuit.rs
- CanvasStage.tsx
- GlossaryText.tsx
- .explorer_tree
- README.md
- Operation
- Paper
- math.rs
- Flow State: learning workflow and optimization plan
- compilerOptions
- .explorer_contents
- document.rs
- Citation
- completion.rs
- ref_path
- .problems_panel
- CitationKind
- wavedrom.rs
- InlineCircuitState
- domain/src/coach.rs
- LinterCategory
- Vim
- desktop/src/glossary.rs
- Study, research, and continuity
- Interpreter
- syntax.rs
- .open_note
- updates.rs
- .emit
- CircuitDiagram
- Store
- view.rs
- compilerOptions
- PaletteGroup
- caveman.md
- .show_with_circuit
- Graphs you can play with
- LabelAnchor
- application/src/lib.rs
- FormKind
- Shape
- motion.rs
- appearance.rs
- Windows releases and auto-updates
- .call
- Features
- .poll_updates
- draw
- CalendarSettings
- Usage examples
- Node
- local_ai.rs
- events.rs
- CodeBlock.tsx
- 11. Development roadmap (audited against native `crates/`)
- React to Rust parity audit
- katex
- .connection_settings
- workspace.rs
- repository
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
- ai/src/handwriting.rs
- .open_note
- desktop/src/coach.rs
- Motion
- Ui
- Card
- Pen
- Notes Explorer
- 6. Strict Mode: discipline and accountability
- Tok
- widgets.rs
- Marker
- 3. Desktop application
- latex.rs
- LintRule
- tabs.rs
- super
- 5. Intelligent time management engine
- 9. Additional learning features
- .study_availability_controls
- Stmt
- Tok
- keymap.rs
- 10. Software architecture
- Mode
- DragState
- .check
- FlowState masterplan: engineering notes, local AI, and exam coaching
- Contributing to FlowState
- 14. Final product vision
- project.rs
- layout.rs
- flowstate-desktop
- tag_chip
- @radix-ui/react-accordion
- Bar
- Warning
- @radix-ui/react-alert-dialog
- rehype-katex
- Document
- Grade
- Showing

## God Nodes (most connected - your core abstractions)
1. `cn()` - 106 edges
2. `App` - 104 edges
3. `Command` - 98 edges
4. `Button` - 76 edges
5. `react` - 75 edges
6. `Event` - 48 edges
7. `Icon` - 45 edges
8. `Base` - 44 edges
9. `lucide-react` - 43 edges
10. `NodeKind` - 40 edges

## Surprising Connections (you probably didn't know these)
- `3.1 Engineering canvas` --references--> `dbml()`  [INFERRED]
  docs/academic-os-product-blueprint.md → web/src/components/editor/CodeBlock.tsx
- `App` --references--> `Exam`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/exam.rs
- `App` --references--> `SettingsState`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/settings.rs
- `App` --references--> `Change`  [INFERRED]
  crates/desktop/src/app.rs → crates/desktop/src/vim/keymap.rs
- `next_action_prioritizes_missed_work_and_respects_workspace()` --calls--> `step()`  [INFERRED]
  crates/domain/src/study.rs → crates/domain/src/coach.rs

## Import Cycles
- 1-file cycle: `crates/ai/src/lib.rs -> crates/ai/src/lib.rs`
- 1-file cycle: `crates/desktop/src/catalog.rs -> crates/desktop/src/catalog.rs`
- 1-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/reader.rs`
- 1-file cycle: `crates/desktop/src/appearance.rs -> crates/desktop/src/appearance.rs`
- 1-file cycle: `crates/desktop/src/coach.rs -> crates/desktop/src/coach.rs`
- 2-file cycle: `crates/desktop/src/reader/blocks.rs -> crates/desktop/src/shortcuts.rs -> crates/desktop/src/reader/blocks.rs`
- 2-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/reader/blocks.rs -> crates/desktop/src/reader.rs`
- 3-file cycle: `crates/desktop/src/reader.rs -> crates/desktop/src/shortcuts.rs -> crates/desktop/src/reader/blocks.rs -> crates/desktop/src/reader.rs`

## Communities (217 total, 18 thin omitted)

### Community 0 - "cn"
Cohesion: 0.05
Nodes (64): date-fns, react, AudioVisualizer(), parseCssHsl(), SourceType, VizMode, colors, tools (+56 more)

### Community 1 - "Notes.tsx"
Cohesion: 0.07
Nodes (49): sonner, AnnotationDocument, folderColors, FoldersSidebar(), TreeNode, formatUpdated(), NoteRow, NoteRowProps (+41 more)

### Community 2 - "Input"
Cohesion: 0.11
Nodes (46): class-variance-authority, ContributionGrid(), DayData, ConnectionForm(), DeadlineConnections(), CardDraft, FlashcardComposer(), GlossaryManager() (+38 more)

### Community 3 - "MarkdownEditor.tsx"
Cohesion: 0.08
Nodes (53): InlineCode(), LatexTemplates, formatRelative(), formatSavedAt(), SaveIndicator(), SaveIndicatorProps, useAnnotations(), ANNOTATION_COLORS (+45 more)

### Community 4 - "TodoList.tsx"
Cohesion: 0.10
Nodes (35): motion, CategoryManager(), CategoryManagerProps, ColorSwatches(), TodoForm(), activityGradientColors, AnimatedTodo, AnimatedTodoProps (+27 more)

### Community 5 - "web/package.json"
Cohesion: 0.02
Nodes (117): clsx, cmdk, embla-carousel-react, @hookform/resolvers, input-otp, mermaid, next-themes, @radix-ui/react-aspect-ratio (+109 more)

### Community 6 - "devDependencies"
Cohesion: 0.06
Nodes (39): autoprefixer, concurrently, electron-builder, electron-is-dev, eslint, @eslint/js, eslint-plugin-react-hooks, eslint-plugin-react-refresh (+31 more)

### Community 7 - "Expr"
Cohesion: 0.06
Nodes (54): assignment(), check(), close(), compare(), Comparison, Different, Equal, Unknown (+46 more)

### Community 8 - "main.cjs"
Cohesion: 0.06
Nodes (19): electron, electron-updater, addModuleLookupPaths(), { app, BrowserWindow, ipcMain, Menu, desktopCapturer }, { autoUpdater }, fs, localApiToken, path (+11 more)

### Community 9 - "index.js"
Cohesion: 0.09
Nodes (27): registerContinuity(), handler(), app, cors, db, DEADLINE_SOURCES, deadlineMaintenance, displayWikiTarget() (+19 more)

### Community 10 - "FeaturePlugin"
Cohesion: 0.06
Nodes (24): FeaturePlugin, AcademicLinter, AcademicPlanner, AiAssistant, .ALL, CadOpenScad, CodeRunner, DrawingCanvas (+16 more)

### Community 11 - "circuit_canvas.rs"
Cohesion: 0.11
Nodes (23): ActiveCircuit, CircuitOutcome, color_hex(), delete_selected(), dist(), dist_to_segment(), group_tools(), handle_canvas_shortcuts() (+15 more)

### Community 12 - "deadline-integrations.test.cjs"
Cohesion: 0.11
Nodes (18): localOnly(), createIntegrationService(), decrypt(), encrypt(), key(), crypto, fs, registerDeadlineIntegrations() (+10 more)

### Community 13 - "api.ts"
Cohesion: 0.06
Nodes (53): Clock(), ActiveNoteSession(), Stats(), Timer(), TimerDigit(), AnimatedDigit(), AnimatedDigitProps, Counter() (+45 more)

### Community 14 - "steps"
Cohesion: 0.07
Nodes (28): concurrency, cancel-in-progress, group, run, GH_TOKEN, WIN_CSC_KEY_PASSWORD, WIN_CSC_LINK, jobs (+20 more)

### Community 15 - "continuity.cjs"
Cohesion: 0.12
Nodes (15): createContinuityService(), crypto, express, fs, githubRequest(), path, { promisify }, scrypt (+7 more)

### Community 16 - "Command"
Cohesion: 0.02
Nodes (73): Command, Backlinks, Backup, Changes, CompleteStep, CreateCard, CreateFolder, CreateGlossaryCard (+65 more)

### Community 17 - "DiagramBlocks.tsx"
Cohesion: 0.21
Nodes (10): DbmlDiagramComponent(), DbmlField, DbmlRef, DbmlTable, hashString(), MermaidDiagramComponent(), MermaidDiagramProps, mermaidSvgCache (+2 more)

### Community 19 - "study-continuity.test.cjs"
Cohesion: 0.23
Nodes (15): fail(), integer(), openDatabase(), sqlite3, textValue(), createStudyService(), planStudy(), { randomUUID } (+7 more)

### Community 20 - "circuitikz.rs"
Cohesion: 0.10
Nodes (26): CircuitTemplate, clamp_coord(), Cursor, DiagramKind, Circuitikz, Tikz, display_label(), extract_environment() (+18 more)

### Community 21 - "outline.rs"
Cohesion: 0.16
Nodes (8): App, current_heading(), dash_width(), Outline, OutlineAction, Jump, NewTab, Open

### Community 22 - "react"
Cohesion: 0.18
Nodes (22): Conflict, ContinuityPanel(), ContinuityStatus, Preview, RecallPanel(), StudySummary(), WorkspacePanel(), WorkspaceView() (+14 more)

### Community 23 - "use-toast.ts"
Cohesion: 0.13
Nodes (24): Toast, ToastAction, ToastActionElement, ToastClose, ToastDescription, ToastProps, ToastTitle, toastVariants (+16 more)

### Community 24 - "domain/src/linter.rs"
Cohesion: 0.11
Nodes (23): check_code_brackets(), CircuitTikZRule, CodeRule, col_to_byte(), FencedBlock, find_bracket_close(), find_invalid_circuitikz_tokens(), find_whole_word() (+15 more)

### Community 25 - "release-check.mjs"
Cohesion: 0.12
Nodes (10): containsFuseHiddenFile(), outputDir, projectDir, removeTrashDir(), backendPackage, builderConfig, dbStatus, rootPackage (+2 more)

### Community 26 - "categories.integration.test.cjs"
Cohesion: 0.13
Nodes (12): { after, before, test }, assert, { createServer }, http, { mkdtempSync, rmSync }, path, request(), rootDir (+4 more)

### Community 27 - "mod.rs"
Cohesion: 0.07
Nodes (40): APPLY_LINK, build_exact(), build_preview(), Built, dimension(), drawing(), dump_cad_previews(), Engine (+32 more)

### Community 28 - "Base"
Cohesion: 0.04
Nodes (47): Base, AmericanInductor, AsymFuse, Barrier, Battery, Battery1, Capacitor, ClosingSwitch (+39 more)

### Community 29 - "schemdraw.rs"
Cohesion: 0.07
Nodes (42): a_simple_loop_becomes_circuitikz(), ANCHORS, BJT, circuitikz(), controls(), decimal(), Device, device() (+34 more)

### Community 30 - "deadline-providers.cjs"
Cohesion: 0.19
Nodes (8): crypto, dns, externalId(), fetchDeadlines(), https, isoDate(), net, safeURL()

### Community 31 - "desktop/src/linter.rs"
Cohesion: 0.19
Nodes (9): build_workspace_index(), desktop_linter_validates_latex_and_dbml_with_real_parsers(), folder_paths(), host_validators(), lint_note(), lint_workspace(), WorkspaceIndex, ExternalValidators (+1 more)

### Community 32 - "IntersectionObserverMock"
Cohesion: 0.25
Nodes (3): @testing-library/jest-dom, @testing-library/jest-dom@^6.6.0, IntersectionObserverMock

### Community 33 - "ComponentKind"
Cohesion: 0.06
Nodes (29): CircuitComponent, ComponentKind, .ALL, Ammeter, Arrow, Battery, BidirectionalArrow, Capacitor (+21 more)

### Community 34 - "Page"
Cohesion: 0.06
Nodes (31): Page, Canvas, Diagrams, Features, Graph, Home, Learning, Notes (+23 more)

### Community 35 - "tailwindcss"
Cohesion: 0.40
Nodes (4): tailwindcss, tailwindcss-animate, tailwindcss-animate@^1.0.7, tailwindcss@^3.4.17

### Community 36 - "DrawCmd"
Cohesion: 0.09
Nodes (25): symbol_tool_button(), component_primitives(), DrawCmd, Circle, Line, Polyline, Rect, Text (+17 more)

### Community 37 - "Block"
Cohesion: 0.12
Nodes (21): Block, Code, Heading, Item, Math, Paragraph, Quote, Rule (+13 more)

### Community 38 - "integrations/src/lib.rs"
Cohesion: 0.08
Nodes (27): Preferences, Connection, credential(), external_id(), fetch(), fetch_note_image(), GoogleAuth, AccessToken (+19 more)

### Community 39 - "desktop/src/annotations.rs"
Cohesion: 0.10
Nodes (20): Annotations, App, bounds(), draw(), Layer, make_mark(), new_mark(), points() (+12 more)

### Community 40 - "Personal Academic Operating System"
Cohesion: 0.18
Nodes (11): 12. Competitive positioning, 13. Example daily product experience, 1. Core product philosophy, 2. Product ecosystem, 4.1 Knowledge lifecycle, 4.2 Concept-level mastery, 4. Knowledge construction system, 7. Recall Pulse: surprise recall (+3 more)

### Community 41 - "steps"
Cohesion: 0.05
Nodes (48): concurrency, cancel-in-progress, group, run, env, DOTNET_ROLL_FORWARD, FLOWSTATE_RELEASE_REPOSITORY, GH_TOKEN (+40 more)

### Community 42 - "App"
Cohesion: 0.07
Nodes (12): App, back_and_forward_follow_the_pages_visited(), Background, Migration, Plugin, closing_with_an_unsaved_focus_timer_asks_and_saves_the_session_first(), every_native_page_draws_with_a_populated_workspace(), FRAME (+4 more)

### Community 43 - "storage/src/continuity.rs"
Cohesion: 0.08
Nodes (11): CITATIONS, Envelope, MAX_SNAPSHOT_BYTES, NATIVE, REACT, CONFIG, device_key(), DeviceRecord (+3 more)

### Community 44 - "duration"
Cohesion: 0.10
Nodes (11): Catalog, Entry, Connections, SyncResult, CATALOG_PAGE, DATASET, Diagram, load() (+3 more)

### Community 45 - "Event"
Cohesion: 0.06
Nodes (34): Event, Annotations, AnnotationsSaved, Backlinks, CalendarSettingsLoaded, CalendarSettingsSaved, Changes, CommandFailed (+26 more)

### Community 46 - "Store"
Cohesion: 0.10
Nodes (4): validate_title(), PlanRequest, Store, study_availability()

### Community 47 - "reader.rs"
Cohesion: 0.06
Nodes (31): add_related_link(), App, apply_inline_completion(), block_search_opens_from_the_shortcut_and_escape_returns_to_the_note(), byte_index(), circuitikz_preview_opens_inline_canvas_only_on_double_click_and_syncs(), heading_key(), HIGHLIGHT_SETTING (+23 more)

### Community 48 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+12 more)

### Community 49 - "KnowledgeStage"
Cohesion: 0.12
Nodes (9): KnowledgeStage, .ALL, Captured, Mastered, Processing, Structured, Validated, ShareBundle (+1 more)

### Community 50 - "domain/src/canvas.rs"
Cohesion: 0.10
Nodes (21): Board, color(), hex(), InkSegment, Cubic, Line, Quad, legacy_import_preserves_source_and_render_order() (+13 more)

### Community 51 - "study_week.rs"
Cohesion: 0.11
Nodes (12): App, show_week(), week_bars(), WeeklyReview, WeekRequest, StudyDay, StudyWeek, moving_a_block_checks_shared_capacity_current_deadline_and_stale_edits() (+4 more)

### Community 52 - "keymap.rs"
Cohesion: 0.09
Nodes (22): Action, DeleteChar, Find, Insert, Move, Operate, Put, Redo (+14 more)

### Community 53 - "domain/src/lib.rs"
Cohesion: 0.13
Nodes (15): Change, Deadline, Drawing, DrawingSummary, FocusDay, Folder, GlossaryTerm, local_due_at() (+7 more)

### Community 54 - "crossref.rs"
Cohesion: 0.24
Nodes (12): Asset, check(), download(), ignores_electron_and_preview_versions_and_builds_trusted_asset_links(), PACKAGE_LIMIT, packages_must_match_their_checksum(), Published, Release (+4 more)

### Community 55 - "desktop/src/continuity.rs"
Cohesion: 0.17
Nodes (17): App, background_sync(), backup_dir(), backup_file(), Continuity, local_key(), Preview, preview() (+9 more)

### Community 56 - ".submit_form"
Cohesion: 0.14
Nodes (7): App, capitalize(), deadline_changed(), linked_deadline(), move_request(), pick_workspace(), local_day()

### Community 57 - "domain/src/citations.rs"
Cohesion: 0.11
Nodes (14): field(), bibliography_round_trip_keeps_citation_metadata_and_multiline_titles(), BibliographyImport, BIBTEX_LINK_ESCAPE, compact(), DOI_ESCAPE, expanded_field(), MAX_BIBLIOGRAPHY_BYTES (+6 more)

### Community 58 - ".fail"
Cohesion: 0.08
Nodes (22): App, canvas_paste_edit_autosave_and_reopen_use_desktop_event_loop(), CanvasUi, empty_board(), key(), Loaded, Image, Import (+14 more)

### Community 59 - "graph.rs"
Cohesion: 0.13
Nodes (14): App, Destination, Ambiguous, Folder, Missing, Note, Graph, Index (+6 more)

### Community 60 - "legacy.sql"
Cohesion: 0.13
Nodes (26): annotations, card_reviews, categories, deadlines, drawings, flashcards, folders, glossary_terms (+18 more)

### Community 62 - "storage/src/learning.rs"
Cohesion: 0.12
Nodes (14): Learning, FocusSession, Project, StudyItem, Card, Reading, Step, Workspace (+6 more)

### Community 63 - "NodeKind"
Cohesion: 0.05
Nodes (35): CircuitTool, Component, Delete, Node, Pan, Select, NodeKind, .ALL (+27 more)

### Community 64 - "graphics.rs"
Cohesion: 0.09
Nodes (31): board_png(), Cache, cache_key(), dbml_svg(), DiagramTheme, every_block_in_the_editor_tour_draws(), Kind, Circuit (+23 more)

### Community 65 - "backend/package.json"
Cohesion: 0.14
Nodes (17): dependencies, cors@^2.8.5, dotenv@^16.0.0, express@^5.2.1, sqlite3@^6.0.1, cors, dotenv, express (+9 more)

### Community 66 - "ai/src/lib.rs"
Cohesion: 0.13
Nodes (16): is_local(), local_endpoint(), recognize(), transcribe(), Cancellation, cancellation_prevents_network_request(), client(), credential() (+8 more)

### Community 67 - "storage/src/citations.rs"
Cohesion: 0.17
Nodes (10): BibliographyFormat, BibTeX, Ris, CitationImportReport, insert_reading(), readings(), SourceIndex, Store (+2 more)

### Community 68 - "Expr"
Cohesion: 0.14
Nodes (22): Expr, Assert, Binary, Bool, Call, Each, Echo, For (+14 more)

### Community 69 - "scripts"
Cohesion: 0.11
Nodes (18): scripts, build, build:dev, build:electron, build:electron:all, build:electron:linux, build:electron:mac, build:electron:win (+10 more)

### Community 70 - "integrations/src/catalog.rs"
Cohesion: 0.11
Nodes (12): svg(), svg_preserves_spaces_and_escapes_markup(), TEMPLATES, Author, Issued, LIMIT, lookup_accepts_records_with_unknown_dates_and_null_fields(), lookup_maps_citation_fields_and_checks_the_requested_doi() (+4 more)

### Community 71 - "App"
Cohesion: 0.09
Nodes (13): App, Dashboard, dashboard_column(), PlanningCard, Reminders, Tasks, ReminderAction, Delete (+5 more)

### Community 72 - "useAnnotations.ts"
Cohesion: 0.31
Nodes (12): AnnotationOverlay(), AnnotationOverlayProps, genId(), AnnotationBase, AnnotationCanvas, AnnotationElement, AnnotationTool, CircleAnnotation (+4 more)

### Community 73 - "desktop/src/handwriting.rs"
Cohesion: 0.13
Nodes (15): App, canvas_capture_crops_ink_and_rejects_a_fully_erased_page(), Engine, Local, Provider, Handwriting, Outcome, Prepared (+7 more)

### Community 74 - "record"
Cohesion: 0.20
Nodes (8): initialize(), insert_task(), load_task(), repeat_task(), Store, task(), TASK_COLUMNS, validate_task()

### Community 75 - "steps"
Cohesion: 0.07
Nodes (26): DOTNET_ROLL_FORWARD, jobs, native, os, name, runs-on, steps, strategy (+18 more)

### Community 76 - "vault.rs"
Cohesion: 0.21
Nodes (8): collect_markdown(), Entry, markdown_file(), MAX_BYTES, MAX_DEPTH, MAX_NOTES, read_bounded(), regular_file()

### Community 77 - "Form"
Cohesion: 0.11
Nodes (16): Form, Card, EditFolder, Folder, Glossary, MoveStudyBlock, Project, QuickTask (+8 more)

### Community 78 - "Icon"
Cohesion: 0.06
Nodes (34): Icon, Back, Calendar, Check, Clock, Close, Expand, File (+26 more)

### Community 79 - "study.rs"
Cohesion: 0.18
Nodes (10): next_action(), next_action_prioritizes_missed_work_and_respects_workspace(), NextAction, Block, Recall, plan(), plan_with_availability(), respects_other_course_workload() (+2 more)

### Community 80 - "github.rs"
Cohesion: 0.18
Nodes (8): CONTENT, LIMIT, Metadata, REACT_CONTENT, RemoteBackup, Repository, request(), response()

### Community 81 - "Snapshot"
Cohesion: 0.20
Nodes (7): cipher(), columns(), quoted(), read_tables(), replace_tables(), Snapshot, Store

### Community 82 - "Action"
Cohesion: 0.05
Nodes (49): App, Action, AiConnections, Assistant, Back, Block, Commands, Edit (+41 more)

### Community 83 - "desktop/src/tasks.rs"
Cohesion: 0.22
Nodes (7): App, category_color(), pick_category(), quick_add_keeps_the_full_editor_draft_and_uses_the_current_category(), recurrence_options(), Tasks, Task

### Community 84 - "streams.rs"
Cohesion: 0.27
Nodes (6): compatible_stream_sends_only_explicit_context(), handwriting_sends_one_explicit_png_to_loopback(), hosted_vision_sends_the_image_as_a_data_url_only_when_chosen(), ollama_ndjson_and_anthropic_sse_are_supported(), server(), truncated_stream_is_not_reported_as_success()

### Community 85 - "Store"
Cohesion: 0.06
Nodes (12): normalize_tags(), MAX_ENCRYPTED_BYTES, Row, card(), CARD_COLUMNS, note(), NOTE_COLUMNS, note_search_terms() (+4 more)

### Community 86 - "study_sources.rs"
Cohesion: 0.17
Nodes (9): App, CitationLookup, matches_query(), reading_note(), SourceAction, CopyBibTeX, Edit, Remove (+1 more)

### Community 87 - "plugins/src/lib.rs"
Cohesion: 0.16
Nodes (7): denies_host_imports(), fuel_stops_infinite_plugins(), Manifest, MAX_TEXT, Plugin, plugin(), transforms_text_without_host_access()

### Community 88 - "GraphView.tsx"
Cohesion: 0.20
Nodes (17): buildGraph(), displayTitle(), extractLinks(), Folder, getFolderId(), getNoteId(), getRadius(), GraphLink (+9 more)

### Community 89 - "explorer.rs"
Cohesion: 0.11
Nodes (18): ACTION, collapsed_and_filtered_subtrees_keep_the_correct_branches(), COMPACT_WIDTH, DraggedNote, Entry, Folder, FIELD_PADDING, INDENT (+10 more)

### Community 90 - "Button"
Cohesion: 0.05
Nodes (75): lucide-react, @testing-library/react, vitest, App(), Canvas, FocusShowcase, GraphShowcase, Help (+67 more)

### Community 91 - "main.rs"
Cohesion: 0.11
Nodes (19): compile_resources(), escape_rc_path(), find_rc_exe(), main(), parse_version(), Action, Backup, Check (+11 more)

### Community 92 - "Native Rust development build"
Cohesion: 0.12
Nodes (16): Available in the native build, Connections, Drawing canvas, Encrypted workspace recovery, Keyboard and appearance, Migrate safely, Native packages and updates, Native Rust development build (+8 more)

### Community 93 - "settings.rs"
Cohesion: 0.11
Nodes (20): Protocol, Anthropic, Ollama, OpenAiCompatible, FONT_SETTING, host(), is_offline(), PRESETS (+12 more)

### Community 94 - "PROJECT_GUIDE.md"
Cohesion: 0.10
Nodes (19): Automatic and manual local backups, Backups and device sync, Browser development, Build, test, and contribute, Configuration and data location, Connect your calendars, Get started, Install the desktop app (+11 more)

### Community 95 - "components.json"
Cohesion: 0.12
Nodes (16): aliases, components, hooks, lib, ui, utils, rsc, $schema (+8 more)

### Community 96 - "parse_draw_statement"
Cohesion: 0.29
Nodes (9): CircuitNode, clamp_point(), Cursor<'a>, parse_coordinate_statement(), parse_draw_statement(), parse_node_kind_and_meta(), parse_node_statement(), split_statements() (+1 more)

### Community 97 - "egui"
Cohesion: 0.14
Nodes (10): accent(), apply(), card(), DANGER, display(), IMPORTANT, install_fonts(), stage_color() (+2 more)

### Community 98 - "record"
Cohesion: 0.08
Nodes (9): digest(), Store, folder(), insert_folder(), Store, Store, record(), Store (+1 more)

### Community 99 - "canvas_render.rs"
Cohesion: 0.19
Nodes (13): color_image(), decode_image(), decode_image_bytes(), embedded_images_preserve_alpha_and_reject_external_or_oversized_input(), eraser_removes_alpha_instead_of_painting_background(), import_image(), local_import_normalizes_to_portable_png(), MAX_BYTES (+5 more)

### Community 100 - "assistant.rs"
Cohesion: 0.13
Nodes (10): Assistant, Message, Event, Finished, PRACTICE_EXAM, Scope, None, Note (+2 more)

### Community 101 - "Appearance"
Cohesion: 0.14
Nodes (10): App, Appearance, DesktopAppearance, ProbeRequest, start_probe(), ThemeSource, .CHOICES, Omarchy (+2 more)

### Community 102 - "circuit.rs"
Cohesion: 0.06
Nodes (40): annotation(), bare_environments_are_fenced_but_fenced_ones_are_left_alone(), build(), color(), every_template_draws_cleanly(), fence_environments(), fence_environments_with_map(), FONT (+32 more)

### Community 103 - "CanvasStage.tsx"
Cohesion: 0.17
Nodes (17): konva, react-konva, konva@^10.2.0, react-konva@^18.2.14, CanvasStageProps, LoadedImage, CanvasToolbarProps, CanvasNode (+9 more)

### Community 104 - "GlossaryText.tsx"
Cohesion: 0.30
Nodes (13): buildTermRegex(), escapeRegex(), GlossaryText(), glossifyChildren(), parse(), Piece, splitPlain(), TermChip() (+5 more)

### Community 105 - ".explorer_tree"
Cohesion: 0.25
Nodes (14): Action, CopyLink, DeleteNote, EditFolder, MoveNote, NewFolder, NewNote, Open (+6 more)

### Community 106 - "README.md"
Cohesion: 0.15
Nodes (8): Download, Legacy web/Electron app, License, Native app (primary), npm packages in the local backend (124), npm packages in the web and Electron app (567), Rust crates in the native app (582), Third-party notices

### Community 107 - "Operation"
Cohesion: 0.20
Nodes (10): Operation, Annotation, CalendarSettings, DeleteNote, Draft, Drawing, Note, OpenDrawing (+2 more)

### Community 108 - "Paper"
Cohesion: 0.20
Nodes (6): Paper, .ALL, Dots, Grid, Lined, Plain

### Community 109 - "math.rs"
Cohesion: 0.13
Nodes (15): Cache, Delimiter, CloseDisplay, CloseInline, OpenDisplay, OpenInline, Entry, every_latex_template_renders_inline_and_as_a_block() (+7 more)

### Community 110 - "Flow State: learning workflow and optimization plan"
Cohesion: 0.18
Nodes (11): Flow State: learning workflow and optimization plan, P0 — Safe native migration and familiar UI, P1 — A coherent daily study workflow, P2 — Depth for technical learning and research, P3 — Collaboration and extensibility, Performance plan, Priority order and acceptance criteria, Product decision (+3 more)

### Community 111 - "compilerOptions"
Cohesion: 0.12
Nodes (15): compilerOptions, allowImportingTsExtensions, isolatedModules, lib, module, moduleDetection, moduleResolution, noEmit (+7 more)

### Community 113 - "document.rs"
Cohesion: 0.17
Nodes (11): callout_and_legacy_video_render_without_enabling_raw_html(), callout_style(), heading_positions(), headings_record_nested_extent_and_wikilinks_keep_alias(), layout_positions(), LayoutPositions, list_items_keep_their_markers_and_depth_for_highlighted_lists(), markdown() (+3 more)

### Community 114 - "Citation"
Cohesion: 0.19
Nodes (12): clean(), bibtex_entry(), Citation, citation_key(), doi_url(), http_url(), key_character(), large_collaborations_have_compact_references_and_complete_exports() (+4 more)

### Community 115 - "completion.rs"
Cohesion: 0.12
Nodes (18): active_fence_language(), CIRCUIT_TO_PARTS, CompletionKind, Ai, Circuitikz, Citation, Glossary, Latex (+10 more)

### Community 116 - "ref_path"
Cohesion: 0.25
Nodes (5): vite, @vitejs/plugin-react-swc, vite@^8.2.0, @vitejs/plugin-react-swc@^4.3.3, chunkGroups

### Community 117 - ".problems_panel"
Cohesion: 0.15
Nodes (6): App, count_severities(), LinterUi, problems_panel_renders_diagnostics_and_jumps_to_exact_line(), Diagnostic, line_col_to_char_offset()

### Community 118 - "CitationKind"
Cohesion: 0.25
Nodes (8): CitationKind, Article, Book, Chapter, Conference, Misc, Report, Thesis

### Community 119 - "wavedrom.rs"
Cohesion: 0.07
Nodes (37): BRICK, cells(), data_fill(), DISPLAY, dots_extend_the_previous_state(), FONT, Group, groups_gaps_and_arrows_are_handled() (+29 more)

### Community 120 - "InlineCircuitState"
Cohesion: 0.22
Nodes (3): InlineCircuitState, InlineHost, InlineHost<'a>

### Community 121 - "domain/src/coach.rs"
Cohesion: 0.21
Nodes (15): date(), day(), exam_plans_protect_revision_and_warn_when_behind(), ExamRequest, free_days(), HISTORY_DAYS, is_exam(), mastery() (+7 more)

### Community 122 - "LinterCategory"
Cohesion: 0.12
Nodes (12): KnowledgeRule, LinterCategory, Accessibility, .ALL, CircuitTikZ, Code, Knowledge, LaTeX (+4 more)

### Community 123 - "Vim"
Cohesion: 0.15
Nodes (5): Edit, Edit<'a>, editor_settings_validate_and_save_custom_keys_across_restarts(), Input, Vim

### Community 124 - "desktop/src/glossary.rs"
Cohesion: 0.16
Nodes (6): definitions_match_words_and_choose_longer_phrases(), GlossaryIndex, GlossaryUi, AvailabilityDraft, AvailabilityEditor, overbooked_dates()

### Community 125 - "Study, research, and continuity"
Cohesion: 0.12
Nodes (13): Backend endpoints, Canvas LMS, End dates, Activity, and connections, Google Calendar, Sync and storage, Suggested research and education roadmap, Active recall, Backups and restore drills (+5 more)

### Community 126 - "Interpreter"
Cohesion: 0.19
Nodes (13): binary(), Interpreter, point(), Value, Bool, Class, Drawing, Element (+5 more)

### Community 127 - "syntax.rs"
Cohesion: 0.17
Nodes (5): cache_key(), Cached, highlight(), job(), rust_code_retains_text_and_gets_distinct_colors()

### Community 128 - ".open_note"
Cohesion: 0.16
Nodes (3): App, App, App

### Community 129 - "updates.rs"
Cohesion: 0.11
Nodes (22): an_update_replaces_the_program_file_in_one_step(), CheckResult, CREDIT, EXECUTABLE, executable(), Install, install_release(), INTERVAL (+14 more)

### Community 130 - ".emit"
Cohesion: 0.15
Nodes (9): find_citations(), find_markdown_links(), find_wikilinks(), LintContext<'a>, ReferencesRule, Severity, Error, Suggestion (+1 more)

### Community 131 - "CircuitDiagram"
Cohesion: 0.14
Nodes (5): CircuitDiagram, parses_chained_circuitikz_and_round_trips_cleanly(), parses_orthogonal_corners_and_all_templates_produce_valid_svg(), parses_xor_logic_gate_with_named_pins_and_document_wrapper(), preserves_unsupported_tikz_lines_without_data_loss()

### Community 133 - "view.rs"
Cohesion: 0.12
Nodes (24): view_key(), Buffers, CREASE_DEGREES, cross(), dot(), F3, normalize(), png() (+16 more)

### Community 134 - "compilerOptions"
Cohesion: 0.18
Nodes (10): compilerOptions, allowJs, noImplicitAny, noUnusedLocals, noUnusedParameters, paths, skipLibCheck, strictNullChecks (+2 more)

### Community 135 - "PaletteGroup"
Cohesion: 0.22
Nodes (9): PaletteGroup, .ALL, Geometry, Logic, Network, Nodes, Passive, Sources (+1 more)

### Community 137 - ".show_with_circuit"
Cohesion: 0.23
Nodes (10): band(), band_toned(), inline(), list_item(), ListStyle, paint_marker(), RenderCapabilities, step_finding() (+2 more)

### Community 138 - "Graphs you can play with"
Cohesion: 0.06
Nodes (30): A simple curve, Build and compute, CAD parts, Calculus: slope, tangent and area, Callouts, Circuits, Code that runs, Databases (+22 more)

### Community 139 - "LabelAnchor"
Cohesion: 0.29
Nodes (6): LabelAnchor, Above, Below, Center, Left, Right

### Community 141 - "FormKind"
Cohesion: 0.13
Nodes (14): FormKind, Card, EditFolder, Folder, Glossary, MoveStudyBlock, Project, QuickTask (+6 more)

### Community 142 - "Shape"
Cohesion: 0.11
Nodes (25): Affine, .IDENTITY, convex(), directions(), hull(), minkowski(), primitive_distances_are_exact(), Shape (+17 more)

### Community 143 - "motion.rs"
Cohesion: 0.18
Nodes (23): following_line(), Kind, kind(), Punctuation, Space, Word, last_on_line(), line_end() (+15 more)

### Community 144 - "appearance.rs"
Cohesion: 0.24
Nodes (11): DesktopColors, omarchy_palette(), OmarchyColors, parse_palette(), read_omarchy(), read_system_theme(), reads_current_and_legacy_omarchy_palettes(), REFRESH_INTERVAL (+3 more)

### Community 145 - "Windows releases and auto-updates"
Cohesion: 0.25
Nodes (7): Automated release flow, Build types, Manual fallback, Signing, Troubleshooting, Verify the real updater path, Windows releases and auto-updates

### Community 146 - ".call"
Cohesion: 0.20
Nodes (12): Arg, Call, call_objects(), Children, Function, Interpreter, intersection(), Module (+4 more)

### Community 147 - "Features"
Cohesion: 0.29
Nodes (7): Active recall and glossary, Connected Markdown notes, Course and research workspaces, Features, Focus, tasks, and Activity, Local storage and continuity, Visual canvas

### Community 149 - "draw"
Cohesion: 0.26
Nodes (8): Rect, callout(), confirm_delete(), dashed_rect(), draw(), flag_chip(), icon_at(), inline_icon()

### Community 150 - "CalendarSettings"
Cohesion: 0.22
Nodes (3): CalendarSettings, remembered_credentials_reopen_locally_and_are_excluded_from_backups(), Store

### Community 151 - "Usage examples"
Cohesion: 0.33
Nodes (6): 1. Prepare for an exam without last-minute cramming, 2. Build connected lecture notes, 3. Turn a definition into a review habit, 4. Organize a research reading project, 5. Move to another device safely, Usage examples

### Community 152 - "Node"
Cohesion: 0.07
Nodes (29): Gate, And, Buffer, Nand, Nor, Not, Or, Xnor (+21 more)

### Community 153 - "local_ai.rs"
Cohesion: 0.15
Nodes (12): BASE_URL, CHAT_SETTING, LocalAi, Pull, pull_progress(), setup_card(), Status, Checking (+4 more)

### Community 155 - "CodeBlock.tsx"
Cohesion: 0.33
Nodes (8): CodeBlock, CodeBlockProps, DBML_ALIASES, getIsDarkTheme(), MERMAID_ALIASES, normalizeLanguage(), DbmlDiagram, MermaidDiagram

### Community 156 - "11. Development roadmap (audited against native `crates/`)"
Cohesion: 0.25
Nodes (8): 11. Development roadmap (audited against native `crates/`), Phase 1 — Knowledge foundation, Phase 2 — Technical workspace, Phase 3 — Learning intelligence, Phase 4 — Academic planning, Phase 5 — Mobile companion, Phase 6 — Accountability, Phase 7 — Advanced intelligence

### Community 157 - "React to Rust parity audit"
Cohesion: 0.33
Nodes (6): Notes and drawing, Notion-style workflows, Planning and dashboard, React to Rust parity audit, Study and continuity, Verification

### Community 160 - "workspace.rs"
Cohesion: 0.05
Nodes (11): counts(), migrate_copy(), PASSPHRASE, REACT_BACKUP, migrated_iso_tasks_keep_categories_and_recurrence_on_edit_and_completion(), backup_is_independent_and_export_refuses_overwrite(), legacy_source_is_rejected_until_explicitly_copied(), migration_preserves_unknown_tables_and_wal_without_overwriting_source() (+3 more)

### Community 161 - "repository"
Cohesion: 0.67
Nodes (3): repository, type, url

### Community 162 - "export.rs"
Cohesion: 0.19
Nodes (10): engine(), ENGINES, escape(), latex(), listing_language(), markdown_becomes_a_latex_article(), on_path(), pdf() (+2 more)

### Community 163 - "vim.rs"
Cohesion: 0.11
Nodes (16): character_search_respects_lines_operators_repeats_and_literal_counts(), editor_input(), linewise_put_preserves_final_newline_and_word_objects_accept_counts(), Mode, Insert, Normal, Visual, Find (+8 more)

### Community 164 - "Value"
Cohesion: 0.17
Nodes (14): Args, binary(), multiply(), negate(), radius(), Value, Bool, Func (+6 more)

### Community 165 - ".path"
Cohesion: 0.22
Nodes (7): Builder, Lexer, Named, NodeSpec, number(), options(), Style

### Community 166 - "plots.rs"
Cohesion: 0.06
Nodes (58): animate(), arrow(), COLORS, equal_units(), fill_strips(), fit(), height(), identical_plot_blocks_have_independent_controls_and_keep_their_height() (+50 more)

### Community 167 - "blocks.rs"
Cohesion: 0.13
Nodes (17): App, block_at(), BlockAction, Copy, Down, DropBefore, Duplicate, Recall (+9 more)

### Community 168 - "cells.rs"
Cohesion: 0.15
Nodes (18): cells_run_with_a_time_limit_and_report_errors(), controls(), decode(), execute(), execute_for(), installed(), interpreter(), key() (+10 more)

### Community 169 - "solid.rs"
Cohesion: 0.14
Nodes (16): a_plate_with_a_hole_meshes_to_the_right_volume(), Aabb, build(), capped_cone(), dot2(), FAR, Grid, Mesh (+8 more)

### Community 170 - "Element"
Cohesion: 0.18
Nodes (17): add(), coordinate(), Element, Form, Bipole, Current, form(), Device (+9 more)

### Community 171 - "scad.rs"
Cohesion: 0.16
Nodes (21): a_parametric_plate_has_the_right_volume(), assignment(), compare(), errors_name_the_line_and_notes_list_what_is_skipped(), evaluate(), facets(), lookup(), MAX_DEPTH (+13 more)

### Community 172 - "P"
Cohesion: 0.22
Nodes (15): add(), extent(), Frame, identity(), length(), lerp(), mul(), node_anchor() (+7 more)

### Community 173 - "ai/src/handwriting.rs"
Cohesion: 0.16
Nodes (17): BASE, CIRCUIT, is_loopback(), known_vision(), local_base(), local_models(), LocalModel, MATH (+9 more)

### Community 176 - ".open_note"
Cohesion: 0.31
Nodes (3): App, App, example()

### Community 177 - "desktop/src/coach.rs"
Cohesion: 0.14
Nodes (12): Advice, App, Coach, COACH_PROMPT, hour_label(), learn_title(), revise_title(), summary() (+4 more)

### Community 178 - "Motion"
Cohesion: 0.10
Nodes (18): Motion, BackBigWord, BackWord, BigWord, Down, EndBigWord, EndWord, FirstLine (+10 more)

### Community 179 - "Ui"
Cohesion: 0.36
Nodes (6): App, badge(), divider(), group(), row(), status()

### Community 180 - "Card"
Cohesion: 0.52
Nodes (4): App, mastery(), weakest(), Card

### Community 181 - "Pen"
Cohesion: 0.30
Nodes (10): diode(), draw_gate(), draw_node(), draw_symbol(), Fill, Ink, None, Paper (+2 more)

### Community 182 - "Notes Explorer"
Cohesion: 0.11
Nodes (19): Built-in Linter & Problems Panel, CAD models (OpenSCAD), Circuits, Geometry & Network diagrams (CircuiTikZ / TikZ), Code cells, plots and export, Edit and live preview, Editor tour, Equations, Exam coach (+11 more)

### Community 183 - "6. Strict Mode: discipline and accountability"
Cohesion: 0.33
Nodes (6): 6.1 Morning activation protocol, 6.2 Question challenge system, 6.3 Answer validation, 6.4 Discipline levels, 6.5 Safety and platform constraints, 6. Strict Mode: discipline and accountability

### Community 184 - "Tok"
Cohesion: 0.31
Nodes (10): lex(), Line, split(), Tok, Format, Name, Num, Op (+2 more)

### Community 185 - "widgets.rs"
Cohesion: 0.20
Nodes (13): check(), chip(), chip_width(), danger_button(), friendly_day(), friendly_when(), list_row(), more_menu() (+5 more)

### Community 186 - "Marker"
Cohesion: 0.40
Nodes (4): Marker, Bullet, Number, Task

### Community 187 - "3. Desktop application"
Cohesion: 0.40
Nodes (5): 3.1 Engineering canvas, 3.2 Unified linter engine, 3.3 Lightweight contextual AI, 3. Desktop application, dbml()

### Community 188 - "latex.rs"
Cohesion: 0.18
Nodes (9): at(), math_at(), placeholder(), placeholders_select_the_first_short_argument(), Span, spans(), t(), Template (+1 more)

### Community 189 - "LintRule"
Cohesion: 0.26
Nodes (8): AccessibilityRule, clean_well_formed_note_produces_zero_errors_or_warnings(), disabled_categories_and_line_col_offset_work_with_unicode(), empty_sets(), lifecycle_linter_warns_when_validated_note_has_todos(), LintEngine, LintRule, lints_all_eight_categories_deterministically()

### Community 190 - "tabs.rs"
Cohesion: 0.23
Nodes (10): MAX_TABS, SESSION_SETTING, sessions_restore_tabs_and_the_active_note(), tab(), TabAction, Beside, Close, CloseOthers (+2 more)

### Community 191 - "super"
Cohesion: 0.15
Nodes (10): card(), Exam, exams_draw_the_weakest_cards_first(), QUESTIONS, note(), related(), STOP, Suggestion (+2 more)

### Community 192 - "5. Intelligent time management engine"
Cohesion: 0.40
Nodes (5): 5.1 User configuration, 5.2 Academic workload estimation, 5.3 Capacity planner, 5.4 Behaviour-based adaptation, 5. Intelligent time management engine

### Community 193 - "9. Additional learning features"
Cohesion: 0.40
Nodes (5): 9.1 Knowledge dependency graph, 9.2 Mistake journal, 9.3 Academic debt, 9.4 Examination preparation mode, 9. Additional learning features

### Community 195 - "Stmt"
Cohesion: 0.36
Nodes (8): parse(), Stmt, Assign, Call, Function, If, Include, Module

### Community 196 - "Tok"
Cohesion: 0.24
Nodes (9): describe(), lex(), Tok, End, Ident, Num, Str, Sym (+1 more)

### Community 197 - "keymap.rs"
Cohesion: 0.12
Nodes (19): arrow(), bind(), Binding, CHARACTER_SEARCH, EDITING, EXTENDED_MOTIONS, Keymap, Match (+11 more)

### Community 198 - "10. Software architecture"
Cohesion: 0.50
Nodes (4): 10.1 Native technology stack (current implementation & optimization base), 10.2 Modular plugin architecture (Core vs Built-in Plugins), 10.3 Core domain entities, 10. Software architecture

### Community 199 - "Mode"
Cohesion: 0.22
Nodes (7): every_mode_keeps_the_safety_rules_and_circuits_name_the_fence(), Mode, .ALL, Auto, Circuit, Math, Text

### Community 200 - "DragState"
Cohesion: 0.22
Nodes (9): DragState, MoveComponent, MoveEndpoint, MoveNode, Pan, PlaceComponent, Endpoint, From (+1 more)

### Community 201 - ".check"
Cohesion: 0.18
Nodes (7): check_latex_braces(), check_latex_environments(), check_left_right(), check_tikz_delimiters(), find_missing_tikz_semicolons(), LaTeXRule, TikZRule

### Community 202 - "FlowState masterplan: engineering notes, local AI, and exam coaching"
Cohesion: 0.22
Nodes (9): FlowState masterplan: engineering notes, local AI, and exam coaching, Phase 1: Circuits (CircuiTikZ). Done, Phase 2: Local AI by default, handwriting to Markdown, LaTeX and circuits. Done, Phase 3: Engineering diagrams. Done, Phase 4: Parametric CAD in Markdown. Done, Phase 5: Exam coach (local AI study planner). Done, Phase 6: Later, Principles (+1 more)

### Community 203 - "Contributing to FlowState"
Cohesion: 0.25
Nodes (8): Contributing to FlowState, Licence of contributions, Making a change, Native app (Rust), Privacy and safety, Reporting a problem, Third-party code, Web and Electron app

### Community 204 - "14. Final product vision"
Cohesion: 0.50
Nodes (4): 14. Final product vision, Central feedback loop, Core principles, Open decisions and validation

### Community 205 - "project.rs"
Cohesion: 0.29
Nodes (5): CALCULATIONS, MANUFACTURING, MATERIALS, REQUIREMENTS, SPECIFICATIONS

### Community 206 - "layout.rs"
Cohesion: 0.12
Nodes (10): App, cursor(), live_preview_renders_the_current_keystroke_and_preserves_undo_across_resizes(), LivePreview, MIN_PANE, preview_follows_relative_scroll_only_while_linked_and_resets_on_navigation(), split_choice_survives_restart_and_explorer_reopens_in_both_layouts(), sync_scroll_aligns_blocks_accurately_across_uneven_content_heights() (+2 more)

### Community 207 - "flowstate-desktop"
Cohesion: 0.48
Nodes (7): flowstate-ai, flowstate-application, flowstate-desktop, flowstate-domain, flowstate-integrations, flowstate-plugins, flowstate-storage

### Community 208 - "tag_chip"
Cohesion: 0.33
Nodes (6): tag_chip(), tag_color(), TagClick, Clicked, None, Remove

### Community 210 - "Bar"
Cohesion: 0.40
Nodes (5): Bar, Plain, Schottky, Tunnel, Zener

### Community 211 - "Warning"
Cohesion: 0.20
Nodes (10): Warning, BehindPace, ExamPassed, MissedStreak, NoLearningTime, Overdue, Overloaded, ShortRevision (+2 more)

### Community 217 - "Grade"
Cohesion: 0.40
Nodes (5): Grade, Again, Easy, Good, Hard

## Knowledge Gaps
- **687 isolated node(s):** `flowstate-ai`, `Auto`, `Text`, `Math`, `Circuit` (+682 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1862 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **18 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `.open_note`, `updates.rs`, `application/src/lib.rs`, `appearance.rs`, `Audio`, `.poll_updates`, `outline.rs`, `local_ai.rs`, `desktop/src/linter.rs`, `workspace.rs`, `Page`, `desktop/src/annotations.rs`, `blocks.rs`, `duration`, `reader.rs`, `desktop/src/coach.rs`, `study_week.rs`, `keymap.rs`, `desktop/src/continuity.rs`, `.submit_form`, `.fail`, `graph.rs`, `Explorer`, `storage/src/learning.rs`, `super`, `tabs.rs`, `keymap.rs`, `App`, `desktop/src/handwriting.rs`, `layout.rs`, `Action`, `desktop/src/tasks.rs`, `study_sources.rs`, `explorer.rs`, `settings.rs`, `egui`, `assistant.rs`, `Appearance`, `.problems_panel`, `desktop/src/glossary.rs`?**
  _High betweenness centrality (0.068) - this node is a cross-community bridge._
- **Are the 26 inferred relationships involving `App` (e.g. with `Annotations` and `Appearance`) actually correct?**
  _`App` has 26 INFERRED edges - model-reasoned connections that need verification._
- **What connects `flowstate-ai`, `Auto`, `Text` to the rest of the system?**
  _687 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `cn` be split into smaller, more focused modules?**
  _Cohesion score 0.051935081148564294 - nodes in this community are weakly interconnected._
- **Why does `Command` connect `Command` to `Operation`, `application/src/lib.rs`, `Event`, `Form`, `CalendarSettings`?**
  _High betweenness centrality (0.032) - this node is a cross-community bridge._
- **Should `Notes.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.07344632768361582 - nodes in this community are weakly interconnected._
- **Why does `Warning` connect `Warning` to `desktop/src/coach.rs`, `domain/src/coach.rs`?**
  _High betweenness centrality (0.021) - this node is a cross-community bridge._