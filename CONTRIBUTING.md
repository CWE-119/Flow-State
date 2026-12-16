# Contributing to FlowState

Thank you for helping. Bug reports, fixes, features, documentation and
translations are all welcome.

## Licence of contributions

FlowState is licensed under the [GNU AGPL v3 or later](LICENSE). By sending a
pull request or patch you agree that your contribution is licensed under the
same terms (`AGPL-3.0-or-later`), and that you have the right to contribute it.

Please sign off each commit to confirm this, as described in the
[Developer Certificate of Origin](https://developercertificate.org):

```sh
git commit -s -m "fix: keep the slider rail visible"
```

This adds a `Signed-off-by: Your Name <you@example.com>` line. Use a name and
address you are happy to have in the public history; a GitHub `noreply` address
works.

If you run a changed copy of FlowState, the AGPL already asks you to publish
your source. Sending your changes here as a pull request lets everyone benefit
from them, and you won't have to keep a fork in sync.

## Reporting a problem

Open an [issue](https://github.com/CWE-119/focus-flow-dashboard/issues) with your
operating system, the FlowState edition and version, the steps to reproduce,
what you expected, and what happened. Remove tokens, passwords, private notes
and personal data from logs and screenshots.

## Making a change

1. Fork the repository and create a branch from `main`.
2. Keep each pull request focused on one change, and explain why it is needed.
3. Add or update tests for the behaviour you change.
4. Update the documentation that describes it: [README.md](README.md),
   [docs/NATIVE.md](docs/NATIVE.md), the in-app Help, or
   [docs/MASTERPLAN.md](docs/MASTERPLAN.md).
5. Run the checks below and make sure they pass.
6. For interface changes, attach screenshots at a wide and a narrow width.

### Native app (Rust)

You need Rust 1.92 or newer; on Linux, install the libraries listed in the
[README](README.md#build-and-install-from-source).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run -p flowstate-desktop --locked -- smoke
```

Offscreen screenshots of every page are produced by:

```sh
FLOWSTATE_SCREENSHOT_SEED=1 FLOWSTATE_SCREENSHOT_DB=/tmp/demo.db \
FLOWSTATE_SCREENSHOT_DIR=/tmp/shots \
  cargo test -p flowstate-desktop --locked capture_pages -- --ignored
```

Use a new database path for the demo workspace. See
[docs/NATIVE.md](docs/NATIVE.md#run-and-validate) for more.

### Web and Electron app

Use Node.js 22.12 or later in the Node 22 line.

```sh
npm ci
npm run lint
npx tsc --noEmit -p tsconfig.app.json
npm run test
npm run test:backend
```

## Third-party code

- Add a dependency only if its licence is compatible with the AGPL v3, such as
  MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 or the LGPL/GPL v3. Don't copy code
  from sources whose licence is unclear or incompatible.
- When you copy or adapt code, a formula or an algorithm from somewhere else,
  say where it came from in a comment and add it to the
  [Credits](README.md#credits) in the README.
- After changing dependencies, regenerate the licence list:

  ```sh
  node scripts/third-party-notices.mjs
  ```

## Privacy and safety

Never commit databases, backups, encryption keys, access tokens or personal
notes. Features that send data to another service must say so before sending,
and nothing should be downloaded or run without the user's action.
