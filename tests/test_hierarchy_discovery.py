"""Tests for discovering and expanding configuration paths."""

from __future__ import annotations

from pathlib import Path

import pytest

from config_hierarchy import Hierarchy, HierarchyError

LAYOUT = Hierarchy(
    project_dir=Path(".config") / "demo",
    home_dir=Path(".config") / "demo",
    project_files=("demo.local.toml", ".demo.toml"),
)


def write(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("", encoding="utf-8", newline="\n")
    return path


def test_discover_order(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    local = write(cwd / "demo.local.toml")
    dot = write(cwd / ".demo.toml")
    main = write(cwd / ".config" / "demo" / "config.toml")
    conf_b = write(cwd / ".config" / "demo" / "conf.d" / "b.toml")
    conf_a = write(cwd / ".config" / "demo" / "conf.d" / "a.toml")
    global_main = write(home / ".config" / "demo" / "config.toml")
    global_conf = write(home / ".config" / "demo" / "conf.d" / "x.toml")
    assert LAYOUT.discover(cwd=cwd, home=home) == [local, dot, main, conf_a, conf_b, global_main, global_conf]


def test_discover_skips_missing_files(tmp_path: Path) -> None:
    assert LAYOUT.discover(cwd=tmp_path / "project", home=tmp_path / "home") == []


def test_discover_ignores_non_toml_dropins(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    write(cwd / ".config" / "demo" / "conf.d" / "10-a.toml")
    (cwd / ".config" / "demo" / "conf.d" / "notes.txt").write_text("x", encoding="utf-8", newline="\n")
    assert LAYOUT.discover(cwd=cwd, home=tmp_path / "home") == [cwd / ".config" / "demo" / "conf.d" / "10-a.toml"]


def test_expand_file(tmp_path: Path) -> None:
    path = write(tmp_path / "conf.toml")
    assert LAYOUT.expand([path]) == [path]


def test_expand_directory(tmp_path: Path) -> None:
    main = write(tmp_path / "config.toml")
    extra = write(tmp_path / "extra.toml")
    nested = write(tmp_path / "conf.d" / "10-more.toml")
    assert LAYOUT.expand([tmp_path]) == [main, extra, nested]


def test_expand_directory_without_entry_file(tmp_path: Path) -> None:
    extra = write(tmp_path / "extra.toml")
    assert LAYOUT.expand([tmp_path]) == [extra]


def test_expand_missing_entry(tmp_path: Path) -> None:
    with pytest.raises(HierarchyError, match="does not exist"):
        LAYOUT.expand([tmp_path / "absent"])


def test_expand_deduplicates(tmp_path: Path) -> None:
    path = write(tmp_path / "conf.toml")
    assert LAYOUT.expand([path, path]) == [path]
