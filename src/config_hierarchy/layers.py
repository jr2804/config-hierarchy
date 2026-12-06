"""Layers that are not files: environment variables and command-line overrides.

The library reads files. A layer that does not come from a file is built here
and merged like any other layer, with a reserved origin path that says where
the values came from: `<env:PREFIX>` for an environment layer and `<cli:NAME>`
for a command-line layer.
"""

from __future__ import annotations

import os
from collections.abc import Mapping
from pathlib import Path
from typing import Any

from .loading import ConfigFile


def env_layer(
    prefix: str,
    *,
    delimiter: str = "__",
    env: Mapping[str, str] | None = None,
    aliases: Mapping[str, str] | None = None,
) -> tuple[ConfigFile, ...]:
    """One layer built from the environment variables that carry `prefix`.

    `APP_ROUTING__PREFERENCE=quality` becomes `{"routing": {"preference":
    "quality"}}`: the prefix is stripped, the delimiter splits the nesting and
    every segment is lower-cased. `aliases` maps a leaf name to the dotted path
    the value belongs under.

    The values come from `env`, or from the process environment when `env` is
    not given.
    """
    values = os.environ if env is None else env
    data: dict[str, Any] = {}
    for name, value in values.items():
        if not name.startswith(prefix):
            continue
        remainder = name[len(prefix) :]
        segments = [segment.lower() for segment in remainder.split(delimiter) if segment]
        if not segments:
            continue
        alias = aliases.get(segments[-1]) if aliases else None
        if alias:
            segments = [segment for segment in alias.split(".") if segment]
            if not segments:
                continue
        assign(data, segments, value)
    if not data:
        return ()
    return (ConfigFile(path=env_origin(prefix), data=data),)


def env_origin(prefix: str) -> Path:
    """The reserved origin path of an environment layer."""
    return Path(f"<env:{prefix}>")


def cli_layer(name: str, values: Mapping[str, Any]) -> tuple[ConfigFile, ...]:
    """One layer built from the command-line overrides.

    The keys may be dotted: `{"routing.preference": "quality"}` becomes
    `{"routing": {"preference": "quality"}}`.
    """
    data: dict[str, Any] = {}
    for key, value in values.items():
        segments = [segment for segment in key.split(".") if segment]
        if not segments:
            continue
        assign(data, segments, value)
    if not data:
        return ()
    return (ConfigFile(path=cli_origin(name), data=data),)


def cli_origin(name: str) -> Path:
    """The reserved origin path of a command-line layer."""
    return Path(f"<cli:{name}>")


def assign(data: dict[str, Any], segments: list[str], value: Any) -> None:
    """Put a value under the given segments, creating the tables on the way."""
    current = data
    for segment in segments[:-1]:
        existing = current.get(segment)
        if not isinstance(existing, dict):
            existing = {}
            current[segment] = existing
        current = existing
    current[segments[-1]] = value


def dotted_keys(data: Mapping[str, Any]) -> list[str]:
    """The dotted key paths of a nested table."""
    keys: list[str] = []
    for name, value in data.items():
        if isinstance(value, dict):
            keys.extend(f"{name}.{key}" for key in dotted_keys(value))
        else:
            keys.append(name)
    return keys
