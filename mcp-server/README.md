# Webify MCP server

A [FastMCP](https://gofastmcp.com) server that lets AI agents (Claude, Cursor,
OpenCode, …) build and update native apps with **Webify** — APK for Android,
EXE for Windows, ELF for Linux and `.app` for macOS — straight from a website
URL, HTML markup, a static site ZIP/folder or a Google AI Studio / Vite source
project.

The server is a thin Python layer: every tool calls the `webify-cli` binary
from `core-rust` (JSON over stdin/stdout), so the same Rust core builds the
apps, stores signing keys and keeps project history.

## Prerequisites

1. **Build the CLI** (Rust 1.97+, the workspace `rust-version`):

   ```bash
   cargo build --release -p webify-core --bin webify-cli
   ```

   The binary appears at `target/release/webify-cli` (or
   `target/release/webify-cli.exe` on Windows).

   > The full build needs the compiled runner templates (`base_template.apk`,
   > `runner-win.exe`, `runner-linux`, `runner-macos`) embedded into the core —
   > CI builds them from `.github/workflows/build.yml`. Run
   > `webify-cli templates` (or the `webify_check_templates` tool) to see which
   > templates are available.

2. **Install the MCP server** with [uv](https://docs.astral.sh/uv/) (recommended)
   or pip:

   ```bash
   uv pip install -e ./mcp-server
   # or
   python3 -m pip install -e ./mcp-server
   ```

   This installs the `fastmcp` dependency and the `webify-mcp` entry point.

## Configuration

Add the server to your MCP client. The CLI is found automatically in
`PATH`, in `target/release/` and `target/debug/` of the repository, or via the
`WEBIFY_CLI` environment variable.

### OpenCode (`opencode.json`)

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "webify": {
      "type": "local",
      "command": ["webify-mcp"],
      "environment": {
        "WEBIFY_OUTPUT_DIR": "/home/you/Webify",
        "WEBIFY_CLI": "/path/to/Webify/target/release/webify-cli"
      },
      "enabled": true
    }
  }
}
```

### Claude Desktop (`claude_desktop_config.json`)

```json
{
  "mcpServers": {
    "webify": {
      "command": "python3",
      "args": ["/path/to/Webify/mcp-server/server.py"],
      "env": {
        "WEBIFY_CLI": "/path/to/Webify/target/release/webify-cli",
        "WEBIFY_OUTPUT_DIR": "/home/you/Webify"
      }
    }
  }
}
```

### Cursor (`.cursor/mcp.json`)

```json
{
  "mcpServers": {
    "webify": {
      "command": "webify-mcp",
      "env": {
        "WEBIFY_OUTPUT_DIR": "/home/you/Webify"
      }
    }
  }
}
```

Run the server by hand to debug it: `python3 mcp-server/server.py` (stdio
transport) or `webify-mcp` after installation.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `WEBIFY_CLI` | Path to the `webify-cli` binary (overrides auto-detection). `WEBIFY_CORE_BIN` is accepted as a fallback alias. |
| `WEBIFY_OUTPUT_DIR` | Default folder for new builds (default: `~/Webify`). |
| `WEBIFY_STORAGE_DIR` | Folder holding `.webify/projects` and `.webify/keys` for `webify_list_projects` / `webify_update_project` (default: same as the output folder). |

## Tools

### `webify_build_app`

Builds an app from a URL, HTML markup, static site ZIP/folder or Google AI
Studio / Vite source for any selection of `android`, `windows`, `linux`,
`macos`.

| Parameter | Default | Notes |
| --- | --- | --- |
| `app_name` | required | Display name of the app. |
| `source` | required | `https://…`, HTML string, path to `.zip`, path to a folder, or path to a Google AI Studio / Vite project (ZIP or folder). |
| `source_kind` | `"auto"` | `url`, `html`, `zip`, `folder`, `google_ai_studio` or `auto`. `zip`/`folder` are static-only and never run npm; use `google_ai_studio` for an unbuilt Vite/AI Studio project. |
| `platforms` | all four | e.g. `["android", "windows"]`. |
| `output_dir` | `$WEBIFY_OUTPUT_DIR` / `~/Webify` | Built files, signing key and project record live here. |
| `package_id` | generated | Leave empty to get a unique id like `org.myapp.k3f9q2`. Each unique id gets its own random ECDSA P-256 key and self-signed certificate (`CN=<package_id>`, random serial number). |
| `icon_path` | none | Square PNG icon. |
| `pin_code` | `""` | 4–10 digit PIN lock; empty disables it. |
| `orientation` | `"auto"` | `auto`, `portrait` or `landscape` for Android. |
| `camera`, `microphone`, `geolocation`, `notifications` | `false` | Runtime permissions requested by the built app. |
| `version_name`, `version_code` | `"1.0.0"`, `1` | Initial version. |
| `fullscreen`, `allow_zoom`, `pull_to_refresh`, `allow_devtools` | `false`, `false`, `true`, `false` | WebView behaviour. |
| `theme_color`, `background_color` | Webify palette | `#RRGGBB`. |
| `update_url` | none | Where the built app fetches `webify-update.json`. |
| `window_width`, `window_height`, `window_resizable` | `1280`, `800`, `true` | Desktop window. |

**Node.js requirement:** `google_ai_studio` uses an existing ready
`dist/`/`build/`/`out/` build if present; otherwise it runs `npm install` and
Vite with the system/portable Node.js on desktop (or the bundled Node.js Mobile
runtime on Android) and fails clearly if Node.js/npm are unavailable. Regular
ZIP/folder sources never invoke Node.js.

Returns `package_id`, `version_name`, `version_code`, `output_dir`,
`artifacts` (path, size, display name per platform), `warnings`, `config` and
the saved `project`.

### `webify_list_projects`

`webify_list_projects(storage_dir?)` returns every saved project, newest
first, with its build request, versions, last artifacts, timestamp and whether
its signing key is stored (`has_signing_key`).

### `webify_update_project`

`webify_update_project(package_id, storage_dir?, output_dir?, platforms?, version_name?)`
updates a saved project in one click: `version_code + 1`, patch version bump
(`1.0.0 → 1.0.1`), the same `package_id` and the stored signing key (copied to
`output_dir` if it differs from the storage folder), so the new APK installs
over the old one. Optionally restrict `platforms` for this build.

### `webify_check_templates`

`webify_check_templates()` reports whether `base_template.apk`,
`runner-win.exe`, `runner-linux` and `runner-macos` are compiled into the
core, with a hint on how to build the missing ones.

## Example prompts

- “Build an Android APK called *My Notes* from https://notes.example.com and
  save it to `~/Webify`.”
- “Turn this HTML into a Windows and Linux app with a 1234 PIN.”
- “List my Webify projects.”
- “Ship an update for `org.mynotes.k3f9q2` for Android only.”
- “Are all Webify runner templates available?”

## Protocol details

`webify-cli` speaks JSON: requests for `build` are passed on stdin (or via
`--request <file>`), responses are printed on stdout as `{"ok": true, ...}` (or
`{"ok": false, "error": …}` with exit code 1). Progress goes to stderr. You can
use the CLI directly from shell scripts without the MCP layer:

| Command | Purpose |
| --- | --- |
| `webify-cli version` | Core version (`app_version()`). |
| `webify-cli templates` | Embedded templates: `templates`, `complete`, `missing`, `files`, `message`. Aliases: `check-templates`, `check_templates`. |
| `webify-cli defaults [--app-name <name>]` | A `BuildRequest` JSON skeleton with default values (`{"ok": true, "request": {…}}`). Alias: `new-request`. |
| `webify-cli build --output <dir> [--request <file\|->]` | Builds from a JSON request on stdin/file; returns `package_id`, `app_name`, `version_name`, `version_code`, `output_dir`, `artifacts`, `warnings`, `config`, `project`. |
| `webify-cli list --storage <dir>` | Saved projects (`storage_dir`, `count`, `projects`). Alias: `projects`. |
| `webify-cli update --storage <dir> --package-id <id> [--output <dir>] [--platforms android,windows,…] [--version-name X]` | Updates a project: `version_code + 1`, patch version, same `package_id`; signing keys are synced from `<storage>/.webify/keys` into `output_dir` (defaults to the project's last output folder, then to `storage`). |
| `webify-cli help` | Prints the usage text (`--help`, `-h`). |

```bash
echo '{"app_name":"Demo","source":"https://example.com","platforms":["android"]}' \
  | webify-cli build --output ~/Webify
webify-cli list --storage ~/Webify
webify-cli update --storage ~/Webify --package-id org.demo.k3f9q2 \
  --platforms android --version-name 1.0.2
webify-cli defaults --app-name Demo
webify-cli templates
```

Paths in the `build` request can be relative to the repository root (the MCP
server runs the CLI with `cwd` set to the repository root).
