# Graph Report - focus-flow-dashboard  (2026-12-06)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 1124 nodes · 2814 edges · 66 communities (36 shown, 30 thin omitted)
- Extraction: 99% EXTRACTED · 1% INFERRED · 0% AMBIGUOUS · INFERRED: 34 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `73c42460`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Community 0
- Community 1
- Community 2
- Community 3
- Community 4
- Community 5
- Community 6
- Community 7
- Community 8
- Community 9
- Community 10
- Community 11
- Community 12
- Community 13
- Community 14
- Community 15
- Community 16
- Community 17
- Community 18
- Community 19
- Community 20
- Community 21
- Community 22
- Community 23
- Community 24
- Community 25
- Community 26
- Community 27
- Community 28
- Community 29
- Community 30
- Community 31
- Community 32
- Community 33
- Community 34
- Community 35
- Community 36
- Community 37
- Community 38
- Community 39
- Community 40
- Community 41
- Community 42
- Community 43
- Community 44
- Community 45
- Community 46
- Community 47
- Community 48
- Community 49
- Community 50
- Community 51
- Community 52
- Community 53
- Community 54
- Community 55
- Community 56
- Community 57
- Community 58
- Community 59
- Community 60
- Community 61
- Community 62
- Community 63

## God Nodes (most connected - your core abstractions)
1. `cn()` - 106 edges
2. `Button` - 76 edges
3. `react` - 75 edges
4. `lucide-react` - 43 edges
5. `MarkdownEditor()` - 34 edges
6. `NotesContent()` - 30 edges
7. `Input` - 29 edges
8. `DialogContent` - 27 edges
9. `DialogTitle` - 26 edges
10. `DialogHeader()` - 24 edges

## Surprising Connections (you probably didn't know these)
- `ToastAction` --calls--> `cn()`  [EXTRACTED]
  src/components/ui/toast.tsx → src/lib/utils.ts
- `githubRequest()` --calls--> `fail()`  [EXTRACTED]
  backend/continuity.cjs → backend/db-utils.cjs
- `dotenv@^16.0.0` --declares--> `dotenv`  [EXTRACTED]
  backend/package.json → package.json
- `sqlite3@^6.0.1` --declares--> `sqlite3`  [EXTRACTED]
  backend/package.json → package.json
- `ApiIndexedReferences` --references--> `LinkableNote`  [EXTRACTED]
  src/components/MarkdownEditor.tsx → src/lib/note-links.ts

## Import Cycles
- None detected.

## Communities (66 total, 30 thin omitted)

### Community 0 - "Community 0"
Cohesion: 0.07
Nodes (82): react, CategoryManager(), CategoryManagerProps, ColorSwatches(), Conflict, ContinuityPanel(), ContinuityStatus, Preview (+74 more)

### Community 1 - "Community 1"
Cohesion: 0.05
Nodes (80): AnnotationDocument, formatUpdated(), NoteRow, NoteRowProps, NotesList(), stripMarkdown(), AlertDialogAction, AlertDialogCancel (+72 more)

### Community 2 - "Community 2"
Cohesion: 0.06
Nodes (66): vitest@^3.2.4, vitest, AudioVisualizer(), parseCssHsl(), SourceType, VizMode, InlineCode(), LatexTemplate (+58 more)

### Community 3 - "Community 3"
Cohesion: 0.06
Nodes (52): sonner@^1.7.4, sonner, Clock(), ActiveNoteSession(), Stats(), Timer(), TimerDigit(), AnimatedDigit() (+44 more)

### Community 4 - "Community 4"
Cohesion: 0.07
Nodes (45): motion, buildTermRegex(), escapeRegex(), GlossaryText(), glossifyChildren(), parse(), Piece, splitPlain() (+37 more)

### Community 5 - "Community 5"
Cohesion: 0.05
Nodes (41): dependencies, class-variance-authority@^0.7.1, cmdk@^1.1.1, cors@^2.8.5, @hookform/resolvers@^3.10.0, input-otp@^1.4.2, katex@^0.16.28, lucide-react@^0.462.0 (+33 more)

### Community 6 - "Community 6"
Cohesion: 0.06
Nodes (39): devDependencies, autoprefixer@^10.4.21, concurrently@^9.1.0, electron-builder@^26.15.3, electron-is-dev@^3.0.1, eslint@^9.32.0, @eslint/js@^9.32.0, eslint-plugin-react-hooks@^5.2.0 (+31 more)

### Community 7 - "Community 7"
Cohesion: 0.10
Nodes (28): konva@^10.2.0, @radix-ui/react-tooltip@^1.2.7, konva, @radix-ui/react-tooltip, ActiveTimerIndicator(), ActiveTimerIndicatorProps, CanvasStage(), CanvasStageProps (+20 more)

### Community 8 - "Community 8"
Cohesion: 0.06
Nodes (19): addModuleLookupPaths(), { app, BrowserWindow, ipcMain, Menu, desktopCapturer }, { autoUpdater }, fs, localApiToken, path, { randomBytes }, { spawn } (+11 more)

### Community 9 - "Community 9"
Cohesion: 0.10
Nodes (24): app, cors, db, DEADLINE_SOURCES, deadlineMaintenance, displayWikiTarget(), escapeRegExp(), excerptAround() (+16 more)

### Community 10 - "Community 10"
Cohesion: 0.07
Nodes (29): author, name, express@^5.2.1, @radix-ui/react-alert-dialog@^1.1.14, @radix-ui/react-label@^2.1.7, @radix-ui/react-scroll-area@^1.2.9, @radix-ui/react-select@^2.2.5, @radix-ui/react-toast@^1.2.14 (+21 more)

### Community 11 - "Community 11"
Cohesion: 0.12
Nodes (25): class-variance-authority, Toast, ToastAction, ToastActionElement, ToastClose, ToastDescription, ToastProps, ToastTitle (+17 more)

### Community 12 - "Community 12"
Cohesion: 0.11
Nodes (19): registerContinuity(), localOnly(), createIntegrationService(), decrypt(), encrypt(), key(), crypto, fs (+11 more)

### Community 13 - "Community 13"
Cohesion: 0.18
Nodes (19): lucide-react, Badge(), BadgeProps, badgeVariants, FocusShowcase(), levelClasses, GraphShowcase(), NotesShowcase() (+11 more)

### Community 14 - "Community 14"
Cohesion: 0.08
Nodes (24): concurrency, cancel-in-progress, group, GH_TOKEN, WIN_CSC_KEY_PASSWORD, WIN_CSC_LINK, jobs, release-windows (+16 more)

### Community 15 - "Community 15"
Cohesion: 0.11
Nodes (15): createContinuityService(), crypto, express, fs, githubRequest(), path, { promisify }, scrypt (+7 more)

### Community 16 - "Community 16"
Cohesion: 0.15
Nodes (21): browserLocation(), BrowserRouter(), hashLocation(), HashRouter(), LocationState, MemoryRouter(), MemoryRouterProps, parsePath() (+13 more)

### Community 17 - "Community 17"
Cohesion: 0.13
Nodes (18): CodeBlock, CodeBlockProps, DBML_ALIASES, getIsDarkTheme(), MERMAID_ALIASES, normalizeLanguage(), DbmlDiagram, DbmlDiagramComponent() (+10 more)

### Community 18 - "Community 18"
Cohesion: 0.16
Nodes (17): App(), Canvas, FocusShowcase, GraphShowcase, Help, Notes, NotesShowcase, queryClient (+9 more)

### Community 19 - "Community 19"
Cohesion: 0.21
Nodes (17): fail(), handler(), integer(), openDatabase(), sqlite3, textValue(), createStudyService(), planStudy() (+9 more)

### Community 20 - "Community 20"
Cohesion: 0.10
Nodes (20): compilerOptions, allowImportingTsExtensions, isolatedModules, jsx, lib, module, moduleDetection, moduleResolution (+12 more)

### Community 21 - "Community 21"
Cohesion: 0.12
Nodes (19): dependencies, cors@^2.8.5, dotenv@^16.0.0, express@^5.2.1, sqlite3@^6.0.1, cors, express, main (+11 more)

### Community 22 - "Community 22"
Cohesion: 0.11
Nodes (18): scripts, build, build:dev, build:electron, build:electron:all, build:electron:linux, build:electron:mac, build:electron:win (+10 more)

### Community 23 - "Community 23"
Cohesion: 0.20
Nodes (17): buildGraph(), displayTitle(), extractLinks(), Folder, getFolderId(), getNoteId(), getRadius(), GraphLink (+9 more)

### Community 24 - "Community 24"
Cohesion: 0.12
Nodes (16): aliases, components, hooks, lib, ui, utils, rsc, $schema (+8 more)

### Community 25 - "Community 25"
Cohesion: 0.12
Nodes (10): containsFuseHiddenFile(), outputDir, projectDir, removeTrashDir(), backendPackage, builderConfig, dbStatus, rootPackage (+2 more)

### Community 26 - "Community 26"
Cohesion: 0.13
Nodes (12): { after, before, test }, assert, { createServer }, http, { mkdtempSync, rmSync }, path, request(), rootDir (+4 more)

### Community 27 - "Community 27"
Cohesion: 0.20
Nodes (13): ThemeSwatch(), ThemeToggle(), ThemeContext, ThemeContextType, themeLabels, ThemeName, themes, themeSwatches (+5 more)

### Community 28 - "Community 28"
Cohesion: 0.12
Nodes (15): compilerOptions, allowImportingTsExtensions, isolatedModules, lib, module, moduleDetection, moduleResolution, noEmit (+7 more)

### Community 29 - "Community 29"
Cohesion: 0.31
Nodes (12): AnnotationOverlay(), AnnotationOverlayProps, genId(), AnnotationBase, AnnotationCanvas, AnnotationElement, AnnotationTool, CircleAnnotation (+4 more)

### Community 30 - "Community 30"
Cohesion: 0.19
Nodes (8): crypto, dns, externalId(), fetchDeadlines(), https, isoDate(), net, safeURL()

### Community 31 - "Community 31"
Cohesion: 0.18
Nodes (10): compilerOptions, allowJs, noImplicitAny, noUnusedLocals, noUnusedParameters, paths, skipLibCheck, strictNullChecks (+2 more)

### Community 32 - "Community 32"
Cohesion: 0.25
Nodes (3): @testing-library/jest-dom@^6.6.0, @testing-library/jest-dom, IntersectionObserverMock

### Community 33 - "Community 33"
Cohesion: 0.25
Nodes (3): ErrorBoundary, Props, State

### Community 34 - "Community 34"
Cohesion: 0.40
Nodes (3): { contextBridge, ipcRenderer }, electron@^44.2.0, electron

### Community 35 - "Community 35"
Cohesion: 0.40
Nodes (4): tailwindcss-animate@^1.0.7, tailwindcss@^3.4.17, tailwindcss, tailwindcss-animate

## Knowledge Gaps
- **30 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `react` connect `Community 0` to `Community 33`, `Community 2`, `Community 3`, `Community 4`, `Community 5`, `Community 1`, `Community 7`, `Community 10`, `Community 11`, `Community 13`, `Community 16`, `Community 17`, `Community 18`, `Community 23`, `Community 27`, `Community 29`?**
  _High betweenness centrality (0.230) - this node is a cross-community bridge._
- **Should `Community 0` be split into smaller, more focused modules?**
  _Cohesion score 0.07221871049304678 - nodes in this community are weakly interconnected._
- **Why does `lucide-react` connect `Community 13` to `Community 0`, `Community 1`, `Community 2`, `Community 3`, `Community 4`, `Community 5`, `Community 7`, `Community 10`, `Community 11`, `Community 17`, `Community 23`, `Community 27`?**
  _High betweenness centrality (0.104) - this node is a cross-community bridge._
- **Should `Community 1` be split into smaller, more focused modules?**
  _Cohesion score 0.05078929306794784 - nodes in this community are weakly interconnected._
- **Why does `electron-updater` connect `Community 38` to `Community 8`, `Community 10`?**
  _High betweenness centrality (0.091) - this node is a cross-community bridge._
- **Should `Community 2` be split into smaller, more focused modules?**
  _Cohesion score 0.05651176133103844 - nodes in this community are weakly interconnected._
- **Should `Community 3` be split into smaller, more focused modules?**
  _Cohesion score 0.059395801331285206 - nodes in this community are weakly interconnected._