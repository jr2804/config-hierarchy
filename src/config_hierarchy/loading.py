"""Read configuration files and merge their tables, keeping provenance."""

from __future__ import annotations

import tomllib
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .errors import HierarchyError


@dataclass(frozen=True)
class ConfigFile:
    """One parsed configuration file."""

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
class MergedConfig:
    """Every configuration file in precedence order (closest first)."""

    files: tuple[ConfigFile, ...]

    def tables(self, key: str) -> tuple[dict[str, TableEntry], tuple[Duplicate, ...]]:
        """Named tables from every file; duplicates are reported, never silently overridden."""
        merged: dict[str, TableEntry] = {}
        duplicates: list[Duplicate] = []
        for config in self.files:
            for name, body in _section(config, key).items():
                if not isinstance(body, dict):
                    raise HierarchyError(f"{config.path}: {key}.{name} must be a table")
                entry = TableEntry(name=name, body=body, path=config.path)
                if name in merged:
                    duplicates.append(Duplicate(name=name, kept=merged[name], dropped=entry))
                else:
                    merged[name] = entry
        return merged, tuple(duplicates)

    def single(self, key: str) -> tuple[SingleEntry | None, tuple[SingleEntry, ...]]:
        """The closest definition of a single table, plus every overridden definition."""
        selected: SingleEntry | None = None
        overridden: list[SingleEntry] = []
        for config in self.files:
            if key not in config.data:
                continue
            body = config.data[key]
            if not isinstance(body, dict):
                raise HierarchyError(f"{config.path}: [{key}] must be a table")
            entry = SingleEntry(body=body, path=config.path)
            if selected is None:
                selected = entry
            else:
                overridden.append(entry)
        return selected, tuple(overridden)


def load(paths: Sequence[Path]) -> MergedConfig:
    """Read every TOML file, keeping the order it was given in."""
    files: list[ConfigFile] = []
    for path in paths:
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as exc:
            raise HierarchyError(f"cannot read {path}: {exc}") from exc
        try:
            data = tomllib.loads(text)
        except tomllib.TOMLDecodeError as exc:
            raise HierarchyError(f"{path}: {exc}") from exc
        files.append(ConfigFile(path=path, data=data))
    return MergedConfig(files=tuple(files))


def _section(config: ConfigFile, key: str) -> Mapping[str, Any]:
    value = config.data.get(key, {})
    if not isinstance(value, dict):
        raise HierarchyError(f"{config.path}: [{key}] must be a table")
    return value
