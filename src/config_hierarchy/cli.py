"""Report which configuration files an application finds and what they set."""

from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import replace
from pathlib import Path
from typing import Annotated, Any

from cyclopts import App, Parameter

from . import __version__
from .discovery import Hierarchy, Location
from .errors import HierarchyError
from .layers import dotted_keys, env_layer
from .loading import ConfigFile, MergedConfig, Setting, load

app = App(
    name="config-hierarchy",
    version=__version__,
    help="Inspect a layered TOML configuration hierarchy.",
)


def main(argv: Sequence[str] | None = None) -> int:
    """Run the command line and return the process exit code."""
    result = app(argv, result_action="return_value")
    return int(result) if result is not None else 0


@app.command(name="doctor", alias="check")
def doctor(
    *,
    name: str,
    cwd: Path | None = None,
    home: Path | None = None,
    system_root: Path = Path("/etc"),
    project_file: Annotated[list[str] | None, Parameter(name="--project-file", negative_iterable=())] = None,
    entry: str = "config.toml",
    dropins: str = "conf.d",
    parents: Annotated[bool, Parameter(negative="--no-parents")] = True,
    env_prefix: Annotated[str | None, Parameter(name="--env-prefix")] = None,
    json_output: Annotated[bool, Parameter(name="--json")] = False,
) -> int:
    """List the config files an application finds and the values they set."""
    # The default project file stays in the report; the explicitly requested
    # files come first, because the first file has the highest precedence.
    default_files = (f"{name}.toml",)
    project_files = (*project_file, *default_files) if project_file else default_files
    hierarchy = replace(
        Hierarchy.for_app(
            name,
            system_root=system_root,
            project_files=project_files,
        ),
        entry=entry,
        dropins=dropins,
        search_parents=parents,
    )
    cwd_path = cwd or Path.cwd()
    home_path = home or Path.home()
    locations = hierarchy.locations(cwd=cwd_path, home=home_path)
    layers = env_layer(env_prefix) if env_prefix else ()
    files: list[ConfigFile] = []
    problems: list[dict[str, str]] = []
    for location in locations:
        if not location.path.is_file():
            continue
        try:
            files.extend(load([location.path]).files)
        except HierarchyError as exc:
            problems.append({"path": str(location.path), "error": str(exc)})
    files = [*layers, *files]
    overlay = MergedConfig(files=tuple(files)).overlay()
    report = {
        "name": name,
        "cwd": str(cwd_path),
        "home": str(home_path),
        "project_dirs": [str(cwd_path / path) for path in hierarchy.project_dirs],
        "user_dirs": [str(home_path / path) for path in hierarchy.user_dirs],
        "system_dirs": [str(path) for path in hierarchy.system_dirs],
        "search_parents": hierarchy.search_parents,
        "files": [location_report(location) for location in locations],
        "layers": [layer_report(layer) for layer in layers],
        "settings": [setting_report(setting) for setting in overlay.settings],
        "writable": writable_report(hierarchy, cwd_path, home_path),
        "problems": problems,
    }
    if json_output:
        print(json.dumps(report, default=str, indent=2))
    else:
        print_text(report)
    return 1 if problems else 0


def location_report(location: Location) -> dict[str, Any]:
    """One candidate location as a JSON-friendly mapping."""
    return {
        "path": str(location.path),
        "scope": location.scope,
        "local": location.local,
        "dropin": location.dropin,
        "exists": location.path.is_file(),
    }


def setting_report(setting: Setting) -> dict[str, Any]:
    """One merged value and everything it overrode, as a JSON-friendly mapping."""
    return {
        "key": setting.key,
        "value": setting.value,
        "path": str(setting.path),
        "overridden": [{"value": entry.value, "path": str(entry.path)} for entry in setting.overridden],
    }


def layer_report(layer: ConfigFile) -> dict[str, Any]:
    """One layer and the keys it contributes, as a JSON-friendly mapping."""
    return {"origin": str(layer.path), "keys": sorted(dotted_keys(layer.data))}


def writable_report(hierarchy: Hierarchy, cwd: Path, home: Path) -> dict[str, str | None]:
    """The file a write belongs in, per scope."""
    report: dict[str, str | None] = {}
    for scope in ("project", "user", "system"):
        path = hierarchy.writable_location(scope, cwd=cwd, home=home)
        report[scope] = str(path) if path is not None else None
    return report


def print_text(report: dict[str, Any]) -> None:
    """Print the report for humans."""
    print(f"config-hierarchy doctor: {report['name']}")
    print(f"  cwd:        {report['cwd']}")
    print(f"  home:       {report['home']}")
    print(f"  project dirs: {', '.join(report['project_dirs']) or '(none)'}")
    print(f"  user dirs:    {', '.join(report['user_dirs']) or '(none)'}")
    print(f"  system dirs:  {', '.join(report['system_dirs']) or '(none)'}")
    print(f"  parents:    {'yes' if report['search_parents'] else 'no'}")
    print()
    print("write targets:")
    for scope, path in report["writable"].items():
        print(f"  {scope}: {path or '(none)'}")
    found = [entry for entry in report["files"] if entry["exists"]]
    missing = [entry for entry in report["files"] if not entry["exists"]]
    print()
    print("config files (closest first):")
    if not found:
        print("  (none found)")
    for index, entry in enumerate(found, start=1):
        print(f"  {index}. {describe(entry)}")
    if report["layers"]:
        print()
        print("layers:")
        for layer in report["layers"]:
            print(f"  {layer['origin']}: {', '.join(layer['keys'])}")
    if missing:
        print(f"searched but not found: {len(missing)} candidate location(s) (use --json for paths)")
    print()
    print("settings:")
    if not report["settings"]:
        print("  (none)")
    for setting in report["settings"]:
        print(f"  {setting['key']} = {setting['value']!r}  (from {setting['path']})")
        for entry in setting["overridden"]:
            print(f"      overrides {entry['value']!r} from {entry['path']}")
    if report["problems"]:
        print()
        print("problems:")
        for problem in report["problems"]:
            print(f"  - {problem['path']}: {problem['error']}")


def describe(entry: dict[str, Any]) -> str:
    """A one-line description of a candidate location."""
    kind = "drop-in" if entry["dropin"] else "local" if entry["local"] else "shared"
    return f"[{entry['scope']} {kind}] {entry['path']}"
