"""Type stubs for the native PyO3 extension."""

from collections.abc import Mapping, Sequence
from os import PathLike
from pathlib import Path
from typing import Any

type StrPath = str | PathLike[str]

class NativeError(Exception): ...

class NativeUnresolvedVariable(NativeError):
    variable: str
    path: str

class NativeUnsupportedFormat(NativeError):
    extension: str
    path: str

def discover(
    project_dirs: Sequence[StrPath],
    user_dirs: Sequence[StrPath],
    system_dirs: Sequence[StrPath],
    project_files: Sequence[str],
    entry: str,
    dropins: str,
    search_parents: bool,
    cwd: StrPath,
    home: StrPath,
) -> list[Path]: ...
def locations(
    project_dirs: Sequence[StrPath],
    user_dirs: Sequence[StrPath],
    system_dirs: Sequence[StrPath],
    project_files: Sequence[str],
    entry: str,
    dropins: str,
    search_parents: bool,
    cwd: StrPath,
    home: StrPath,
) -> list[tuple[Path, str, bool, bool]]: ...
def expand(entry: str, dropins: str, entries: Sequence[StrPath]) -> list[Path]: ...
def load(
    paths: Sequence[StrPath],
    interpolate: bool = ...,
    env: Mapping[str, str] | None = ...,
    strict: bool = ...,
) -> list[tuple[Path, dict[str, Any]]]: ...
def tables(
    files: Sequence[tuple[StrPath, Mapping[str, Any]]],
    key: str,
) -> tuple[
    list[tuple[str, dict[str, Any], Path]],
    list[tuple[str, tuple[dict[str, Any], Path], tuple[dict[str, Any], Path]]],
]: ...
def single(
    files: Sequence[tuple[StrPath, Mapping[str, Any]]],
    key: str,
) -> tuple[
    tuple[dict[str, Any], Path] | None,
    list[tuple[dict[str, Any], Path]],
]: ...
def overlay(
    files: Sequence[tuple[StrPath, Mapping[str, Any]]],
) -> tuple[
    dict[str, Any],
    list[tuple[str, Any, Path, list[tuple[Any, Path]]]],
]: ...
def resolve_paths(
    settings: Sequence[tuple[str, Any, Path]],
    keys: Sequence[str],
) -> list[tuple[str, str, str | None, bool]]: ...
def writable_location(
    project_dirs: Sequence[StrPath],
    user_dirs: Sequence[StrPath],
    system_dirs: Sequence[StrPath],
    project_files: Sequence[str],
    entry: str,
    dropins: str,
    search_parents: bool,
    cwd: StrPath,
    home: StrPath,
    scope: str,
) -> Path | None: ...
