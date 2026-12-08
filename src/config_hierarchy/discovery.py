"""Find configuration files in a project, user and system hierarchy."""

from __future__ import annotations

import os
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from . import _native
from .errors import HierarchyError


@dataclass(frozen=True)
class Location:
    """One place the hierarchy looks, whether or not a file exists there."""

    path: Path
    scope: str
    local: bool
    dropin: bool


@dataclass(frozen=True)
class Hierarchy:
    """A mise-style layout: project files, project config, user config, system config.

    `project_dirs` and `user_dirs` are relative to the working directory and the
    home directory respectively; `system_dirs` are absolute. A scope may have
    several directories, searched in the order given; the first one is the target
    of `writable_location`. `project_files` are relative to the working directory
    and take precedence over every directory.

    Every shared file `name.toml` also has local variants that outrank it:
    `.name.local.toml`, `name.local.toml`, and the hidden `.name.toml`. Every
    configured file keeps its own group, so the variants of the first project
    file rank above the shared file of the second one.
    """

    project_dirs: tuple[Path, ...]
    user_dirs: tuple[Path, ...]
    project_files: tuple[str, ...] = ()
    system_dirs: tuple[Path, ...] = ()
    entry: str = "config.toml"
    dropins: str = "conf.d"
    search_parents: bool = False

    def locations(self, *, cwd: Path | None = None, home: Path | None = None) -> list[Location]:
        """Every candidate location, closest first, whether or not the file exists."""
        arguments = self._arguments(cwd, home)
        return [Location(path=path, scope=scope, local=local, dropin=dropin) for path, scope, local, dropin in _native.locations(*arguments)]

    def discover(self, *, cwd: Path | None = None, home: Path | None = None) -> list[Path]:
        """The existing files, closest first: project files, project config, user config, system config."""
        return _native.discover(*self._arguments(cwd, home))

    def expand(self, entries: Sequence[Path]) -> list[Path]:
        """Expand explicit files or directories, keeping their order."""
        try:
            return _native.expand(self.entry, self.dropins, list(entries))
        except _native.NativeError as exc:
            raise HierarchyError(str(exc)) from exc

    def writable_location(self, scope: str, *, cwd: Path | None = None, home: Path | None = None) -> Path | None:
        """The shared entry file of a scope: the file a write belongs in.

        The target is never a local variant and never a drop-in fragment. It is
        `None` when the scope is not part of the layout, and `None` for an
        unknown scope.
        """
        return _native.writable_location(*self._arguments(cwd, home), scope)

    @classmethod
    def for_app(
        cls,
        name: str,
        *,
        system_root: Path | None = Path("/etc"),
        project_files: tuple[str, ...] | None = None,
        search_parents: bool = True,
        xdg_config_home: Path | None = None,
        use_xdg: bool = True,
    ) -> Hierarchy:
        """The default layout for an application called `name`.

        Project and user config live in `.config/<name>/`, the machine-wide config in
        `<system_root>/<name>/`, and the project directory also holds `<name>.toml`
        and `.config/<name>.toml`.
        Parent directories are searched up to the filesystem root.

        `system_root=None` drops the machine-wide scope, and `search_parents=False`
        limits project discovery to the working directory.

        The user scope honours `XDG_CONFIG_HOME`: when it names an absolute path, the
        user config lives in `<XDG_CONFIG_HOME>/<name>/` instead of `~/.config/<name>/`.
        `xdg_config_home` forces that path, and `use_xdg=False` ignores the variable.
        """
        return cls(
            project_dirs=(Path(".config") / name,),
            user_dirs=(cls._user_dir(name, xdg_config_home, use_xdg),),
            project_files=(f"{name}.toml", f".config/{name}.toml") if project_files is None else project_files,
            system_dirs=() if system_root is None else (system_root / name,),
            search_parents=search_parents,
        )

    def _arguments(self, cwd: Path | None, home: Path | None) -> tuple[list[Path], list[Path], list[Path], list[str], str, str, bool, Path, Path]:
        return (
            list(self.project_dirs),
            list(self.user_dirs),
            list(self.system_dirs),
            list(self.project_files),
            self.entry,
            self.dropins,
            self.search_parents,
            cwd or Path.cwd(),
            home or Path.home(),
        )

    @staticmethod
    def _user_dir(name: str, xdg_config_home: Path | None, use_xdg: bool) -> Path:
        """The user scope directory, honouring the XDG config home."""
        if not use_xdg:
            return Path(".config") / name
        root = xdg_config_home
        if root is None:
            value = os.environ.get("XDG_CONFIG_HOME", "")
            if value:
                candidate = Path(value)
                root = candidate if candidate.is_absolute() else None
        return Path(".config") / name if root is None else root / name
