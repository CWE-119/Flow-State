<div align="center">
  <img src="crates/desktop/assets/flow-state.svg" width="112" alt="Flow State logo" />
  <h1>Flow State</h1>
  <p>A local-first native workspace for notes, focused study, and research.</p>

  [![Native CI](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml/badge.svg)](https://github.com/CWE-119/focus-flow-dashboard/actions/workflows/native-rust.yml)
  [![Native releases](https://img.shields.io/github/v/release/CWE-119/focus-flow-dashboard?include_prereleases&filter=native-v*&style=flat-square)](https://github.com/CWE-119/focus-flow-dashboard/releases)
  ![Visitors](https://visitor-badge.laobi.icu/badge?page_id=CWE-119.flow-state-native)
  [![AGPL-3.0-or-later](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue?style=flat-square)](LICENSE)
</div>

Flow State is the native Rust desktop edition of this project. It combines
connected Markdown notes, scientific tools, diagrams, study planning, active
recall, and a focus timer in one offline-first app. Your workspace stays on your
device; local AI features can use Ollama.

## Inside Flow State

Open **More → Features** to browse examples, or press **F1** and choose **Open editor tour**. Select **Edit a copy** to experiment with the same note.

![The editor tour with Markdown and rendered notes side by side](docs/screenshots/editor-tour.webp)

| Interactive calculus | Tour preview |
| --- | --- |
| ![A curve, its tangent and a shaded integral in the editor tour](docs/screenshots/calculus.webp) | ![The editor tour showing nested lists, task checkboxes, and callouts](docs/screenshots/tour-preview.webp) |

## Download

Native releases list the packages available for each version. Supported formats include:

| Platform | Package |
| --- | --- |
| Linux x64 | `.tar.gz` bundle |
| Windows x64 | `.msi` installer and portable `.zip` |
| macOS Apple silicon | `.zip` app bundle |

Find packages and SHA-256 checksums on [GitHub Releases](https://github.com/CWE-119/focus-flow-dashboard/releases). Apple silicon packages are ad hoc signed and require manual approval in macOS. If a platform build fails, its package can be added to the same release after a successful rerun.

## Build and test

Install stable Rust 1.92 or newer. Linux builds also need the system libraries below:

```sh
sudo apt-get install -y build-essential pkg-config libasound2-dev libxkbcommon-dev \
  libwayland-dev libx11-dev libxi-dev libgl1-mesa-dev
```

Then build and run the native app:

```sh
cargo test --workspace --locked
cargo run -p flowstate-desktop --release --locked
```

GitHub Actions checks and builds the native app on Linux, Windows, and macOS for each native code change. Tagged native releases package Linux x64, Windows x64, and macOS ARM64 builds.

## Existing data

The native app keeps its workspace separate from the older Electron edition. Use the app's migration command to copy an existing workspace; migration never overwrites the source database.

## License

Flow State is free software under the [GNU Affero General Public License v3 or later](LICENSE). There is no license fee; use and redistribution are subject to the license terms.

<sub>Visitor count records badge loads, not unique visitors.</sub>

---

The previous web/Electron edition is documented in the [Web and Electron guide](WEB_ELECTRON_GUIDE.md). The [project guide](PROJECT_GUIDE.md) covers Electron workflows in more detail.
