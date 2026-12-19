# Graph Report - focus-flow-dashboard  (2026-12-20)

## Corpus Check
- 273 files · ~335,954 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 17 file(s) not represented in the graph (top: .ico 5, .ttf 3, (none) 2)

## Summary
- 5476 nodes · 12474 edges · 221 communities (204 shown, 17 thin omitted)
- Extraction: 98% EXTRACTED · 2% INFERRED · 0% AMBIGUOUS · INFERRED: 277 edges (avg confidence: 0.74)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `58dc83d3`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- utils.ts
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
- App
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
- App
- domain/src/citations.rs
- .fail
- graph.rs
- legacy.sql
- Explorer
- domain/src/planner.rs
- NodeKind
- graphics.rs
- backend/package.json
- ai/src/lib.rs
- storage/src/citations.rs
- Expr
- scripts
- integrations/src/catalog.rs
- App
- NotesContext.tsx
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
- desktop/src/learning.rs
- PROJECT_GUIDE.md
- components.json
- parse_draw_statement
- egui
- desktop/src/planner.rs
- canvas_render.rs
- assistant.rs
- Appearance
- circuit.rs
- Index.tsx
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
- QuestionKind
- Study, research, and continuity
- Interpreter
- syntax.rs
- desktop/src/intelligence.rs
- updates.rs
- .check
- CircuitDiagram
- CanvasStage.tsx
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
- .update_settings
- Tree
- CommitmentKind
- Usage examples
- Node
- local_ai.rs
- study_availability.rs
- IntelligenceUi
- .submit_form
- React to Rust parity audit
- desktop/src/glossary.rs
- .fail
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
- features.rs
- desktop/src/coach.rs
- Motion
- Ui
- Card
- Pen
- Notes Explorer
- .emit
- Tok
- widgets.rs
- Marker
- .read_note
- latex.rs
- LintRule
- tabs.rs
- PluginPreset
- domain/src/intelligence.rs
- study_review.rs
- tests/citations.rs
- Stmt
- Tok
- Stroke
- Citation
- .capacity_and_routine_view
- DragState
- PluginWeight
- FlowState masterplan: engineering notes, local AI, and exam coaching
- Contributing to FlowState
- ValidationOutcome
- project.rs
- layout.rs
- flowstate-desktop
- tag_chip
- local_day
- Bar
- Grade
- End dates, Activity, and connections
- .check
- Document
- Third-party notices
- .save_annotations
- StudyLink
- Showing
- friendly_day
- Backups and device sync

## God Nodes (most connected - your core abstractions)
1. `App` - 108 edges
2. `cn()` - 106 edges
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

## Communities (221 total, 17 thin omitted)

### Community 0 - "utils.ts"
Cohesion: 0.11
Nodes (18): AudioVisualizer(), parseCssHsl(), SourceType, VizMode, colors, tools, LatexTemplate, LatexTemplates (+10 more)

### Community 1 - "Notes.tsx"
Cohesion: 0.06
Nodes (58): vitest, vitest@^3.2.4, formatUpdated(), NoteRow, NoteRowProps, NotesList(), stripMarkdown(), TodoForm() (+50 more)

### Community 2 - "Input"
Cohesion: 0.10
Nodes (47): date-fns, lucide-react, CategoryManager(), CategoryManagerProps, ColorSwatches(), ContributionGrid(), DayData, ConnectionForm() (+39 more)

### Community 3 - "MarkdownEditor.tsx"
Cohesion: 0.07
Nodes (60): CodeBlock, CodeBlockProps, DBML_ALIASES, getIsDarkTheme(), InlineCode(), MERMAID_ALIASES, normalizeLanguage(), DbmlDiagram (+52 more)

### Community 4 - "TodoList.tsx"
Cohesion: 0.09
Nodes (33): motion, @testing-library/react, @testing-library/react@^16.0.0, TodoFormData, activityGradientColors, AnimatedTodo, AnimatedTodoProps, CategoryPill() (+25 more)

### Community 5 - "web/package.json"
Cohesion: 0.02
Nodes (123): clsx, cmdk, embla-carousel-react, @hookform/resolvers, input-otp, katex, next-themes, @radix-ui/react-accordion (+115 more)

### Community 6 - "devDependencies"
Cohesion: 0.06
Nodes (37): autoprefixer, concurrently, electron-builder, electron-is-dev, eslint, @eslint/js, eslint-plugin-react-hooks, eslint-plugin-react-refresh (+29 more)

### Community 7 - "Expr"
Cohesion: 0.06
Nodes (55): assignment(), check(), clean(), close(), compare(), Comparison, Different, Equal (+47 more)

### Community 8 - "main.cjs"
Cohesion: 0.06
Nodes (19): electron, electron-updater, addModuleLookupPaths(), { app, BrowserWindow, ipcMain, Menu, desktopCapturer }, { autoUpdater }, fs, localApiToken, path (+11 more)

### Community 9 - "index.js"
Cohesion: 0.09
Nodes (27): registerContinuity(), handler(), app, cors, db, DEADLINE_SOURCES, deadlineMaintenance, displayWikiTarget() (+19 more)

### Community 10 - "FeaturePlugin"
Cohesion: 0.10
Nodes (14): FeaturePlugin, AcademicLinter, AcademicPlanner, AiAssistant, .ALL, CadOpenScad, CodeRunner, DrawingCanvas (+6 more)

### Community 11 - "circuit_canvas.rs"
Cohesion: 0.11
Nodes (23): ActiveCircuit, CircuitOutcome, color_hex(), delete_selected(), dist(), dist_to_segment(), group_tools(), handle_canvas_shortcuts() (+15 more)

### Community 12 - "deadline-integrations.test.cjs"
Cohesion: 0.11
Nodes (18): localOnly(), createIntegrationService(), decrypt(), encrypt(), key(), crypto, fs, registerDeadlineIntegrations() (+10 more)

### Community 13 - "api.ts"
Cohesion: 0.14
Nodes (26): Clock(), deadlineDate(), DeadlinesContext, DeadlinesProvider(), formatDeadlineRange(), formatRelativeDue(), readStore(), useDeadlines() (+18 more)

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
Cohesion: 0.18
Nodes (12): mermaid, mermaid@^11.17.2, DbmlDiagramComponent(), DbmlField, DbmlRef, DbmlTable, hashString(), MermaidDiagramComponent() (+4 more)

### Community 19 - "study-continuity.test.cjs"
Cohesion: 0.23
Nodes (15): fail(), integer(), openDatabase(), sqlite3, textValue(), createStudyService(), planStudy(), { randomUUID } (+7 more)

### Community 20 - "circuitikz.rs"
Cohesion: 0.10
Nodes (26): CircuitTemplate, clamp_coord(), Cursor, DiagramKind, Circuitikz, Tikz, display_label(), extract_environment() (+18 more)

### Community 21 - "outline.rs"
Cohesion: 0.18
Nodes (8): App, current_heading(), dash_width(), Outline, OutlineAction, Jump, NewTab, Open

### Community 22 - "react"
Cohesion: 0.17
Nodes (25): react, Conflict, ContinuityPanel(), ContinuityStatus, Preview, CardDraft, RecallPanel(), StudySummary() (+17 more)

### Community 23 - "use-toast.ts"
Cohesion: 0.13
Nodes (24): Toast, ToastAction, ToastActionElement, ToastClose, ToastDescription, ToastProps, ToastTitle, toastVariants (+16 more)

### Community 24 - "domain/src/linter.rs"
Cohesion: 0.13
Nodes (21): CircuitTikZRule, col_to_byte(), FencedBlock, find_bracket_close(), find_citations(), find_invalid_circuitikz_tokens(), find_whole_word(), find_wikilinks() (+13 more)

### Community 25 - "release-check.mjs"
Cohesion: 0.12
Nodes (10): containsFuseHiddenFile(), outputDir, projectDir, removeTrashDir(), backendPackage, builderConfig, dbStatus, rootPackage (+2 more)

### Community 26 - "categories.integration.test.cjs"
Cohesion: 0.13
Nodes (12): { after, before, test }, assert, { createServer }, http, { mkdtempSync, rmSync }, path, request(), rootDir (+4 more)

### Community 27 - "mod.rs"
Cohesion: 0.08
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

### Community 34 - "App"
Cohesion: 0.04
Nodes (32): App, Background, Migration, Plugin, closing_with_an_unsaved_focus_timer_asks_and_saves_the_session_first(), every_native_page_draws_with_a_populated_workspace(), FRAME, HISTORY (+24 more)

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
Cohesion: 0.09
Nodes (27): Preferences, Connection, credential(), external_id(), fetch(), fetch_note_image(), GoogleAuth, AccessToken (+19 more)

### Community 39 - "desktop/src/annotations.rs"
Cohesion: 0.10
Nodes (20): Annotations, App, bounds(), draw(), Layer, make_mark(), new_mark(), points() (+12 more)

### Community 40 - "Personal Academic Operating System"
Cohesion: 0.04
Nodes (48): 10.1 Native technology stack (current implementation & optimization base), 10.2 Modular plugin architecture (Core vs Built-in Plugins), 10.3 Core domain entities, 10. Software architecture, 11. Development roadmap (audited against native `crates/`), 12. Competitive positioning, 13. Example daily product experience, 14. Final product vision (+40 more)

### Community 41 - "steps"
Cohesion: 0.05
Nodes (48): concurrency, cancel-in-progress, group, run, env, DOTNET_ROLL_FORWARD, FLOWSTATE_RELEASE_REPOSITORY, GH_TOKEN (+40 more)

### Community 42 - "App"
Cohesion: 0.09
Nodes (6): App, App, apply_inline_completion(), byte_index(), outline_inputs(), slash_spacing()

### Community 43 - "storage/src/continuity.rs"
Cohesion: 0.05
Nodes (15): Connections, SyncResult, CITATIONS, Envelope, MAX_SNAPSHOT_BYTES, NATIVE, REACT, CalendarSettings (+7 more)

### Community 44 - "duration"
Cohesion: 0.15
Nodes (10): svg(), svg_preserves_spaces_and_escapes_markup(), TEMPLATES, CATALOG_PAGE, DATASET, Diagram, load(), MAX_BYTES (+2 more)

### Community 45 - "Event"
Cohesion: 0.06
Nodes (34): Event, Annotations, AnnotationsSaved, Backlinks, CalendarSettingsLoaded, CalendarSettingsSaved, Changes, CommandFailed (+26 more)

### Community 46 - "Store"
Cohesion: 0.09
Nodes (4): validate_title(), PlanRequest, Store, study_availability()

### Community 47 - "reader.rs"
Cohesion: 0.07
Nodes (25): add_related_link(), block_search_opens_from_the_shortcut_and_escape_returns_to_the_note(), circuitikz_preview_opens_inline_canvas_only_on_double_click_and_syncs(), heading_key(), HIGHLIGHT_SETTING, InlineCompletion, Insert, Latex (+17 more)

### Community 48 - "compilerOptions"
Cohesion: 0.10
Nodes (20): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+12 more)

### Community 49 - "KnowledgeStage"
Cohesion: 0.12
Nodes (9): KnowledgeStage, .ALL, Captured, Mastered, Processing, Structured, Validated, ShareBundle (+1 more)

### Community 50 - "domain/src/canvas.rs"
Cohesion: 0.11
Nodes (21): Board, color(), hex(), InkSegment, Cubic, Line, Quad, legacy_import_preserves_source_and_render_order() (+13 more)

### Community 51 - "study_week.rs"
Cohesion: 0.27
Nodes (7): App, show_week(), week_bars(), WeeklyReview, WeekRequest, StudyDay, StudyWeek

### Community 52 - "keymap.rs"
Cohesion: 0.09
Nodes (28): Action, DeleteChar, Find, Insert, Move, Operate, Put, Redo (+20 more)

### Community 53 - "domain/src/lib.rs"
Cohesion: 0.13
Nodes (15): Change, Deadline, Drawing, DrawingSummary, FocusDay, Folder, GlossaryTerm, local_due_at() (+7 more)

### Community 54 - "crossref.rs"
Cohesion: 0.24
Nodes (12): Asset, check(), download(), ignores_electron_and_preview_versions_and_builds_trusted_asset_links(), PACKAGE_LIMIT, packages_must_match_their_checksum(), Published, Release (+4 more)

### Community 55 - "desktop/src/continuity.rs"
Cohesion: 0.17
Nodes (17): App, background_sync(), backup_dir(), backup_file(), Continuity, local_key(), Preview, preview() (+9 more)

### Community 57 - "domain/src/citations.rs"
Cohesion: 0.12
Nodes (7): BIBTEX_LINK_ESCAPE, citation_key(), DOI_ESCAPE, expanded_field(), key_character(), MAX_BIBLIOGRAPHY_BYTES, parse_bibtex()

### Community 58 - ".fail"
Cohesion: 0.08
Nodes (22): App, canvas_paste_edit_autosave_and_reopen_use_desktop_event_loop(), CanvasUi, empty_board(), key(), Loaded, Image, Import (+14 more)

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
Nodes (35): CircuitTool, Component, Delete, Node, Pan, Select, NodeKind, .ALL (+27 more)

### Community 64 - "graphics.rs"
Cohesion: 0.09
Nodes (31): board_png(), Cache, cache_key(), dbml_svg(), DiagramTheme, every_block_in_the_editor_tour_draws(), Kind, Circuit (+23 more)

### Community 65 - "backend/package.json"
Cohesion: 0.14
Nodes (17): dependencies, cors@^2.8.5, dotenv@^16.0.0, express@^5.2.1, sqlite3@^6.0.1, cors, dotenv, express (+9 more)

### Community 66 - "ai/src/lib.rs"
Cohesion: 0.08
Nodes (23): every_mode_keeps_the_safety_rules_and_circuits_name_the_fence(), is_local(), local_endpoint(), Mode, .ALL, Auto, Circuit, Math (+15 more)

### Community 67 - "storage/src/citations.rs"
Cohesion: 0.16
Nodes (10): BibliographyFormat, BibTeX, Ris, CitationImportReport, insert_reading(), readings(), SourceIndex, Store (+2 more)

### Community 68 - "Expr"
Cohesion: 0.14
Nodes (22): Expr, Assert, Binary, Bool, Call, Each, Echo, For (+14 more)

### Community 69 - "scripts"
Cohesion: 0.11
Nodes (18): scripts, build, build:dev, build:electron, build:electron:all, build:electron:linux, build:electron:mac, build:electron:win (+10 more)

### Community 70 - "integrations/src/catalog.rs"
Cohesion: 0.17
Nodes (9): Author, Issued, LIMIT, lookup_accepts_records_with_unknown_dates_and_null_fields(), lookup_maps_citation_fields_and_checks_the_requested_doi(), nullable(), parse_work(), Response (+1 more)

### Community 71 - "App"
Cohesion: 0.08
Nodes (13): back_and_forward_follow_the_pages_visited(), App, Dashboard, dashboard_column(), PlanningCard, Reminders, Tasks, ReminderAction (+5 more)

### Community 72 - "NotesContext.tsx"
Cohesion: 0.10
Nodes (35): AnnotationOverlay(), AnnotationOverlayProps, genId(), AnnotationBase, AnnotationCanvas, AnnotationDocument, AnnotationElement, AnnotationTool (+27 more)

### Community 73 - "desktop/src/handwriting.rs"
Cohesion: 0.12
Nodes (14): App, canvas_capture_crops_ink_and_rejects_a_fully_erased_page(), Engine, Local, Provider, Handwriting, Outcome, Prepared (+6 more)

### Community 74 - "record"
Cohesion: 0.07
Nodes (15): folder(), insert_folder(), Store, Store, record(), Store, initialize(), insert_task() (+7 more)

### Community 75 - "steps"
Cohesion: 0.07
Nodes (26): DOTNET_ROLL_FORWARD, jobs, native, os, name, runs-on, steps, strategy (+18 more)

### Community 76 - "vault.rs"
Cohesion: 0.13
Nodes (14): note(), related(), STOP, Suggestion, suggests_similar_unlinked_notes_with_a_reason(), words(), collect_markdown(), Entry (+6 more)

### Community 77 - "Form"
Cohesion: 0.11
Nodes (15): Form, Card, EditFolder, Folder, Glossary, MoveStudyBlock, Project, QuickTask (+7 more)

### Community 78 - "Icon"
Cohesion: 0.06
Nodes (34): Icon, Back, Calendar, Check, Clock, Close, Expand, File (+26 more)

### Community 79 - "study.rs"
Cohesion: 0.19
Nodes (10): next_action(), next_action_prioritizes_missed_work_and_respects_workspace(), NextAction, Block, Recall, plan(), plan_with_availability(), respects_other_course_workload() (+2 more)

### Community 80 - "github.rs"
Cohesion: 0.16
Nodes (8): CONTENT, LIMIT, Metadata, REACT_CONTENT, RemoteBackup, Repository, request(), response()

### Community 81 - "Snapshot"
Cohesion: 0.18
Nodes (7): cipher(), columns(), quoted(), read_tables(), replace_tables(), Snapshot, Store

### Community 82 - "Action"
Cohesion: 0.05
Nodes (47): Action, AiConnections, Assistant, Back, Block, Commands, Edit, EditorSettings (+39 more)

### Community 83 - "desktop/src/tasks.rs"
Cohesion: 0.22
Nodes (7): App, category_color(), pick_category(), quick_add_keeps_the_full_editor_draft_and_uses_the_current_category(), recurrence_options(), Tasks, Task

### Community 84 - "streams.rs"
Cohesion: 0.14
Nodes (10): compatible_stream_sends_only_explicit_context(), handwriting_sends_one_explicit_png_to_loopback(), hosted_vision_sends_the_image_as_a_data_url_only_when_chosen(), ollama_ndjson_and_anthropic_sse_are_supported(), server(), truncated_stream_is_not_reported_as_success(), BASE_URL, CHAT_SETTING (+2 more)

### Community 85 - "Store"
Cohesion: 0.06
Nodes (10): normalize_tags(), MAX_ENCRYPTED_BYTES, Row, card(), CARD_COLUMNS, note(), NOTE_COLUMNS, note_search_terms() (+2 more)

### Community 86 - "study_sources.rs"
Cohesion: 0.21
Nodes (9): App, CitationLookup, matches_query(), reading_note(), SourceAction, CopyBibTeX, Edit, Remove (+1 more)

### Community 87 - "plugins/src/lib.rs"
Cohesion: 0.12
Nodes (12): compile_resources(), escape_rc_path(), find_rc_exe(), main(), parse_version(), denies_host_imports(), fuel_stops_infinite_plugins(), Manifest (+4 more)

### Community 88 - "GraphView.tsx"
Cohesion: 0.20
Nodes (17): buildGraph(), displayTitle(), extractLinks(), Folder, getFolderId(), getNoteId(), getRadius(), GraphLink (+9 more)

### Community 89 - "explorer.rs"
Cohesion: 0.13
Nodes (14): ACTION, COMPACT_WIDTH, DraggedNote, Entry, Folder, FIELD_PADDING, INDENT, MAX_VISIBLE_INDENT (+6 more)

### Community 90 - "Button"
Cohesion: 0.04
Nodes (63): sonner, App(), Canvas, FocusShowcase, GraphShowcase, Help, Notes, NotesShowcase (+55 more)

### Community 91 - "main.rs"
Cohesion: 0.14
Nodes (14): Action, Backup, Check, Import, Lint, Migrate, Plugin, Share (+6 more)

### Community 92 - "Native Rust development build"
Cohesion: 0.12
Nodes (17): Available in the native build, Connections, Drawing canvas, Encrypted workspace recovery, Fixed commitments, adaptive routine & knowledge debt, Keyboard and appearance, Migrate safely, Native packages and updates (+9 more)

### Community 93 - "desktop/src/learning.rs"
Cohesion: 0.12
Nodes (14): deadline_changed(), Learning, linked_deadline(), move_request(), FocusSession, MoveStudyBlock, Project, StudyItem (+6 more)

### Community 94 - "PROJECT_GUIDE.md"
Cohesion: 0.11
Nodes (16): Suggested research and education roadmap, Browser development, Build, test, and contribute, Configuration and data location, Connect your calendars, Get started, Install the desktop app, Keyboard shortcuts (+8 more)

### Community 95 - "components.json"
Cohesion: 0.12
Nodes (16): aliases, components, hooks, lib, ui, utils, rsc, $schema (+8 more)

### Community 96 - "parse_draw_statement"
Cohesion: 0.29
Nodes (9): CircuitNode, clamp_point(), Cursor<'a>, parse_coordinate_statement(), parse_draw_statement(), parse_node_kind_and_meta(), parse_node_statement(), split_statements() (+1 more)

### Community 97 - "egui"
Cohesion: 0.13
Nodes (12): accent(), apply(), card(), DANGER, display(), IMPORTANT, install_fonts(), stage_color() (+4 more)

### Community 98 - "desktop/src/planner.rs"
Cohesion: 0.10
Nodes (8): category_color(), WEEKDAY_NAMES, RoutineCategory, ActiveRecall, Conceptual, DebtRecovery, MockExam, ProblemSolving

### Community 99 - "canvas_render.rs"
Cohesion: 0.22
Nodes (14): color_image(), decode_image(), decode_image_bytes(), embedded_images_preserve_alpha_and_reject_external_or_oversized_input(), eraser_removes_alpha_instead_of_painting_background(), import_image(), local_import_normalizes_to_portable_png(), MAX_BYTES (+6 more)

### Community 100 - "assistant.rs"
Cohesion: 0.10
Nodes (11): App, Assistant, Message, Event, Finished, PRACTICE_EXAM, Scope, None (+3 more)

### Community 101 - "Appearance"
Cohesion: 0.17
Nodes (7): App, Appearance, ThemeSource, .CHOICES, Omarchy, System, Workspace

### Community 102 - "circuit.rs"
Cohesion: 0.07
Nodes (32): bare_environments_are_fenced_but_fenced_ones_are_left_alone(), build(), every_template_draws_cleanly(), fence_environments(), fence_environments_with_map(), FONT, hex(), INK (+24 more)

### Community 103 - "Index.tsx"
Cohesion: 0.07
Nodes (53): class-variance-authority, ActiveTimerIndicator(), ActiveTimerIndicatorProps, CanvasStage(), CanvasToolbar(), useCanvasState(), KeyboardShortcutsButton(), ThemeSwatch() (+45 more)

### Community 104 - "GlossaryText.tsx"
Cohesion: 0.27
Nodes (14): buildTermRegex(), escapeRegex(), GlossaryText(), glossifyChildren(), parse(), Piece, splitPlain(), TermChip() (+6 more)

### Community 105 - ".explorer_tree"
Cohesion: 0.25
Nodes (14): Action, CopyLink, DeleteNote, EditFolder, MoveNote, NewFolder, NewNote, Open (+6 more)

### Community 106 - "README.md"
Cohesion: 0.24
Nodes (4): Download, Legacy web/Electron app, License, Native app (primary)

### Community 107 - "Operation"
Cohesion: 0.20
Nodes (10): Operation, Annotation, CalendarSettings, DeleteNote, Draft, Drawing, Note, OpenDrawing (+2 more)

### Community 108 - "Paper"
Cohesion: 0.20
Nodes (6): Paper, .ALL, Dots, Grid, Lined, Plain

### Community 109 - "math.rs"
Cohesion: 0.12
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
Cohesion: 0.27
Nodes (11): BibliographyImport, compact(), doi_url(), http_url(), metadata_parsing_reports_incomplete_records_and_normalizes_identifiers(), normalize_doi(), parse_bibliography(), parse_ris() (+3 more)

### Community 115 - "completion.rs"
Cohesion: 0.12
Nodes (18): active_fence_language(), CIRCUIT_TO_PARTS, CompletionKind, Ai, Circuitikz, Citation, Glossary, Latex (+10 more)

### Community 116 - "ref_path"
Cohesion: 0.25
Nodes (5): vite, @vitejs/plugin-react-swc, vite@^8.2.0, @vitejs/plugin-react-swc@^4.3.3, chunkGroups

### Community 117 - ".problems_panel"
Cohesion: 0.16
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
Cohesion: 0.12
Nodes (26): date(), day(), exam_plans_protect_revision_and_warn_when_behind(), ExamPlan, ExamRequest, free_days(), HISTORY_DAYS, is_exam() (+18 more)

### Community 122 - "LinterCategory"
Cohesion: 0.14
Nodes (11): LinterCategory, Accessibility, .ALL, CircuitTikZ, Code, Knowledge, LaTeX, Markdown (+3 more)

### Community 123 - "Vim"
Cohesion: 0.16
Nodes (5): Edit, Edit<'a>, Input, Find, Vim

### Community 124 - "QuestionKind"
Cohesion: 0.29
Nodes (5): QuestionKind, MultipleChoice, Numeric, Proof, ShortAnswer

### Community 125 - "Study, research, and continuity"
Cohesion: 0.29
Nodes (7): Active recall, Backups and restore drills, Calendar continuity, GitHub setup, Study, research, and continuity, Validation, Workspaces

### Community 126 - "Interpreter"
Cohesion: 0.19
Nodes (13): binary(), Interpreter, point(), Value, Bool, Class, Drawing, Element (+5 more)

### Community 127 - "syntax.rs"
Cohesion: 0.17
Nodes (5): cache_key(), Cached, highlight(), job(), rust_code_retains_text_and_gets_distinct_colors()

### Community 128 - "desktop/src/intelligence.rs"
Cohesion: 0.09
Nodes (13): concept_title(), QuestionKindDraft, .ALL, MultipleChoice, Numeric, Proof, ShortAnswer, status_color() (+5 more)

### Community 129 - "updates.rs"
Cohesion: 0.11
Nodes (22): an_update_replaces_the_program_file_in_one_step(), CheckResult, CREDIT, EXECUTABLE, executable(), Install, install_release(), INTERVAL (+14 more)

### Community 130 - ".check"
Cohesion: 0.18
Nodes (7): check_latex_braces(), check_latex_environments(), check_left_right(), check_tikz_delimiters(), find_missing_tikz_semicolons(), LaTeXRule, TikZRule

### Community 131 - "CircuitDiagram"
Cohesion: 0.14
Nodes (5): CircuitDiagram, parses_chained_circuitikz_and_round_trips_cleanly(), parses_orthogonal_corners_and_all_templates_produce_valid_svg(), parses_xor_logic_gate_with_named_pins_and_document_wrapper(), preserves_unsupported_tikz_lines_without_data_loss()

### Community 132 - "CanvasStage.tsx"
Cohesion: 0.17
Nodes (17): konva, react-konva, konva@^10.2.0, react-konva@^18.2.14, CanvasStageProps, LoadedImage, CanvasToolbarProps, CanvasNode (+9 more)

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
Nodes (23): Affine, .IDENTITY, convex(), hull(), minkowski(), primitive_distances_are_exact(), Shape, Box (+15 more)

### Community 143 - "motion.rs"
Cohesion: 0.18
Nodes (23): following_line(), Kind, kind(), Punctuation, Space, Word, last_on_line(), line_end() (+15 more)

### Community 144 - "appearance.rs"
Cohesion: 0.21
Nodes (12): DesktopAppearance, DesktopColors, omarchy_palette(), OmarchyColors, parse_palette(), ProbeRequest, read_omarchy(), read_system_theme() (+4 more)

### Community 145 - "Windows releases and auto-updates"
Cohesion: 0.25
Nodes (7): Automated release flow, Build types, Manual fallback, Signing, Troubleshooting, Verify the real updater path, Windows releases and auto-updates

### Community 146 - ".call"
Cohesion: 0.20
Nodes (12): Arg, Call, call_objects(), Children, Function, Interpreter, intersection(), Module (+4 more)

### Community 147 - "Features"
Cohesion: 0.29
Nodes (7): Active recall and glossary, Connected Markdown notes, Course and research workspaces, Features, Focus, tasks, and Activity, Local storage and continuity, Visual canvas

### Community 149 - "Tree"
Cohesion: 0.23
Nodes (5): collapsed_and_filtered_subtrees_keep_the_correct_branches(), Note, malformed_imported_parents_never_hide_folders_or_notes(), NoteMeta, Tree

### Community 150 - "CommitmentKind"
Cohesion: 0.17
Nodes (10): PlannerUi, CommitmentKind, .ALL, Commute, Exercise, Meals, Personal, University (+2 more)

### Community 151 - "Usage examples"
Cohesion: 0.33
Nodes (6): 1. Prepare for an exam without last-minute cramming, 2. Build connected lecture notes, 3. Turn a definition into a review habit, 4. Organize a research reading project, 5. Move to another device safely, Usage examples

### Community 152 - "Node"
Cohesion: 0.07
Nodes (31): Gate, And, Buffer, Nand, Nor, Not, Or, Xnor (+23 more)

### Community 153 - "local_ai.rs"
Cohesion: 0.20
Nodes (8): LocalAi, pull_progress(), setup_card(), Status, Checking, Missing, Ready, Unknown

### Community 154 - "study_availability.rs"
Cohesion: 0.21
Nodes (5): App, AvailabilityDraft, AvailabilityEditor, date_overrides(), overbooked_dates()

### Community 155 - "IntelligenceUi"
Cohesion: 0.09
Nodes (20): IntelligenceUi, MistakeFilter, All, Category, Due, Unresolved, StudySubTab, ConceptMastery (+12 more)

### Community 157 - "React to Rust parity audit"
Cohesion: 0.33
Nodes (6): Notes and drawing, Notion-style workflows, Planning and dashboard, React to Rust parity audit, Study and continuity, Verification

### Community 158 - "desktop/src/glossary.rs"
Cohesion: 0.31
Nodes (3): definitions_match_words_and_choose_longer_phrases(), GlossaryIndex, GlossaryUi

### Community 159 - ".fail"
Cohesion: 0.14
Nodes (4): App, App, pick_workspace(), App

### Community 160 - "workspace.rs"
Cohesion: 0.04
Nodes (13): backlinks_follow_real_wiki_links_and_exclude_trash_and_code(), counts(), migrate_copy(), MigrationReport, PASSPHRASE, REACT_BACKUP, migrated_iso_tasks_keep_categories_and_recurrence_on_edit_and_completion(), backup_is_independent_and_export_refuses_overwrite() (+5 more)

### Community 161 - "repository"
Cohesion: 0.67
Nodes (3): repository, type, url

### Community 162 - "export.rs"
Cohesion: 0.19
Nodes (10): engine(), ENGINES, escape(), latex(), listing_language(), markdown_becomes_a_latex_article(), on_path(), pdf() (+2 more)

### Community 163 - "vim.rs"
Cohesion: 0.10
Nodes (16): character_search_respects_lines_operators_repeats_and_literal_counts(), editor_input(), editor_settings_validate_and_save_custom_keys_across_restarts(), linewise_put_preserves_final_newline_and_word_objects_accept_counts(), Mode, Insert, Normal, Visual (+8 more)

### Community 164 - "Value"
Cohesion: 0.17
Nodes (14): Args, binary(), multiply(), negate(), radius(), Value, Bool, Func (+6 more)

### Community 165 - ".path"
Cohesion: 0.17
Nodes (10): annotation(), Builder, color(), Lexer, Named, NodeSpec, number(), options() (+2 more)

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
Cohesion: 0.13
Nodes (18): a_plate_with_a_hole_meshes_to_the_right_volume(), Aabb, build(), capped_cone(), directions(), dot2(), FAR, Grid (+10 more)

### Community 170 - "Element"
Cohesion: 0.18
Nodes (17): add(), coordinate(), Element, Form, Bipole, Current, form(), Device (+9 more)

### Community 171 - "scad.rs"
Cohesion: 0.16
Nodes (21): a_parametric_plate_has_the_right_volume(), assignment(), compare(), errors_name_the_line_and_notes_list_what_is_skipped(), evaluate(), facets(), lookup(), MAX_DEPTH (+13 more)

### Community 172 - "P"
Cohesion: 0.19
Nodes (18): add(), extent(), Frame, identity(), length(), lerp(), mul(), P (+10 more)

### Community 173 - "ai/src/handwriting.rs"
Cohesion: 0.16
Nodes (17): BASE, CIRCUIT, is_loopback(), known_vision(), local_base(), local_models(), LocalModel, MATH (+9 more)

### Community 176 - "features.rs"
Cohesion: 0.07
Nodes (23): App, CATEGORIES, Category, Destination, Example, Glossary, Handwriting, Settings (+15 more)

### Community 177 - "desktop/src/coach.rs"
Cohesion: 0.16
Nodes (11): Advice, App, Coach, COACH_PROMPT, hour_label(), learn_title(), revise_title(), summary() (+3 more)

### Community 178 - "Motion"
Cohesion: 0.10
Nodes (18): Motion, BackBigWord, BackWord, BigWord, Down, EndBigWord, EndWord, FirstLine (+10 more)

### Community 179 - "Ui"
Cohesion: 0.16
Nodes (18): Protocol, Anthropic, Ollama, OpenAiCompatible, App, badge(), divider(), FONT_SETTING (+10 more)

### Community 180 - "Card"
Cohesion: 0.24
Nodes (8): App, card(), Exam, exams_draw_the_weakest_cards_first(), mastery(), QUESTIONS, weakest(), Card

### Community 181 - "Pen"
Cohesion: 0.29
Nodes (10): diode(), draw_gate(), draw_node(), draw_symbol(), Fill, Ink, None, Paper (+2 more)

### Community 182 - "Notes Explorer"
Cohesion: 0.11
Nodes (19): Built-in Linter & Problems Panel, CAD models (OpenSCAD), Circuits, Geometry & Network diagrams (CircuiTikZ / TikZ), Code cells, plots and export, Edit and live preview, Editor tour, Equations, Exam coach (+11 more)

### Community 183 - ".emit"
Cohesion: 0.18
Nodes (7): check_code_brackets(), CodeRule, LintContext<'a>, Severity, Error, Suggestion, Warning

### Community 184 - "Tok"
Cohesion: 0.31
Nodes (10): lex(), Line, split(), Tok, Format, Name, Num, Op (+2 more)

### Community 185 - "widgets.rs"
Cohesion: 0.16
Nodes (21): Rect, callout(), check(), chip(), chip_width(), confirm_delete(), danger_button(), dashed_rect() (+13 more)

### Community 186 - "Marker"
Cohesion: 0.40
Nodes (4): Marker, Bullet, Number, Task

### Community 188 - "latex.rs"
Cohesion: 0.18
Nodes (9): at(), math_at(), placeholder(), placeholders_select_the_first_short_argument(), Span, spans(), t(), Template (+1 more)

### Community 189 - "LintRule"
Cohesion: 0.20
Nodes (9): AccessibilityRule, clean_well_formed_note_produces_zero_errors_or_warnings(), disabled_categories_and_line_col_offset_work_with_unicode(), empty_sets(), find_markdown_links(), lifecycle_linter_warns_when_validated_note_has_todos(), LintEngine, LintRule (+1 more)

### Community 190 - "tabs.rs"
Cohesion: 0.21
Nodes (10): MAX_TABS, SESSION_SETTING, sessions_restore_tabs_and_the_active_note(), tab(), TabAction, Beside, Close, CloseOthers (+2 more)

### Community 191 - "PluginPreset"
Cohesion: 0.25
Nodes (6): PluginPreset, .ALL, Engineering, Full, Minimal, ResearchStudy

### Community 192 - "domain/src/intelligence.rs"
Cohesion: 0.15
Nodes (12): AttemptInput, Concept, feedback_loop_updates_mastery_logs_mistakes_and_diagnoses_prerequisites(), LEARNING_INTELLIGENCE_KEY, LearningIntelligenceStore, normalize_text(), parse_numeric_input(), PrerequisiteEdge (+4 more)

### Community 193 - "study_review.rs"
Cohesion: 0.21
Nodes (5): moving_a_block_checks_shared_capacity_current_deadline_and_stale_edits(), persisted_availability_controls_both_planning_and_moves(), Store, study_store(), weekly_stats_keep_course_focus_and_recall_separate()

### Community 194 - "tests/citations.rs"
Cohesion: 0.38
Nodes (3): add_workspace(), citation_snapshots_restore_relationships_and_open_earlier_native_snapshots(), import_deduplicates_dois_without_discarding_distinct_works_or_overwriting_files()

### Community 195 - "Stmt"
Cohesion: 0.36
Nodes (8): parse(), Stmt, Assign, Call, Function, If, Include, Module

### Community 196 - "Tok"
Cohesion: 0.24
Nodes (9): describe(), lex(), Tok, End, Ident, Num, Str, Sym (+1 more)

### Community 197 - "Stroke"
Cohesion: 0.13
Nodes (13): arrow(), Keymap, Match, Action, None, Prefix, Preferences, remaps_sequences_and_rejects_conflicts() (+5 more)

### Community 198 - "Citation"
Cohesion: 0.25
Nodes (7): field(), bibliography_round_trip_keeps_citation_metadata_and_multiline_titles(), bibtex_entry(), Citation, large_collaborations_have_compact_references_and_complete_exports(), ris_entry(), Reading

### Community 200 - "DragState"
Cohesion: 0.22
Nodes (9): DragState, MoveComponent, MoveEndpoint, MoveNode, Pan, PlaceComponent, Endpoint, From (+1 more)

### Community 201 - "PluginWeight"
Cohesion: 0.33
Nodes (4): PluginWeight, Heavy, Light, Medium

### Community 202 - "FlowState masterplan: engineering notes, local AI, and exam coaching"
Cohesion: 0.22
Nodes (9): FlowState masterplan: engineering notes, local AI, and exam coaching, Phase 1: Circuits (CircuiTikZ). Done, Phase 2: Local AI by default, handwriting to Markdown, LaTeX and circuits. Done, Phase 3: Engineering diagrams. Done, Phase 4: Parametric CAD in Markdown. Done, Phase 5: Exam coach (local AI study planner). Done, Phase 6: Later, Principles (+1 more)

### Community 203 - "Contributing to FlowState"
Cohesion: 0.25
Nodes (8): Contributing to FlowState, Licence of contributions, Making a change, Native app (Rust), Privacy and safety, Reporting a problem, Third-party code, Web and Electron app

### Community 204 - "ValidationOutcome"
Cohesion: 0.40
Nodes (4): ValidationOutcome, Correct, Incorrect, Partial

### Community 205 - "project.rs"
Cohesion: 0.29
Nodes (5): CALCULATIONS, MANUFACTURING, MATERIALS, REQUIREMENTS, SPECIFICATIONS

### Community 206 - "layout.rs"
Cohesion: 0.11
Nodes (11): App, cursor(), live_preview_renders_the_current_keystroke_and_preserves_undo_across_resizes(), LivePreview, MIN_PANE, preview_follows_relative_scroll_only_while_linked_and_resets_on_navigation(), split_choice_survives_restart_and_explorer_reopens_in_both_layouts(), sync_scroll_aligns_blocks_accurately_across_uneven_content_heights() (+3 more)

### Community 207 - "flowstate-desktop"
Cohesion: 0.48
Nodes (7): flowstate-ai, flowstate-application, flowstate-desktop, flowstate-domain, flowstate-integrations, flowstate-plugins, flowstate-storage

### Community 208 - "tag_chip"
Cohesion: 0.50
Nodes (4): TagClick, Clicked, None, Remove

### Community 210 - "Bar"
Cohesion: 0.40
Nodes (5): Bar, Plain, Schottky, Tunnel, Zener

### Community 211 - "Grade"
Cohesion: 0.40
Nodes (5): Grade, Again, Easy, Good, Hard

### Community 212 - "End dates, Activity, and connections"
Cohesion: 0.40
Nodes (5): Backend endpoints, Canvas LMS, End dates, Activity, and connections, Google Calendar, Sync and storage

### Community 213 - ".check"
Cohesion: 0.40
Nodes (4): is_table_row(), is_table_separator(), MarkdownRule, table_cell_count()

### Community 215 - "Third-party notices"
Cohesion: 0.40
Nodes (4): npm packages in the local backend (124), npm packages in the web and Electron app (567), Rust crates in the native app (582), Third-party notices

### Community 217 - "StudyLink"
Cohesion: 0.50
Nodes (4): StudyLink, Deadline, Note, Session

### Community 220 - "Backups and device sync"
Cohesion: 0.50
Nodes (4): Automatic and manual local backups, Backups and device sync, Private GitHub sync, What is protected and what is included

## Knowledge Gaps
- **726 isolated node(s):** `flowstate-ai`, `Auto`, `Text`, `Math`, `Circuit` (+721 more)
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 1940 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **17 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `App` to `desktop/src/intelligence.rs`, `updates.rs`, `application/src/lib.rs`, `appearance.rs`, `Audio`, `outline.rs`, `CommitmentKind`, `local_ai.rs`, `study_availability.rs`, `IntelligenceUi`, `desktop/src/glossary.rs`, `.fail`, `workspace.rs`, `desktop/src/linter.rs`, `desktop/src/annotations.rs`, `blocks.rs`, `App`, `storage/src/continuity.rs`, `reader.rs`, `features.rs`, `desktop/src/coach.rs`, `Ui`, `Card`, `keymap.rs`, `study_week.rs`, `desktop/src/continuity.rs`, `.fail`, `graph.rs`, `Explorer`, `tabs.rs`, `Stroke`, `App`, `desktop/src/handwriting.rs`, `layout.rs`, `Action`, `desktop/src/tasks.rs`, `study_sources.rs`, `explorer.rs`, `desktop/src/learning.rs`, `desktop/src/planner.rs`, `assistant.rs`, `Appearance`, `.problems_panel`?**
  _High betweenness centrality (0.073) - this node is a cross-community bridge._
- **Are the 28 inferred relationships involving `App` (e.g. with `Annotations` and `Appearance`) actually correct?**
  _`App` has 28 INFERRED edges - model-reasoned connections that need verification._
- **What connects `flowstate-ai`, `Auto`, `Text` to the rest of the system?**
  _726 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `utils.ts` be split into smaller, more focused modules?**
  _Cohesion score 0.10984848484848485 - nodes in this community are weakly interconnected._
- **Why does `Command` connect `Command` to `storage/src/continuity.rs`, `Operation`, `Event`, `application/src/lib.rs`, `Form`?**
  _High betweenness centrality (0.031) - this node is a cross-community bridge._
- **Should `Notes.tsx` be split into smaller, more focused modules?**
  _Cohesion score 0.06416275430359937 - nodes in this community are weakly interconnected._
- **Why does `Worker` connect `application/src/lib.rs` to `Command`, `App`, `Event`?**
  _High betweenness centrality (0.018) - this node is a cross-community bridge._