<div align="center">
  <img src="web/public/flow-state.svg" width="112" alt="Flow State logo" />
  <h1>Flow State</h1>
  <p>A local-first desktop workspace for notes, focused study, and research.</p>

  [![Latest release](https://img.shields.io/github/v/release/CWE-119/focus-flow-dashboard?style=flat-square)](https://github.com/CWE-119/focus-flow-dashboard/releases)
  [![Native build](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml/badge.svg)](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml)
  ![Visitor count](https://visitor-badge.laobi.icu/badge?page_id=CWE-119.focus-flow-dashboard)
</div>

Flow State brings connected Markdown notes, tasks and deadlines, focus sessions,
study plans, active recall, engineering diagrams, and a visual canvas into one
app. Your workspace is stored locally in SQLite; calendar imports and encrypted
private-GitHub backups are optional.

## Native app (primary)

The native Rust + egui app in `crates/` is the main product. It runs without
React, Electron, Node, or a local web server.

```bash
cargo run -p flowstate-desktop -- --db /path/to/native-workspace.db
cargo test --workspace --locked
```

See the [native development notes](docs/NATIVE.md), the
[platform plan](docs/PLATFORM_PLAN.md), and the
[academic OS blueprint](docs/academic-os-product-blueprint.md).

| Path | Contents |
| --- | --- |
| `crates/` | Native workspace: domain, storage, application, desktop UI, AI, plugins, integrations |
| `packaging/` | Native Linux, macOS and Windows package metadata |
| `examples/plugins/` | Example WebAssembly plugin |
| `docs/` | Product and native documentation |
| `web/` | Legacy Electron + React app (maintenance only) |

## Legacy web/Electron app

The earlier Electron + React release lives in [`web/`](web/). It is kept for
existing users and migration, but new work targets the native app. See the
[web project guide](web/PROJECT_GUIDE.md).

```bash
cd web
npm ci
npm run dev:electron
```

## Download

Get installers from [GitHub Releases](https://github.com/CWE-119/focus-flow-dashboard/releases).

## License

The project is licensed under the [GNU Affero General Public License v3 or later](https://github.com/CWE-119/focus-flow-dashboard/blob/main/LICENSE) (AGPL-3.0-or-later).

<sub>The visitor counter tracks badge loads, not unique people; GitHub Insights provides repository traffic statistics.</sub>
