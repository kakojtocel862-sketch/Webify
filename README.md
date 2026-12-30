# Webify

[Русская версия](README.ru.md)

**Webify** is an open-source cross-platform tool that turns a website URL, a
single HTML file, a static site ZIP/folder or a Google AI Studio / Vite source
project into native apps for **Android, Windows, Linux and macOS**.

The core is written in Rust (`core-rust`, the `webify-core` crate) and exposes a
single `app_config.json` plus an API for Android through UniFFI. Demo pages and
icons follow the **Material 3 Expressive** style with the brand color `#006A60`.

> **Project status.** The `webify-core` core builds and passes its unit tests.
> Runner templates (`base_template.apk`, `runner-win.exe`,
> `runner-linux`, `runner-macos`) are not kept in the repository — CI builds them
> (`.github/workflows/build.yml`). The wrapper apps are ready: `android-app`
> (Kotlin + Jetpack Compose) and `desktop-app` (Tauri v2 + `ui/index.html`);
> their `android-app` and `desktop-app` jobs build the APK builder and desktop
> bundles for Linux, Windows and macOS. Releases **0.1.0** (tag `Beta`) and
> **0.1.1** (tag `0.1.1`) are published in GitHub Releases — see “Download”. The
> current version in the repository is **0.1.32**: “My Projects” and one-click
> updates for built apps, unique `package_id`s and signing keys per app, five UI
> languages (English, Russian, Ukrainian, Kazakh, Spanish), a portable Node.js
> LTS manager for desktop and a bundled Node.js Mobile runtime for Google AI
> Studio / Vite builds on Android. For AI agents there is an MCP server
> (`mcp-server/`) and the `webify-cli` CLI. The project landing page lives in
> `site/` (plain HTML/CSS/JS, no external dependencies).

---

## Contents

- [Download](#download)
- [Quick start](#quick-start)
- [What it can do](#what-it-can-do)
- [Repository structure](#repository-structure)
- [Building and testing the core](#building-and-testing-the-core)
  - [Building templates manually](#building-templates-manually)
- [CI: `.github/workflows/build.yml`](#ci-githubworkflowsbuildyml)
- [Builder apps](#builder-apps)
  - [`desktop-app` — Windows / Linux / macOS (Tauri v2)](#desktop-app--windows--linux--macos-tauri-v2)
  - [`android-app` — builder for Android (Kotlin + Jetpack Compose)](#android-app--builder-for-android-kotlin--jetpack-compose)
  - [“My Projects” and one-click updates](#my-projects-and-one-click-updates)
- [MCP server and `webify-cli`](#mcp-server-and-webify-cli)
- [Using the core from Rust](#using-the-core-from-rust)
  - [Android / Kotlin via UniFFI](#android--kotlin-via-uniffi)
- [`app_config.json`](#app_configjson)
- [Updating built apps](#updating-built-apps)
- [Webify website (`site/`)](#webify-website-site)
- [Limitations](#limitations)
- [Icons and Material 3 Expressive](#icons-and-material-3-expressive)
- [License](#license)

---

## Download

Ready-made Webify **0.1.2** builds (tag `0.1.2`):
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/0.1.2>

| Platform | File in the release |
| --- | --- |
| Android (builder, universal APK) | `Webify_0.1.2_android_universal.apk` |
| Windows (installer) | `Webify_0.1.2_windows_setup.exe` |
| Linux (AppImage) | `Webify_0.1.2_amd64_Linux.appimage` |
| Linux (DEB package) | `Webify_0.1.2_amd64_Linux.deb` |
| macOS (universal DMG) | `Webify_0.1.2_universal_MacOS.dmg` |

The release includes the `android-app` and `desktop-app` builder apps (already
with the “Update manifest” field for built apps). The builders themselves are
updated manually — install a new file over the old one. Apps built with Webify
update themselves from the inside; see “Updating built apps”.

Previous releases: **0.1.1** (tag `0.1.1`),
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/0.1.1> (zip archives
of the builders), and **0.1.0** (tag `Beta`),
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/Beta>:
`webify_android_universal.apk` (Android), `Webify_0.1.0_x64-setup_windows.exe`
(Windows), `WebifyLinux.zip` (Linux), `Webify_0.1.0_universal_mac.dmg` (macOS).

> [!WARNING]
> **If your system warns you about a danger, it is a false positive.**
> Webify is an open-source tool you build and install yourself; the builds are
> not signed with paid store certificates, so security systems may show
> warnings.
>
> - **Android / Google Play Protect** (“Google Play thinks this app is
>   dangerous”): just ignore it and tap **“More”** → **“Install anyway”**.
> - **Windows SmartScreen** (“Windows protected your PC”): click **“More
>   info”** → **“Run anyway”**.

---

## Quick start

1. Install the Webify builder for your platform from “Download” (the Android APK
   or the desktop bundle for Windows / Linux / macOS), or build it from source —
   see “Builder apps”.
2. On the Build tab pick a source: a website URL, HTML markup or file, a static
   site ZIP or folder, or Google AI Studio / Vite source (choose the **AI Studio**
   tab: a ZIP export, or a folder in the desktop app). The **ZIP** and **Folder**
   sources are static-only and never run npm; AI Studio/Vite source projects are
   built with Node.js and npm: the desktop app uses the system or portable Node.js
   LTS, and the Android app uses the bundled Node.js Mobile runtime.
3. Enter the app name. You can leave the package id empty — the core generates a
   unique `org.<slug>.xxxxxx` and a separate signing key for it.
4. Select platforms (Android, Windows, Linux, macOS) and optionally set the icon,
   version, orientation, permissions, PIN code and update manifest.
5. Press “Build app”. The output files appear in the chosen folder: on desktop it
   is `<Downloads>/Webify` (or `~/Webify` if the downloads folder is unavailable);
   on Android — the SAF folder you picked or
   `Android/data/org.webify.builder/files/Webify`.
6. To ship an update, open “My Projects” → “Update”: the version name and version
   code are bumped, while the `package_id` and signing key stay the same.
7. To work from an AI agent, build `webify-cli` and connect the MCP server from
   `mcp-server/` — see “MCP server and `webify-cli`”.

---

## What it can do

| Source (`SourceKind`) | How it is processed |
| --- | --- |
| `Url` — website link | The app opens the address from `start_url`; a local “No connection to the site” stub with a “Retry” button is embedded into the APK/runner (works without JS) |
| `Html` — single HTML file or markup string | Saved as `index.html`; relative requests to `/` are served from `assets/www/` |
| `Zip` — static site ZIP | Static-only: finds `index.html`, picks the project root, drops `__MACOSX`, `.git`, `node_modules` and other junk, normalizes paths. If the archive has an unbuilt Vite/AI Studio root plus a ready `dist/`, `build/` or `out/`, that ready build is packaged; otherwise an unbuilt source fails with a clear message pointing to **AI Studio** or a manual build. No npm/Vite build is ever started |
| `Folder` — static site folder | Same static-only rules (limits: 20 000 files, 256 MB per file, 1 GB total) |
| `GoogleAiStudio` — Google AI Studio / Vite source (ZIP or folder) | Prefers an existing ready `dist/`, `build/` or `out/` (or already-built HTML); otherwise runs `npm install` and a Vite production build using Node.js/npm (desktop: system or portable Node.js LTS; Android: bundled Node.js Mobile) and hard-fails if Node.js/npm are unavailable — there is no silent fallback |

**Google AI Studio / Vite source.** A modern AI Studio ZIP or folder is a source
project (`package.json`, `index.html` → `/src/main.tsx`, `vite.config.ts`), not a
ready site. If it already contains `dist/`, `build/` or `out/`, Webify packages
that ready build as is. Otherwise it must be built with Node.js and npm:

- **Desktop:** uses the system `node`/`npm` or the portable Node.js LTS in
  `~/.webify/runtime/node`. If both are missing, desktop offers to download the
  official Node.js LTS archive from `nodejs.org` (SHA-256 verified) on first
  launch and in the “Node.js runtime” section of the form. The build runs
  `npm install` + `npm run build` in a temporary folder and packages `dist/`
  (or `build/`/`out/`).
- **Android:** uses a bundled **Node.js Mobile** runtime (Node 18.20.4):
  `libnode.so` + native launcher `libwebify_node.so`, npm 10.8.2 JS assets,
  esbuild 0.25.10 (`libwebify_esbuild.so`) and the JS build driver
  (`assets/node/webify_build_driver.js`). The driver preloads a minimal Intl
  shim, swaps native Rollup for `@rollup/wasm-node` of the installed version,
  patches Unicode property escapes unsupported by the mobile V8, aligns the
  esbuild JS wrapper with the bundled binary and runs Vite directly. The Android
  app needs internet access for `npm install`; the resulting app is offline.

The build requires Node.js/npm (or a ready `dist/`). If Node.js/npm are missing
or the Vite build fails, the error explains how to install Node.js or build
manually (`npm install && npm run build`) and points to the AI Studio source
tab. The legacy `BuildRequest.build_mode` field is kept only for API/saved
project compatibility and is ignored by the pipeline (`rust_offline` /
`babel_online` no longer affect source packaging).

| Platform | What `webify-core` does | Output file |
| --- | --- | --- |
| **Android** | Repacks the embedded `base_template.apk`: patches the binary `AndroidManifest.xml` (package, versionName, versionCode) and `resources.arsc` (name and package), replaces `mipmap-*` PNG icons, puts `assets/app_config.json` and `assets/www/*` in place, removes the old signature and signs with **APK Signature Scheme v2** | `<slug>.apk` |
| **Windows** | Patches PE resources (`RT_ICON`/`RT_GROUP_ICON`, the `.rsrc2` section) with the app icon and appends a ZIP overlay to the end of the EXE | `<slug>.exe` |
| **Linux** | Appends a ZIP overlay to the end of the ELF runner and sets `0755` permissions | `<slug>-linux-x86_64` |
| **macOS** | Assembles a `.app` bundle: `Contents/Info.plist`, `Contents/Resources/icon.icns`, the executable (runner + ZIP overlay) in `Contents/MacOS/` | `<slug>.app` |

Desktop runner overlay format:

```text
[ ZIP bytes ][ zip_len: u64 LE ][ "WEBIFY_ZIP_OVERLAY" ]
```

Inside the ZIP: `app_config.json`, site files under `www/<path>` and (optionally)
`icon.rgba`. Without an overlay, a “bare” runner shows the built-in demo page.

`<slug>` is the app name transliterated to ASCII (up to 64 characters).

**Unique `package_id`s and signing keys.** If `package_id` is not set manually
(the field is empty) or is invalid, the core generates a unique id
`org.<slug>.<suffix>` — for example, `org.myapp.k3f9q2`. The suffix
is 6 characters from `a-z` and `2-9` (no `0`/`1`): the first is a letter `a-z`,
the other five are `a-z`, `2`–`9`. So the segment is valid for Android and two
different apps with the same name never collide. A valid manually entered `package_id` is kept as is
(2–8 dot-separated segments, each starting with `a-z`, followed by `a-z0-9_`, up
to 40 characters). When an update is built, the saved `package_id` stays the
same.

Every unique `package_id` gets its own **ECDSA P-256** key and self-signed
certificate: Subject `CN=<package_id>`, `O=Webify`,
`OU=Webify self-signed APK signing`, a random serial number (16 random bytes with
the top bit cleared so the DER INTEGER is positive), validity 2020–2099,
`KeyUsage = DigitalSignature`. The key and certificate are stored in
`<output_dir>/.webify/keys/<package_id>.p8` and `.crt.der` (the file name is
cleaned to `[A-Za-z0-9._-]`). When the same project is rebuilt, the pair is
reused from storage; if either file is missing or corrupted, the whole pair is
generated anew.

---

## Repository structure

```text
.
├── Cargo.toml                  # workspace: core-rust + templates/desktop-runner
├── Cargo.lock
├── core-rust/
│   ├── build.rs                # prepares embedded templates (or placeholders)
│   ├── assets/default-icon.png
│   ├── src/
│   │   ├── lib.rs              # public API of the crate
│   │   ├── ffi.rs              # UniFFI wrappers for Kotlin
│   │   ├── types.rs            # BuildRequest, BuildReport, Platform, SourceKind
│   │   ├── config.rs           # AppConfig, app_config.json, colors, unique package id, slug
│   │   ├── update.rs           # webify-update.json update manifest
│   │   ├── source.rs           # URL / HTML / static ZIP/folder / AI Studio+Vite build
│   │   ├── node_runtime.rs     # Android Node.js Mobile runtime configuration
│   │   ├── icon.rs             # icon → PNG per Android density
│   │   ├── overlay.rs          # ZIP overlay for desktop
│   │   ├── signing.rs          # ECDSA P-256 key + cert (CN=<package_id>) and APK v2 signing
│   │   ├── axml.rs, arsc.rs, pool.rs   # Android binary resource patching
│   │   ├── pe.rs               # PE icon patching (Windows EXE)
│   │   ├── templates.rs        # embedded templates and TemplateStatus
│   │   ├── builder/            # android.rs, windows.rs, linux.rs, macos.rs, mod.rs
│   │   └── bin/
│   │       ├── uniffi_bindgen.rs   # Kotlin bindings generation (feature cli)
│   │       └── webify_cli.rs       # webify-cli: build / list / update / templates (JSON)
│   └── templates/              # CI puts templates here (in .gitignore)
├── templates/
│   ├── android-template/       # Android runner (Kotlin, WebView, Gradle)
│   └── desktop-runner/         # runner on tao + wry (Windows/Linux/macOS)
├── android-app/                # builder for Android (Kotlin, Jetpack Compose, UniFFI)
│   ├── webify-ci.keystore      # permanent CI APK signing key (alias webify-ci, password android)
│   ├── app/src/main/java/org/webify/builder/
│   │   ├── MainActivity.kt     # Activity entry point, applies the selected language
│   │   ├── AppLocale.kt        # language choice: system / English / Russian
│   │   ├── Theme.kt            # Material 3 Expressive tokens (#006A60), themes
│   │   ├── Ui.kt               # Compose UI: onboarding, form, settings and result screen
│   │   ├── WebifyViewModel.kt  # state, file import, SAF folder, core calls
│   │   └── Core.kt             # wrapper over UniFFI Kotlin bindings
│   └── app/src/main/res/       # icons, themes, FileProvider; values/strings.xml (EN) and values-ru/strings.xml (RU)
├── desktop-app/                # builder for Windows/Linux/macOS (Tauri v2)
│   ├── ui/index.html           # self-contained M3E UI (HTML+CSS+JS) with an EN/RU switch
│   └── src-tauri/              # main.rs (commands), tauri.conf.json, capabilities, icons
├── mcp-server/                 # Python MCP server (FastMCP) for AI agents
│   ├── server.py               # tools: webify_build_app / list_projects / update_project / check_templates
│   ├── pyproject.toml          # webify-mcp package, fastmcp dependency
│   └── README.md               # setup for OpenCode, Claude Desktop, Cursor
├── site/index.html             # Webify landing page in one file (CSS, JS and icon inside)
├── scripts/gen_icons.py        # PNG / ICO / ICNS / Android mipmap from SVG
├── assets/                     # webify-icon.svg, symbol, monochrome, PNG
└── .github/workflows/build.yml # builds templates, .so, bindings and releases
```

---

## Building and testing the core

Requires Rust **1.97+** (`rust-version` in `Cargo.toml`).

```bash
cargo test -p webify-core --lib            # 43 core unit tests
cargo check -p webify-core --lib
cargo build --release -p webify-core --lib
cargo build --release -p webify-core --bin webify-cli   # CLI for MCP and scripts
```

Runner templates live in `core-rust/templates/` and are not committed:

| File | Where it comes from |
| --- | --- |
| `base_template.apk` | `templates/android-template` → `assembleRelease` |
| `runner-win.exe` | `cargo build --release -p webify-runner` on Windows |
| `runner-linux` | `cargo build --release -p webify-runner` on Linux (x86_64) |
| `runner-macos` | `lipo -create` from `x86_64-apple-darwin` and `aarch64-apple-darwin` builds |
| `default-icon.png` | optional; `core-rust/assets/default-icon.png` is the fallback |

If a file is missing, `build.rs` substitutes the placeholder
`WEBIFY_TEMPLATE_PLACEHOLDER:<name>`. The core still compiles and passes its
tests, `templates_status()` honestly reports which templates are missing, and
`build_app(...)` / `build_with_progress(...)` return `WebifyError::Template`
with a hint.

### Building templates manually

**Android template** (JDK 17, Android SDK Platform 35, Build-Tools 35.0.0,
Gradle 8.11.1):

```bash
python3 -m pip install pillow cairosvg      # or apt install librsvg2-bin
python3 scripts/gen_icons.py --android-res templates/android-template/app/src/main/res
gradle -p templates/android-template assembleRelease
cp templates/android-template/app/build/outputs/apk/release/app-release-unsigned.apk \
   core-rust/templates/base_template.apk
```

**Desktop runners:**

```bash
# Linux: libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev
#        libjavascriptcoregtk-4.1-dev pkg-config libssl-dev build-essential
cargo build --release -p webify-runner
strip target/release/webify-runner
cp target/release/webify-runner core-rust/templates/runner-linux

# Windows (PowerShell)
cargo build --release -p webify-runner
Copy-Item target/release/webify-runner.exe core-rust/templates/runner-win.exe

# macOS (universal binary)
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release -p webify-runner --target x86_64-apple-darwin
cargo build --release -p webify-runner --target aarch64-apple-darwin
lipo -create target/x86_64-apple-darwin/release/webify-runner \
            target/aarch64-apple-darwin/release/webify-runner \
            -output core-rust/templates/runner-macos
```

Then rebuild the core — the templates are embedded into `libwebify_core` / the
demo apps. `gen_icons.py` without arguments creates `assets/generated/` (PNG set,
`icon.ico`, `icon.icns`, Android resources); with `--android-res <res>` it also
fills `mipmap-*` in the Android template.

---

## CI: `.github/workflows/build.yml`

The workflow runs on pushes to `main`/`master`, pull requests,
`workflow_dispatch` and tags `v*`.

| Job | What it does | Artifact |
| --- | --- | --- |
| `prepare-release` | For pushes to `main`/`master` and `workflow_dispatch`: releases the current `Cargo.toml` version if its tag does not exist yet, otherwise computes the next version (or uses `Cargo.toml` for a tag); prepares version files for the builds without committing them yet | `release-version-files` |
| `core-tests` | `cargo test -p webify-core --lib` | — |
| `detect-apps` | Checks whether `android-app` / `desktop-app` exist in the repository | outputs `android`, `desktop` |
| `android-template` | Regenerates icons and builds the template's `app-release-unsigned.apk` | `base-template` |
| `desktop-runners` | Windows / Ubuntu 22.04 / macOS 14 matrix, universal runner via `lipo` | `runner-windows`, `runner-linux`, `runner-macos` |
| `rust-android-libs` | Downloads the templates into `core-rust/templates/`, builds `libwebify_core.so` for `arm64-v8a`, `armeabi-v7a`, `x86_64` (NDK `27.0.12077973`, `cargo-ndk`, API 24) and generates UniFFI Kotlin bindings | `webify-jni-libs`, `webify-kotlin-bindings` |
| `android-app` | Builds the Webify APK builder: Gradle 8.11.1, AGP 8.7.3, Kotlin 2.0.21, Compose; jniLibs and UniFFI Kotlin bindings are copied into `app/src/main/` | `android-app-release` (APK, AAB) |
| `desktop-app` | Linux / Windows / macOS matrix: `npm run tauri build -- --bundles deb,appimage` / `nsis` / `app,dmg`; runner templates are placed into `core-rust/templates` | `desktop-app-linux`, `desktop-app-windows`, `desktop-app-macos` |
| `release` | Final step after all builds/tests succeed: unpacks build archives, finds the app files, names assets `Webify_<version>_<platform>_<architecture>.<ext>`, then (for `main`/`master` and `workflow_dispatch`) commits the version bump when needed, creates the tag and publishes the GitHub Release via `gh` | `release-files` |

What the app jobs expect:

- `android-app` — a Gradle project with an `app` module (`gradle -p android-app assembleRelease`);
  JNI libraries are downloaded into `android-app/app/src/main/jniLibs`, UniFFI
  Kotlin bindings go into `android-app/app/src/main/java`. Release signing uses
  the secrets `WEBIFY_KEYSTORE_BASE64` (base64-encoded keystore),
  `WEBIFY_KEYSTORE_PASSWORD`, `WEBIFY_KEY_ALIAS`, `WEBIFY_KEY_PASSWORD` (the
  keystore is unpacked to `WEBIFY_KEYSTORE_PATH`); without them an unsigned APK
  is built.
- `desktop-app` — a Tauri v2 project (`npm run tauri build`, bundles in
  `desktop-app/src-tauri/target/release/bundle`); runner templates are placed
  into `core-rust/templates` before the build. `rpm` is intentionally not built
  (it needs `rpmbuild`).

`release` is not published if any job, including the app jobs, failed or was
cancelled.

Releases **0.1.0** (tag `Beta`) and **0.1.1** (tag `0.1.1`) were published from
CI artifacts. Future releases are created automatically by the final `release`
job of `build.yml`: pushes to `main`/`master` and `workflow_dispatch` publish
the current `Cargo.toml` version (for example **0.1.32**) if its tag does not
exist yet; once that tag exists, the next release bumps the patch version by
default (`workflow_dispatch` can choose patch/minor/major). Tags `0.1.32` /
`v0.1.32` publish an existing tag. Release assets use the naming pattern
`Webify_<version>_<platform>_<architecture>.<ext>` (for example
`Webify_0.1.32_android_universal.apk`, `Webify_0.1.32_windows_x64.exe`,
`Webify_0.1.32_linux_x64.deb`, `Webify_0.1.32_linux_x64.appimage`,
`Webify_0.1.32_macos_universal.dmg`, and `Webify_0.1.32_core_universal.zip`).

---

## Builder apps

Both apps follow the **Material 3 Expressive** style (light/dark theme tokens,
one hero per screen, pill segments and shape-morphing buttons, springs,
`reduced motion` support, keyboard and screen reader accessibility): the build
form and the result screen with artifacts, warnings and the final
`app_config.json`. Source compilation runs locally: static ZIP/folder sources
need no Node.js, while Google AI Studio / Vite sources are built with Node.js
and npm (desktop Node.js LTS or Android Node.js Mobile).

**UI languages: English / Russian / Ukrainian / Kazakh / Spanish.**

- `desktop-app`: an **EN / RU / UK / KZ / ES** switch in the window top bar. All
  strings live in the `I18N` dictionary; on first launch the language is detected
  from `navigator.language`, and the user's choice is stored in `localStorage`
  (`webify.lang`).
- `android-app`: the gear button in the header opens the “Settings” dialog →
  “Interface language”: “System default” (default), English, Russian, Ukrainian,
  Kazakh or Spanish. The language choice is stored
  in `SharedPreferences` (`webify_prefs`, key `ui_language`) and applied
  immediately via `AppLocale.kt` and Activity recreation. Strings live in
  `res/values/strings.xml` (English, the default locale) and the localized
  `values-ru`, `values-uk`, `values-kk`, `values-es` folders.

### `desktop-app` — Windows / Linux / macOS (Tauri v2)

The window loads the self-contained `desktop-app/ui/index.html` (no bundler and
no external CDNs). Rust commands in `src-tauri/src/main.rs` call `webify-core`
directly and report progress via the `webify-progress` event
(`{ stage, percent }`).

**Portable Node.js LTS.** `node_manager.rs` checks for `node`/`npm` in the system
`PATH` and in `~/.webify/runtime/node`. On first launch without Node.js the UI
shows a dialog offering the official LTS archive for the current OS/arch from
`nodejs.org`; the same status card and download button are always available in
the “Node.js runtime” section of the Build tab. The archive is verified against
`SHASUMS256.txt`, extracted to `~/.webify/runtime/node`, and used automatically
for `npm install && npm run build` (through `WEBIFY_NPM` and `PATH`). Progress
is reported by the `webify-node-progress` event and the `node_status` /
`install_node` Tauri commands. The offline package cache defaults to
`~/.webify/cache`.

```bash
cd desktop-app
npm install
npm run tauri dev                                  # Webify window in dev mode
npm run tauri build -- --bundles deb,appimage      # Linux
npm run tauri build -- --bundles nsis              # Windows
npm run tauri build -- --bundles app,dmg           # macOS
```

Requires Node 20+, Rust stable and Tauri system dependencies: on Linux —
`libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev
librsvg2-dev libayatana-appindicator3-dev libxdo-dev patchelf`; on Windows —
WebView2 Runtime; on macOS — Xcode Command Line Tools. Bundles appear in
`desktop-app/src-tauri/target/release/bundle/`.

Form features: source `URL`, `HTML` (markup or file), static `ZIP`/`Folder`,
and `AI Studio` (Google AI Studio / Vite project ZIP or folder, built with
Node.js and npm); name, package id with a live preview (empty field — the core
generates a unique id like `org.<slug>.xxxxxx`; transliteration matches
the core), version and version code, custom icon, platforms, behaviour (Android
screen orientation — auto / portrait / landscape, fullscreen, zoom, pull to
refresh, WebView debugging), permissions (camera, microphone, geolocation,
notifications), PIN code (4–10 digits), update manifest link (`update_url`),
Node.js runtime status/download, output folder picker. On first launch a “Where should apps be saved?” dialog
opens over the form: the selected folder is remembered in `localStorage`
(`webify.outputDir`) and reused on later launches; the dialog can be closed with
the “Continue” button or the Escape key. The status of templates embedded into
the core is shown in the side column; if a template is missing, a warning is
displayed and a build for that platform fails honestly with a core error.

### `android-app` — builder for Android (Kotlin + Jetpack Compose)

The same scenario for Android: Compose UI (`Ui.kt`), state and import of picked
files through SAF into the internal cache (`WebifyViewModel.kt`), a thin wrapper
over the generated UniFFI Kotlin bindings (`Core.kt`). Requires JDK 17, Android
SDK Platform 35, Build-Tools 35.0.0, NDK 27.0.12077973, CMake 3.22.1+,
Gradle 8.11.1 and jniLibs + Kotlin bindings embedded into `app/src/main/`
(prepared by the `rust-android-libs` and `android-app` jobs). The Gradle task
`prepareNodeRuntime` downloads Node.js Mobile 18.20.4, npm 10.8.2 and per-ABI
esbuild 0.25.10 packages, compiles the native launcher `libwebify_node.so`
against `libnode.so` with the NDK, and places `libnode.so`, `libwebify_node.so`,
`libwebify_esbuild.so` and `libc++_shared.so` per ABI into the APK. The APK uses
`extractNativeLibs=true` (legacy JNI packaging) so those files can be executed
from `nativeLibraryDir`, and requests the `INTERNET` permission for `npm
install`.

```bash
gradle -p android-app assembleRelease
```

The APK goes to `android-app/app/build/outputs/apk/release/`. For a signed build,
set `WEBIFY_KEYSTORE_PATH`, `WEBIFY_KEYSTORE_PASSWORD`, `WEBIFY_KEY_ALIAS`,
`WEBIFY_KEY_PASSWORD`. If the variables are not set but
`android-app/webify-ci.keystore` is present (it is in the repository), the APK is
signed with this permanent key (alias `webify-ci`, password `android`, PKCS12);
that is exactly what CI uses when release secrets are not provided. So every new
build installs over the previous one as an update. In CI the version code comes
from `github.run_number` (`WEBIFY_VERSION_CODE`), locally it is `1`.

**First launch and output folder.** On first launch the “Where should apps be
saved?” screen opens: you can pick a regular folder through the system SAF folder
picker (`ActivityResultContracts.OpenDocumentTree`, e.g. Download) or keep the
service folder `Android/data/org.webify.builder/files/Webify`. The choice is saved
in `SharedPreferences` (`webify_prefs`) with `takePersistableUriPermission`; after
every build the finished files are copied to `<selected folder>/Webify` (via
`androidx.documentfile`), and the result screen shows exactly where. The folder
can be changed or reset in the “Where to save” section of the form; signing keys
stay in the service folder.

**Form.** Besides the common set of fields, Android has source types `URL`,
`HTML`, `ZIP` (static site only) and `AI Studio` (Google AI Studio / Vite
project ZIP, built with the bundled Node.js Mobile runtime via `npm install` +
Vite). The app extracts npm and JS assets (`intl_shim.js`,
`webify_build_driver.js`) into internal storage, configures the core through
UniFFI `configureNodeRuntime` with the ABI paths from `nativeLibraryDir`, and
passes the internal cache directory as `BuildRequest.cacheDir`
(`filesDir/webify-cache`). It also has a screen orientation segment (“Auto” /
“Portrait” / “Landscape”), an “Updates” section (update manifest link) and a
folder picker card. The `orientation` field goes to the core's
`BuildRequest.orientation`, `updateUrl` to `BuildRequest.updateUrl`.
Unlike desktop, a source folder cannot be picked here: SAF does not let the core
read an arbitrary tree as a path (URL, HTML, ZIP and AI Studio ZIP are
available).

### “My Projects” and one-click updates

After every successful build, `webify-core` saves the project to
`<output folder>/.webify/projects/<package_id>.json` and copies the icon there
(`<package_id>.png`). Next to it, in `.webify/keys/<package_id>.p8`
(+ `.crt.der`), lies the signing key and certificate of this app. The key and
certificate (ECDSA P-256, `CN=<package_id>`, random serial number) are created
per unique `package_id`, so different apps are signed with different keys; when
the key is in place, an Android app update installs over the old version.

- **Core** (`core-rust/src/projects.rs`, exported in `ffi.rs`):
  `list_saved_projects`, `prepare_update_request` (`version_code + 1`, patch
  version in `version_name`: `1.0.0 → 1.0.1`), `delete_saved_project`,
  `export_project_bundle` / `import_project_bundle` (a `.webify-proj` archive
  with settings, icon and signing keys).
- **desktop-app**: “My Projects” tab with cards (icon, name, package id,
  version, “Signing key saved” badge), buttons “Update”, “Export”, “Delete” and
  “Import .webify-proj”. “Update” fills in the settings, bumps the version,
  highlights update mode and locks the Package ID with a lock and the hint
  “Locked to install over the previous version”.
- **android-app**: “Build” / “Projects” tabs; “Update” fills in the parameters
  and immediately builds an update for a URL, or opens the form with an update
  banner to pick a new ZIP/HTML. After the build, the result screen shows an
  “Install update” button — the APK installs over the old version keeping the
  data. `.webify-proj` bundles can be exported and imported via SAF.

---

## MCP server and `webify-cli`

`mcp-server/` contains a Python MCP server ([FastMCP](https://gofastmcp.com)):
it gives AI agents (Claude Desktop, Cursor, OpenCode, etc.) tools to work with
Webify. The server is a thin layer; every tool calls the `webify-cli` binary
from `core-rust` (JSON over stdin/stdout, progress goes to stderr).

```bash
cargo build --release -p webify-core --bin webify-cli   # target/release/webify-cli
uv pip install -e ./mcp-server      # or: python3 -m pip install -e ./mcp-server
```

| Tool | What it does |
| --- | --- |
| `webify_build_app` | Builds an app from a URL, HTML, static ZIP/folder or Google AI Studio / Vite source for Android / Windows / Linux / macOS: name, icon, PIN, orientation, permissions, theme, window |
| `webify_list_projects` | Lists saved projects: settings, versions, artifacts, whether the signing key is stored |
| `webify_update_project` | Updates a project in one click: `version_code + 1`, patch version, the same `package_id` and the same signing key |
| `webify_check_templates` | Checks which templates (`base_template.apk`, `runner-win.exe`, `runner-linux`, `runner-macos`) are compiled into the core |

Environment variables: `WEBIFY_CLI` — path to the binary, `WEBIFY_OUTPUT_DIR` —
default build folder (`~/Webify`), `WEBIFY_STORAGE_DIR` — where
`.webify/projects` and `.webify/keys` live. Client configs and example prompts
are in [mcp-server/README.md](mcp-server/README.md).

`webify-cli` can also be used without MCP, for example in scripts:

| Command | Purpose |
| --- | --- |
| `webify-cli version` | Core version (`app_version()`); aliases `--version`, `-V` |
| `webify-cli templates` | Which templates are embedded: `templates`, `complete`, `missing`, `files`, `message`; aliases `check-templates`, `check_templates` |
| `webify-cli defaults [--app-name <name>]` | A JSON `BuildRequest` skeleton with default values (`{"ok": true, "request": {…}}`); alias `new-request` |
| `webify-cli build --output <dir> [--request <file\|->]` | Builds from a JSON request on stdin or in a file; returns `package_id`, `app_name`, `version_name`, `version_code`, `output_dir`, `artifacts`, `warnings`, `config`, `project` |
| `webify-cli list --storage <dir>` | Saved projects from `<storage>/.webify/projects`: `storage_dir`, `count`, `projects` (each project has `has_signing_key`); alias `projects` |
| `webify-cli update --storage <dir> --package-id <id> [--output <dir>] [--platforms android,windows,…] [--version-name X]` | Updates a project: `version_code + 1`, patch version, the same `package_id` and key; keys are synced from `<storage>/.webify/keys` into the output folder (explicit `--output`, else the project's last output folder, else `<storage>`). Returns the same fields as `build` plus `updated`, `previous_version_code`, `previous_version_name` |
| `webify-cli help` | Usage help (`USAGE`); aliases `--help`, `-h` |

In a `build` JSON request only `app_name` and `source` are required (a URL, an
HTML string, a path to a ZIP/folder, or a Google AI Studio / Vite source path);
`source_kind` (`url` / `html` / `zip` / `folder` / `google_ai_studio`) can be
omitted — it is detected automatically, but an AI Studio/Vite source must be
passed explicitly as `google_ai_studio` when auto-detection would treat a
ZIP/folder as static. All other fields are optional: `platforms`, `package_id`,
`icon_path`, `pin_code`, `orientation`, `version_name`, `version_code`,
`camera`, `microphone`, `geolocation`, `notifications`, `fullscreen`,
`allow_zoom`, `pull_to_refresh`, `allow_devtools`, `theme_color`,
`background_color`, `update_url`, `window_width`, `window_height`,
`window_resizable`, `build_mode` (obsolete, kept for compatibility) and
`cache_dir` (defaults to a temp directory). For headless Android/Node.js Mobile
builds the core also reads `WEBIFY_NODE`, `WEBIFY_NPM_CLI`,
`WEBIFY_BUILD_DRIVER`, `WEBIFY_INTL_SHIM` and `WEBIFY_ESBUILD_BIN` instead of
the UniFFI `configureNodeRuntime` call. The response is one JSON object on stdout:
`{"ok": true, ...}` or `{"ok": false, "error": "…"}` with exit code 1; build
progress goes to stderr.

```bash
echo '{"app_name":"Demo","source":"https://example.com","platforms":["android"]}' \
  | webify-cli build --output ~/Webify
webify-cli list --storage ~/Webify
webify-cli update --storage ~/Webify --package-id org.demo.k3f9q2 \
  --platforms android --version-name 1.0.2
webify-cli templates
```

---

## Using the core from Rust

```rust
use std::path::Path;
use webify_core::{build_with_progress, Platform, SourceKind};

fn main() -> webify_core::Result<()> {
    // Defaults: the package id is generated uniquely
    // (org.<slug>.<random suffix>), version 1.0.0,
    // theme #006A60, window 1280×800, all platforms enabled.
    let mut request = webify_core::ffi::new_build_request("My App".into());
    request.source_kind = SourceKind::Zip;
    request.source = "export-from-ai-studio.zip".into();
    request.icon_path = Some("my-icon.png".into());
    request.platforms = vec![Platform::Android, Platform::Windows, Platform::Linux, Platform::MacOs];

    // progress(stage, percent) is called during the build.
    let report = build_with_progress(&request, Path::new("out"), |stage, percent| {
        eprintln!("{stage}: {percent}%");
    })?;

    for artifact in &report.artifacts {
        println!("{} — {} bytes", artifact.path, artifact.size_bytes);
    }
    Ok(())
}
```

Useful modules:

- `webify_core::config::AppConfig` — configuration and `to_json_pretty()`;
- `webify_core::source::{extract, offline_fallback_page}` — source extraction;
- `webify_core::templates::{templates_status, base_template_apk, runner_linux, ...}`;
- `webify_core::signing::load_or_create_identity` — the app's self-signed ECDSA
  P-256 key and certificate (created per unique `package_id` in the output folder
  and reused for APK updates).

### Android / Kotlin via UniFFI

Exported functions (`core-rust/src/ffi.rs`):

- `app_version(): String`
- `templates_status(): TemplateStatus` — which templates are embedded into this `.so` build
- `new_build_request(app_name: String): BuildRequest` — request with default values
- `build_app(request: BuildRequest, output_dir: String): BuildReport` — build
- `list_saved_projects(storage_dir: String): Vec<SavedProject>` — saved projects
- `prepare_update_request(project: SavedProject): BuildRequest` — update request
- `delete_saved_project(storage_dir: String, package_id: String, delete_keys: bool)`
- `export_project_bundle(storage_dir: String, package_id: String, bundle_path: String): String`
- `import_project_bundle(storage_dir: String, bundle_path: String): SavedProject`

The types `BuildRequest`, `BuildReport`, `BuildArtifact`, `SavedProject`,
`TemplateStatus`, the `SourceKind`, `Platform` enums and the `WebifyError` error
are exported to Kotlin as records, enums and a flat error. Bindings are generated
with:

```bash
cargo run --release -p webify-core --features cli --bin uniffi-bindgen -- \
  generate --library dist/jniLibs/arm64-v8a/libwebify_core.so \
  --language kotlin --out-dir dist/uniffi-kotlin
```

In CI this is done by the `rust-android-libs` job (artifacts
`webify-kotlin-bindings` and `webify-jni-libs`). Running the generated Kotlin
code on Android requires the JNA dependency (`net.java.dev.jna:jna`).

---

## `app_config.json`

The same file is written into the APK (`assets/app_config.json`) and into the
desktop ZIP overlay (`app_config.json`). Schema version 1:

```json
{
  "schema_version": 1,
  "app_name": "My App",
  "package_id": "org.myapp.k3f9q2",
  "version_name": "1.0.0",
  "version_code": 1,
  "source_kind": "zip",
  "launch_mode": "local",
  "start_url": "",
  "entry": "index.html",
  "theme_color": "#006A60",
  "background_color": "#F4FBF7",
  "status_bar_color": "#006A60",
  "navigation_bar_color": "#00382F",
  "fullscreen": false,
  "allow_zoom": false,
  "pull_to_refresh": true,
  "allow_devtools": false,
  "open_external_links_in_browser": true,
  "pin_code": "",
  "permissions": {
    "camera": false,
    "microphone": false,
    "geolocation": false,
    "notifications": false,
    "clipboard": true,
    "downloads": true
  },
  "android": { "orientation": "auto" },
  "desktop": {
    "width": 1280, "height": 800,
    "min_width": 360, "min_height": 480,
    "resizable": true, "center": true, "always_on_top": false
  },
  "update": { "url": "" }
}
```

`launch_mode`: `url` (open `start_url`; if the site is unreachable, show the
local stub) or `local` (files from `assets/www/` / `www/` inside the overlay).
`android.orientation`: `auto` | `portrait` | `landscape` | `sensor`.
`update.url`: link to the JSON update manifest (`http`/`https`; empty disables
update checks), see the next section.

---

## Updating built apps

If `BuildRequest.update_url` (in the builders — the “Update manifest” field, in
`app_config.json` — `update.url`) points to a JSON manifest, the built app checks
it on launch and offers to install a version with a higher `version_code`. An
empty string disables the check.

When `update_url` is set, the core writes a draft `webify-update.json` with real
file SHA-256 hashes into the output folder; for macOS it also builds
`<slug>-macos.zip` with the `.app` bundle next to it (its SHA-256 is already in
the manifest). Before publishing, replace the file names in `url` with direct
hosting links (relative links are resolved against the manifest URL), optionally
fill in `notes`, and host the manifest at `update.url`:

```json
{
  "schema_version": 1,
  "version_name": "1.2.0",
  "version_code": 12,
  "notes": "What's new in this version",
  "platforms": {
    "android": { "url": "https://example.com/app-1.2.0.apk", "sha256": "…" },
    "windows": { "url": "https://example.com/App.exe", "sha256": "…" },
    "linux":   { "url": "https://example.com/App-linux-x86_64", "sha256": "…" },
    "macos":   { "url": "https://example.com/App-macos.zip", "sha256": "…" }
  }
}
```

- `version_code` must be greater than the installed one, otherwise no prompt
  appears;
- `sha256` (hex, case-insensitive) is optional, but if set, the downloaded file
  is verified against it before installation;
- the app only takes the entry for its own platform: `android`, `windows`,
  `linux` or `macos`.

How updates are installed:

- **Android** — an “Update available” dialog; after consent the APK is downloaded
  into the cache, its SHA-256 and package id are verified, then it is handed to
  the system installer via `FileProvider` (`<package_id>.webify.update`). On
  Android 8+ the app asks once for the “Install unknown apps” permission
  (`REQUEST_INSTALL_PACKAGES` is already in the template). An update installs
  over the old version only with the same package id and the same signing key:
  the core stores keys in `<output_dir>/.webify/keys/<package_id>.*`, so build
  the next version into the same output folder.
- **Windows** — an overlay with the version and notes; after consent the EXE is
  downloaded, verified and replaced by a `.cmd` script after the app exits, then
  restarted.
- **Linux** — the executable (or an AppImage, if the `APPIMAGE` variable is set)
  is atomically replaced in place and the app restarts; the folder must be
  writable.
- **macOS** — `<slug>-macos.zip` is downloaded and unpacked; a script waits for
  the app to exit, replaces the `.app`, clears quarantine
  (`xattr -dr com.apple.quarantine`) and opens the updated bundle. If the `.app`
  is in a read-only folder, replacement fails.

---

## Webify website (`site/`)

The project landing page is one self-contained file `site/index.html`: CSS,
JavaScript and the icon (data URI) are inlined, with no external files or CDNs.
So it can be opened with a double click, put on any hosting or served via GitHub
Pages as is.

```bash
python3 -m http.server 8080 -d site   # http://localhost:8080
```

Design — Material 3 Expressive in the brand `#006A60`: dark theme by default with
a light theme switch (the choice is remembered in `localStorage`), large
typography, shape-morphing pill buttons, `prefers-reduced-motion`, visible focus
rings, a mobile menu and an FAQ accordion. The hero has an interactive phone
mockup with an orientation switch (“Auto” / “Portrait” / “Landscape”), plus
features, steps, platforms, FAQ and a CTA with GitHub links.

---

## Limitations

- **Android signing** — APK Signature Scheme v2 only, with an ECDSA P-256
  self-signed key created in the output folder for every unique `package_id`
  (`<output_dir>/.webify/keys/<package_id>.p8` and `.crt.der`, Subject
  `CN=<package_id>`, random serial number) and then reused: new versions built
  into the same `outputDir` with the same `package_id` are signed with the same
  certificate and install over the old one. Keep this folder (and the keys) —
  without them you cannot update an installed app. AAB, v3/v4 and Play App
  Signing are not supported.
- **Templates are not in git.** Without CI or a manual template build, the core
  returns `WebifyError::Template`. The `Url` branch works without them (the stub
  is compiled into the sources), but building an APK/EXE still needs the
  corresponding template.
- **URL mode** does not download the site: the page opens in a WebView over the
  network, so it does not work offline (except for the local stub). Some sites
  may restrict opening in an embedded browser.
- **Windows** requires the WebView2 Runtime (present by default on Windows
  10/11); a “bare” runner may lack an icon until the core patches the resources.
- **Linux** requires the WebKitGTK 4.1 system libraries
  (`libwebkit2gtk-4.1-0`); the runner is built on Ubuntu 22.04 (glibc ≥ 2.35),
  rebuild it for older distributions.
- **macOS**: the bundle is not signed or notarized — on first launch you may
  need to open it via the context menu or clear quarantine
  (`xattr -dr com.apple.quarantine MyApp.app`).
- **`desktop-app`** requires the system WebView2/WebKitGTK/WKWebView (like the
  runners above); at the time of writing the `tauri` crate and the dialog plugin
  were not compiled in this environment (no GTK/WebKitGTK), so verification is
  static and via CI.
- **`android-app`** does not compile without jniLibs and generated UniFFI Kotlin
  bindings (CI provides them); running the Kotlin code needs the JNA library.
  If the native library is missing, the app does not crash and shows a clear
  error in the UI. The UI is localized into English, Russian, Ukrainian, Kazakh
  and Spanish; error messages coming from the core or from `Core.kt` when the
  native library is missing may remain in Russian.
- **Google AI Studio / Vite builds** need internet access during the build:
  `npm install` fetches the project dependencies (and, on Android, the matching
  `@rollup/wasm-node` package). The resulting app is a static `www/` build and
  runs offline. Static ZIP/folder sources need no Node.js and no network.

---

## Icons and Material 3 Expressive

- Brand style: dark pine `#00382F` → `#006A60` → `#26A69A`, spark `#E8F5A2`,
  squircle `rx=128`, an orbit and a W mark made of two capsules
  (`assets/webify-icon.svg`).
- `scripts/gen_icons.py` generates PNG 16–1024, `icon.ico`, `icon.icns` and
  Android `mipmap-*` (legacy, round, adaptive foreground, monochrome) from SVG.
  Requires Pillow and one of the renderers: CairoSVG, `rsvg-convert` or Inkscape.
- Template demo pages (Android `assets/www/index.html`, desktop `fallback.html`
  and the local stub `offline_fallback_page` in `source.rs`) are self-contained
  (no external fonts, scripts or images), support light and dark themes,
  `prefers-reduced-motion: reduce`, focus rings and `aria-live`.
- Token, shape and motion recipe reference — the local Material 3 Expressive
  skill (`.opencode/skills/`, not in the repository).

## License

MIT — see [LICENSE](LICENSE).
