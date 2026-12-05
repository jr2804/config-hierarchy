"""Find configuration files in a project and global hierarchy."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

from .errors import HierarchyError


@dataclass(frozen=True)
class Hierarchy:
    """A mise-style layout: project files, project config, then the global ones.

    `project_dir` and `home_dir` are relative to the working directory and the
    home directory respectively. `project_files` are relative to the working
    directory and take precedence over everything else.
    """

    project_dir: Path
    home_dir: Path
    project_files: tuple[str, ...] = ()
    entry: str = "config.toml"
    dropins: str = "conf.d"

    def discover(self, *, cwd: Path | None = None, home: Path | None = None) -> list[Path]:
        """The existing files, closest first: project files, project entry, drop-ins, global ones."""
        base = cwd or Path.cwd()
        home_ = home or Path.home()
        project = base / self.project_dir
        global_ = home_ / self.home_dir
        candidates = [base / name for name in self.project_files]
        candidates.append(project / self.entry)
        candidates.extend(_dropins(project, self.dropins))
        candidates.append(global_ / self.entry)
        candidates.extend(_dropins(global_, self.dropins))
        return [path for path in candidates if path.is_file()]

    def expand(self, entries: Sequence[Path]) -> list[Path]:
        """Expand explicit files or directories, keeping their order."""
        files: list[Path] = []
        for entry in entries:
            if entry.is_dir():
                main = entry / self.entry
                if main.is_file():
                    files.append(main)
                files.extend(sorted(path for path in entry.glob("*.toml") if path != main))
                files.extend(_dropins(entry, self.dropins))
            elif entry.is_file():
                files.append(entry)
            else:
                raise HierarchyError(f"config path does not exist: {entry}")
        return list(dict.fromkeys(files))


def _dropins(directory: Path, name: str) -> list[Path]:
    dropins = directory / name
    return sorted(dropins.glob("*.toml")) if dropins.is_dir() else []
