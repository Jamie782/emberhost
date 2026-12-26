# Building EmberHost

## Prerequisites

| Platform | Needed |
| --- | --- |
| All | Node.js 22 or newer, Rust stable 1.88 or newer |
| Windows | Visual Studio Build Tools with "Desktop development with C++", WebView2 (already in Windows 11) |
| Linux | `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev build-essential` |
| macOS | Xcode command line tools |

```bash
npm ci
```

## Run in development

```bash
npm run app
```

Set `EMBERHOST_DATA_DIR` to a scratch folder to keep test data away from your real servers list.

## Checks

```bash
npm run typecheck && npm run lint && npm test
```

```bash
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

`cargo test` includes `tests/lifecycle.rs`. It starts, stops, crashes, backs up and restores real child processes, using the test program itself as a stand-in for Java. It needs no network.

## Windows installer

On Windows:

```bash
npm run build:windows
```

The result is in `src-tauri/target/release/bundle/nsis`.

From Linux, with `mingw-w64` and `nsis` installed:

```bash
rustup target add x86_64-pc-windows-gnu
```

```bash
npx tauri build --target x86_64-pc-windows-gnu --bundles nsis
```

For a public release, prefer the build made on Windows. `.github/workflows/windows.yml` does that and keeps the installer as an artifact.

Before a release, refresh the licence list:

```bash
npm run licences
```

## Release settings

These are read while building:

| Variable | Effect |
| --- | --- |
| `EMBERHOST_UPDATE_REPO` | `owner/name` of the GitHub repository whose releases are used for update checks. Without it, update checks are off. |
| `VITE_ISSUES_URL` | Address opened by Report an issue. Without it, people can only copy the report. |

EmberHost tells people about an update and opens its page. It does not install updates by itself.

## Code signing

Add `certificateThumbprint`, `digestAlgorithm` and `timestampUrl` under `bundle.windows` in `src-tauri/tauri.conf.json`. Without a certificate, SmartScreen warns people when they run the installer.
