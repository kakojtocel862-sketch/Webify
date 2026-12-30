"""Webify MCP server (FastMCP).

Exposes Webify's Rust core to AI agents (Claude, Cursor, OpenCode, ...) so
they can build native apps from a website, HTML, a static site ZIP/folder or a
Google AI Studio / Vite source project, inspect saved projects, ship one-click
updates and verify that the runner templates are compiled in.

All work is delegated to the ``webify-cli`` binary from ``core-rust``
(JSON over stdin/stdout). Set ``WEBIFY_CLI`` to point at a specific binary,
or build it with::

    cargo build --release -p webify-core --bin webify-cli

Environment variables:
    WEBIFY_CLI         Path to the ``webify-cli`` binary (optional).
    WEBIFY_OUTPUT_DIR  Default folder for new builds (default: ~/Webify).
    WEBIFY_STORAGE_DIR Folder holding .webify/projects and signing keys
                       (default: same as the output folder).
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path
from typing import Any

from fastmcp import FastMCP

REPO_ROOT = Path(__file__).resolve().parent.parent

mcp = FastMCP(
    "Webify",
    instructions=(
        "Webify turns a website URL, HTML markup, a static site ZIP/folder or "
        "a Google AI Studio / Vite source project into native apps: APK for "
        "Android, EXE for Windows, ELF for Linux and .app for macOS. A regular "
        "ZIP/folder is treated as a ready static site (no Node.js needed); use "
        "source_kind='google_ai_studio' for an unbuilt Google AI Studio / Vite "
        "project, which needs Node.js and npm on the machine (no silent "
        "fallback). Use webify_build_app to create a new app (leave package_id "
        "empty to get a unique id and its own signing key), "
        "webify_list_projects and webify_update_project to ship updates in one "
        "click, and webify_check_templates to verify the runner templates "
        "before building."
    ),
)


# ---------------------------------------------------------------------------
# CLI plumbing
# ---------------------------------------------------------------------------


def _find_cli() -> str:
    """Locate the ``webify-cli`` binary."""
    override = os.environ.get("WEBIFY_CLI") or os.environ.get("WEBIFY_CORE_BIN")
    if override:
        candidate = Path(override).expanduser()
        if candidate.is_file():
            return str(candidate)
        found = shutil.which(override)
        if found:
            return found
        raise RuntimeError(
            f"WEBIFY_CLI points to '{override}', but that file does not exist."
        )

    found = shutil.which("webify-cli")
    if found:
        return found

    for relative in (
        "target/release/webify-cli",
        "target/debug/webify-cli",
        "target/release/webify-cli.exe",
        "target/debug/webify-cli.exe",
    ):
        candidate = REPO_ROOT / relative
        if candidate.is_file():
            return str(candidate)

    raise RuntimeError(
        "webify-cli binary not found. Build it from the repository root: "
        "`cargo build --release -p webify-core --bin webify-cli`, or set "
        "WEBIFY_CLI to the binary path."
    )


def _run_cli(
    args: list[str],
    payload: dict[str, Any] | None = None,
    timeout: int = 1800,
) -> dict[str, Any]:
    """Run a webify-cli command and return its parsed JSON response."""
    cli = _find_cli()
    stdin_text = (
        json.dumps(payload, ensure_ascii=False) if payload is not None else None
    )
    try:
        proc = subprocess.run(
            [cli, *args],
            input=stdin_text,
            text=True,
            capture_output=True,
            timeout=timeout,
            cwd=str(REPO_ROOT),
        )
    except subprocess.TimeoutExpired as exc:
        raise RuntimeError(
            f"webify-cli {' '.join(args)} timed out after {timeout} seconds."
        ) from exc
    except OSError as exc:
        raise RuntimeError(f"Could not start webify-cli at '{cli}': {exc}") from exc

    stdout = (proc.stdout or "").strip()
    stderr = (proc.stderr or "").strip()
    data: dict[str, Any] | None = None
    if stdout:
        try:
            parsed = json.loads(stdout)
            if isinstance(parsed, dict):
                data = parsed
        except json.JSONDecodeError:
            data = None

    if proc.returncode != 0 or data is None or data.get("ok") is False:
        message = str(data.get("error")) if data and data.get("error") else ""
        if not message:
            message = stderr or stdout or f"webify-cli exited with code {proc.returncode}"
        raise RuntimeError(f"Webify error: {message}")

    return data


# ---------------------------------------------------------------------------
# Path helpers
# ---------------------------------------------------------------------------


def _default_output_dir() -> Path:
    configured = os.environ.get("WEBIFY_OUTPUT_DIR") or os.environ.get(
        "WEBIFY_STORAGE_DIR"
    )
    if configured:
        return Path(configured).expanduser().resolve()
    return (Path.home() / "Webify").resolve()


def _resolve_output_dir(output_dir: str | None) -> Path:
    if output_dir and output_dir.strip():
        return Path(output_dir).expanduser().resolve()
    return _default_output_dir()


def _resolve_storage_dir(
    storage_dir: str | None, output_dir: str | None = None
) -> Path:
    if storage_dir and storage_dir.strip():
        return Path(storage_dir).expanduser().resolve()
    configured = os.environ.get("WEBIFY_STORAGE_DIR")
    if configured:
        return Path(configured).expanduser().resolve()
    if output_dir and output_dir.strip():
        # build_with_progress saves the project and the signing key in the
        # output folder, so that folder is the storage by default.
        return Path(output_dir).expanduser().resolve()
    return _default_output_dir()


def _normalise_platforms(platforms: list[str] | None) -> list[str] | None:
    if not platforms:
        return None
    normalised: list[str] = []
    for item in platforms:
        for part in str(item).split(","):
            name = part.strip().lower()
            if name and name not in normalised:
                normalised.append(name)
    return normalised or None


# ---------------------------------------------------------------------------
# Tools
# ---------------------------------------------------------------------------


@mcp.tool
def webify_build_app(
    app_name: str,
    source: str,
    source_kind: str = "auto",
    platforms: list[str] | None = None,
    output_dir: str | None = None,
    package_id: str | None = None,
    icon_path: str | None = None,
    pin_code: str = "",
    orientation: str = "auto",
    camera: bool = False,
    microphone: bool = False,
    geolocation: bool = False,
    notifications: bool = False,
    version_name: str | None = None,
    version_code: int | None = None,
    fullscreen: bool = False,
    allow_zoom: bool = False,
    pull_to_refresh: bool = True,
    allow_devtools: bool = False,
    theme_color: str | None = None,
    background_color: str | None = None,
    update_url: str | None = None,
    window_width: int | None = None,
    window_height: int | None = None,
    window_resizable: bool | None = None,
) -> dict[str, Any]:
    """Build native apps from a website, HTML, static site ZIP/folder or Google AI Studio/Vite source.

    Args:
        app_name: Display name of the app, e.g. "My Notes".
        source: Website URL, HTML markup, path to a .zip archive, path to a
            folder, or path to a Google AI Studio / Vite source (ZIP or folder
            with ``source_kind="google_ai_studio"``).
        source_kind: "url", "html", "zip", "folder", "google_ai_studio" or
            "auto" (detect from ``source``). Regular "zip"/"folder" sources are
            static-only and never run npm; "google_ai_studio" builds an unbuilt
            Vite project with Node.js and npm (or uses its ready dist/ if one
            already exists) and fails clearly when Node.js/npm are missing.
        platforms: Target platforms, any of "android", "windows", "linux",
            "macos". Defaults to all four.
        output_dir: Folder for the built files, signing key and project
            record (default: $WEBIFY_OUTPUT_DIR or ~/Webify).
        package_id: Android package id. Leave empty/None to get a unique
            generated id such as "org.myapp.k3f9q2"; each unique
            package id gets its own random signing key and certificate.
        icon_path: Optional path to a square PNG icon.
        pin_code: Optional 4-10 digit PIN lock code ("" disables it).
        orientation: Android orientation: "auto", "portrait" or "landscape".
        camera: Request camera permission inside the built app.
        microphone: Request microphone permission.
        geolocation: Request geolocation permission.
        notifications: Request notifications permission.
        version_name: Version name, defaults to "1.0.0".
        version_code: Integer version code, defaults to 1.
        fullscreen: Launch in fullscreen mode.
        allow_zoom: Allow pinch zoom.
        pull_to_refresh: Enable pull-to-refresh in local (HTML/ZIP/folder)
            mode.
        allow_devtools: Allow web inspector / devtools.
        theme_color: Theme colour as "#RRGGBB".
        background_color: Background colour as "#RRGGBB".
        update_url: URL of the update manifest (webify-update.json) for the
            built app's in-app updater.
        window_width: Desktop window width (default 1280).
        window_height: Desktop window height (default 800).
        window_resizable: Whether desktop windows can be resized.

    Returns:
        JSON dict with ``package_id``, ``version_name``, ``version_code``,
        ``artifacts`` (files with sizes), ``warnings`` and the saved
        ``project`` record (including whether its signing key is stored).
    """
    out_dir = _resolve_output_dir(output_dir)
    payload: dict[str, Any] = {
        "app_name": app_name,
        "source": source,
        "source_kind": source_kind or "auto",
        "platforms": _normalise_platforms(platforms),
        "package_id": package_id,
        "icon_path": icon_path,
        "pin_code": pin_code,
        "orientation": orientation,
        "camera": camera,
        "microphone": microphone,
        "geolocation": geolocation,
        "notifications": notifications,
        "version_name": version_name,
        "version_code": version_code,
        "fullscreen": fullscreen,
        "allow_zoom": allow_zoom,
        "pull_to_refresh": pull_to_refresh,
        "allow_devtools": allow_devtools,
        "theme_color": theme_color,
        "background_color": background_color,
        "update_url": update_url,
        "window_width": window_width,
        "window_height": window_height,
        "window_resizable": window_resizable,
    }
    payload = {key: value for key, value in payload.items() if value is not None}

    result = _run_cli(["build", "--output", str(out_dir)], payload=payload)
    result["output_dir"] = str(out_dir)
    return result


@mcp.tool
def webify_list_projects(storage_dir: str | None = None) -> dict[str, Any]:
    """List saved Webify projects and their versions.

    Args:
        storage_dir: Folder that holds ``.webify/projects`` and
            ``.webify/keys`` (default: $WEBIFY_STORAGE_DIR, else
            $WEBIFY_OUTPUT_DIR, else ~/Webify).

    Returns:
        JSON dict with ``count`` and ``projects``; each project includes its
        build request (app name, package_id, version_name, version_code,
        source, platforms), artifacts of the last build, timestamps and
        ``has_signing_key``.
    """
    storage = _resolve_storage_dir(storage_dir)
    return _run_cli(["list", "--storage", str(storage)])


@mcp.tool
def webify_update_project(
    package_id: str,
    storage_dir: str | None = None,
    output_dir: str | None = None,
    platforms: list[str] | None = None,
    version_name: str | None = None,
) -> dict[str, Any]:
    """One-click update of a saved project.

    Increments ``version_code`` by 1 and bumps the patch version
    (1.0.0 -> 1.0.1), keeps the package id and reuses the stored signing key
    so the new APK installs over the previous version.

    Args:
        package_id: Package id of the saved project (see
            webify_list_projects).
        storage_dir: Folder with the saved project and its signing key
            (default: $WEBIFY_STORAGE_DIR or ~/Webify).
        output_dir: Folder for the updated build. Defaults to the project's
            last output folder. Signing keys are copied there automatically.
        platforms: Optional list of platforms to build this update for
            (any of "android", "windows", "linux", "macos"); defaults to the
            platforms saved in the project.
        version_name: Optional explicit version name; otherwise the patch
            version is bumped automatically.

    Returns:
        JSON dict with the new ``version_name`` / ``version_code``, artifacts,
        warnings, ``previous_version_name`` / ``previous_version_code`` and
        the updated ``project`` record.
    """
    storage = _resolve_storage_dir(storage_dir)
    args = ["update", "--storage", str(storage), "--package-id", package_id]
    if output_dir and output_dir.strip():
        args += ["--output", str(Path(output_dir).expanduser().resolve())]
    normalised = _normalise_platforms(platforms)
    if normalised:
        args += ["--platforms", ",".join(normalised)]
    if version_name and version_name.strip():
        args += ["--version-name", version_name.strip()]
    return _run_cli(args)


@mcp.tool
def webify_check_templates() -> dict[str, Any]:
    """Check that the compiled runner templates are available in the core.

    Verifies ``base_template.apk`` (Android), ``runner-win.exe`` (Windows),
    ``runner-linux`` (Linux) and ``runner-macos`` (macOS).

    Returns:
        JSON dict with ``complete`` (bool), ``templates`` (per platform),
        ``files`` (file names and presence) and a human-readable ``message``
        explaining how to build missing templates.
    """
    return _run_cli(["templates"])


@mcp.tool
def webify_list_plugins(storage_dir: str | None = None) -> dict[str, Any]:
    """List Webify HTML-injection plugins.

    Built-in plugins are ``ai-studio-fixer`` (fixes Google AI Studio exports
    on mobile WebView) and ``eruda-devtools`` (embedded Eruda mobile devtools).
    User plugins are installed from ZIP archives with ``plugin.json`` into
    ``<storage_dir>/.webify/plugins`` and are injected into the entry HTML
    during the next build when enabled.

    Args:
        storage_dir: Folder holding ``.webify/plugins`` (default:
            $WEBIFY_STORAGE_DIR or ~/Webify).

    Returns:
        JSON dict with ``count``, ``plugins`` (each with ``id``, ``name``,
        ``version``, ``description``, ``author``, ``enabled``, ``builtin``,
        ``has_css``, ``has_js``) and ``plugins_dir``.
    """
    storage = _resolve_storage_dir(storage_dir)
    return _run_cli(["plugins", "--storage", str(storage)])


@mcp.tool
def webify_install_plugin(
    zip_path: str, storage_dir: str | None = None
) -> dict[str, Any]:
    """Install a Webify plugin from a ZIP archive containing ``plugin.json``.

    ``plugin.json`` may sit in the archive root or inside a single top-level
    folder. Supported fields: ``id`` (a-z, 0-9, ``-``, ``_``), ``name``,
    ``version``, ``description``, ``author``, ``css``, ``js``, ``settings``.
    The plugin is enabled automatically after installation.

    Args:
        zip_path: Path to the plugin ZIP archive.
        storage_dir: Folder holding ``.webify/plugins`` (default:
            $WEBIFY_STORAGE_DIR or ~/Webify).

    Returns:
        JSON dict with ``installed: true`` and the installed ``plugin``.
    """
    if not zip_path or not zip_path.strip():
        raise RuntimeError("zip_path must point to a plugin ZIP archive")
    storage = _resolve_storage_dir(storage_dir)
    archive = str(Path(zip_path).expanduser().resolve())
    return _run_cli(
        ["plugin-install", "--storage", str(storage), "--zip", archive]
    )


@mcp.tool
def webify_toggle_plugin(
    plugin_id: str,
    enabled: bool,
    storage_dir: str | None = None,
) -> dict[str, Any]:
    """Enable or disable an installed Webify plugin.

    Enabled plugins are injected into the entry HTML (CSS before ``</head>``,
    settings + JS before ``</body>``) on the next build.

    Args:
        plugin_id: Plugin id from webify_list_plugins.
        enabled: True to enable, False to disable.
        storage_dir: Folder holding ``.webify/plugins`` (default:
            $WEBIFY_STORAGE_DIR or ~/Webify).

    Returns:
        JSON dict with the updated ``plugin`` record.
    """
    if not plugin_id or not plugin_id.strip():
        raise RuntimeError("plugin_id is required")
    storage = _resolve_storage_dir(storage_dir)
    return _run_cli(
        [
            "plugin-toggle",
            "--storage",
            str(storage),
            "--id",
            plugin_id.strip(),
            "--enabled",
            "true" if enabled else "false",
        ]
    )


@mcp.tool
def webify_remove_plugin(
    plugin_id: str, storage_dir: str | None = None
) -> dict[str, Any]:
    """Remove a user-installed Webify plugin (built-in plugins cannot be removed).

    Args:
        plugin_id: Plugin id from webify_list_plugins.
        storage_dir: Folder holding ``.webify/plugins`` (default:
            $WEBIFY_STORAGE_DIR or ~/Webify).

    Returns:
        JSON dict with ``removed`` set to the plugin id.
    """
    if not plugin_id or not plugin_id.strip():
        raise RuntimeError("plugin_id is required")
    storage = _resolve_storage_dir(storage_dir)
    return _run_cli(
        ["plugin-remove", "--storage", str(storage), "--id", plugin_id.strip()]
    )


def main() -> None:
    """Entry point for ``webify-mcp`` and ``python server.py``."""
    mcp.run()


if __name__ == "__main__":
    main()
