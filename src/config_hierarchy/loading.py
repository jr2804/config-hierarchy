"""Read configuration files and merge their tables, keeping provenance."""

from __future__ import annotations

import os
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from . import _native
from .errors import HierarchyError


@dataclass(frozen=True)
class ConfigFile:
    """One parsed configuration file.

    A layer that does not come from a file carries the reserved origin path
    `<env:PREFIX>` or `<cli:NAME>`.
    """

    path: Path
    data: Mapping[str, Any]


@dataclass(frozen=True)
class TableEntry:
    """One named table and the file that defined it."""

    name: str
    body: Mapping[str, Any]
    path: Path


@dataclass(frozen=True)
class Duplicate:
    """A named table defined more than once; the first definition is kept."""

    name: str
    kept: TableEntry
    dropped: TableEntry


@dataclass(frozen=True)
class SingleEntry:
    """A single table and the file that defined it."""

    body: Mapping[str, Any]
    path: Path


@dataclass(frozen=True)
class Overridden:
    """One definition that lost to a higher-precedence one."""

    value: Any
    path: Path


@dataclass(frozen=True)
class Setting:
    """One value in the merged configuration and where it came from."""

    key: str
    value: Any
    path: Path
    overridden: tuple[Overridden, ...]


@dataclass(frozen=True)
class ResolvedPath:
    """One path value resolved against the file that declared it."""

    key: str
    value: Path
    path: Path | None
    resolved: bool


@dataclass(frozen=True)
class Overlay:
    """The deep-merged configuration plus the provenance of every value."""

    data: Mapping[str, Any]
    settings: tuple[Setting, ...]

    def resolve_paths(self, keys: Iterable[str]) -> dict[str, Path]:
        """The resolved paths of the given keys.

        A relative value is joined to the directory of the file that declared
        it; an absolute value is returned unchanged. Keys whose winning value
        is not a string are left out of the result.
        """
        return {entry.key: entry.value for entry in self.resolve_path_report(keys)}

    def resolve_path_report(self, keys: Iterable[str]) -> tuple[ResolvedPath, ...]:
        """One entry per key whose winning value is a string.

        `resolved` is `False` when the value was absolute or has no file to
        resolve against.
        """
        entries = _native.resolve_paths(
            [(setting.key, setting.value, setting.path) for setting in self.settings],
            list(keys),
        )
        return tuple(
            ResolvedPath(
                key=key,
                value=Path(value),
                path=Path(path) if path is not None else None,
                resolved=resolved,
            )
            for key, value, path, resolved in entries
        )


@dataclass(frozen=True)
class MergedConfig:
    """Every configuration file in precedence order (closest first)."""

    files: tuple[ConfigFile, ...]

    def tables(self, key: str) -> tuple[dict[str, TableEntry], tuple[Duplicate, ...]]:
        """Named tables from every file; duplicates are reported, never silently overridden."""
        try:
            entries, duplicates = _native.tables([(config.path, config.data) for config in self.files], key)
        except _native.NativeError as exc:
            raise HierarchyError(str(exc)) from exc
        merged = {name: TableEntry(name=name, body=body, path=path) for name, body, path in entries}
        reported = tuple(
            Duplicate(
                name=name,
                kept=TableEntry(name=name, body=kept_body, path=kept_path),
                dropped=TableEntry(name=name, body=dropped_body, path=dropped_path),
            )
            for name, (kept_body, kept_path), (dropped_body, dropped_path) in duplicates
        )
        return merged, reported

    def single(self, key: str) -> tuple[SingleEntry | None, tuple[SingleEntry, ...]]:
        """The closest definition of a single table, plus every overridden definition."""
        try:
            selected, overridden = _native.single([(config.path, config.data) for config in self.files], key)
        except _native.NativeError as exc:
            raise HierarchyError(str(exc)) from exc
        closest = SingleEntry(body=selected[0], path=selected[1]) if selected is not None else None
        rest = tuple(SingleEntry(body=body, path=path) for body, path in overridden)
        return closest, rest

    def overlay(self) -> Overlay:
        """Deep-merge every file, closest first, and report where each value came from.

        Tables merge key by key; for anything else the closest definition wins and every
        later one is reported in `Setting.overridden`.
        """
        data, settings = _native.overlay([(config.path, config.data) for config in self.files])
        return Overlay(
            data=data,
            settings=tuple(
                Setting(
                    key=key,
                    value=value,
                    path=path,
                    overridden=tuple(Overridden(value=overridden_value, path=overridden_path) for overridden_value, overridden_path in overridden),
                )
                for key, value, path, overridden in settings
            ),
        )


def load(
    paths: Sequence[Path],
    *,
    interpolate: bool = False,
    env: Mapping[str, str] | None = None,
    strict: bool = True,
) -> MergedConfig:
    """Read every TOML file, keeping the order it was given in.

    The first file has the highest precedence: a key that several files set keeps the
    value of the first one, and every later definition is reported as overridden.
    `load([a, b])` and `load([b, a])` therefore return different winners.

    With `interpolate=True`, the `${VAR}` placeholders of the string values are
    replaced by the value of the variable `VAR`, `${VAR:-default}` falls back to
    `default` when the variable is unset or empty, and `$${VAR}` is the literal
    `${VAR}`. The values come from `env`, or from the process environment when `env`
    is not given. With `strict`, a variable that is unset and has no default is an
    error that names the variable and the file; without it, the placeholder is left
    in place. Values are returned verbatim when `interpolate` is off.
    """
    values = None
    if interpolate:
        values = dict(os.environ if env is None else env)
    try:
        native_files = _native.load(list(paths), interpolate, values, strict)
    except _native.NativeError as exc:
        raise HierarchyError(str(exc)) from exc
    return MergedConfig(files=tuple(ConfigFile(path=path, data=data) for path, data in native_files))
