"""Tests for discovering and expanding configuration paths."""

from __future__ import annotations

from pathlib import Path

import pytest

from config_hierarchy import Hierarchy, HierarchyError, Location


def test_discover_order(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    system = tmp_path / "etc" / "demo"
    dot_local = write(cwd / ".demo.local.toml")
    local = write(cwd / "demo.local.toml")
    dot = write(cwd / ".demo.toml")
    shared = write(cwd / "demo.toml")
    main = write(cwd / ".config" / "demo" / "config.toml")
    conf_b = write(cwd / ".config" / "demo" / "conf.d" / "b.toml")
    conf_a = write(cwd / ".config" / "demo" / "conf.d" / "a.toml")
    user_main = write(home / ".config" / "demo" / "config.toml")
    user_conf = write(home / ".config" / "demo" / "conf.d" / "x.toml")
    system_main = write(system / "config.toml")
    assert layout(system).discover(cwd=cwd, home=home) == [
        dot_local,
        local,
        dot,
        shared,
        main,
        conf_b,
        conf_a,
        user_main,
        user_conf,
        system_main,
    ]


def test_drop_ins_load_alphabetically_last_first(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    dropins = cwd / ".config" / "demo" / "conf.d"
    early = write(dropins / "10-a.toml")
    late = write(dropins / "20-b.toml")
    late_local = write(dropins / "20-b.local.toml")
    late_dot = write(dropins / ".20-b.toml")
    late_dot_local = write(dropins / ".20-b.local.toml")
    assert layout().discover(cwd=cwd, home=home) == [
        late_dot_local,
        late_local,
        late_dot,
        late,
        early,
    ]


def test_locations_report_scope_and_kind(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    system = tmp_path / "etc" / "demo"
    main = write(cwd / ".config" / "demo" / "config.toml")
    locations = layout(system).locations(cwd=cwd, home=home)
    assert len(locations) == 16
    assert locations[0] == Location(path=cwd / ".demo.local.toml", scope="project", local=True, dropin=False)
    assert locations[1] == Location(path=cwd / "demo.local.toml", scope="project", local=True, dropin=False)
    assert locations[2] == Location(path=cwd / ".demo.toml", scope="project", local=True, dropin=False)
    assert locations[3] == Location(path=cwd / "demo.toml", scope="project", local=False, dropin=False)
    assert locations[7] == Location(path=main, scope="project", local=False, dropin=False)
    assert locations[11] == Location(path=home / ".config" / "demo" / "config.toml", scope="user", local=False, dropin=False)
    assert locations[15] == Location(path=system / "config.toml", scope="system", local=False, dropin=False)
    assert all(not location.dropin for location in locations)


def test_locations_mark_drop_ins(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    dropin = write(cwd / ".config" / "demo" / "conf.d" / "10-a.toml")
    locations = layout().locations(cwd=cwd, home=home)
    assert [location for location in locations if location.dropin] == [Location(path=dropin, scope="project", local=False, dropin=True)]


def test_for_app_defaults() -> None:
    hierarchy = Hierarchy.for_app("myapp")
    assert hierarchy.project_dirs == (Path(".config") / "myapp",)
    assert hierarchy.user_dirs == (Path(".config") / "myapp",)
    assert hierarchy.project_files == ("myapp.toml", ".config/myapp.toml")
    assert hierarchy.system_dirs == (Path("/etc") / "myapp",)
    assert hierarchy.search_parents is True
    assert Hierarchy.for_app("myapp", system_root=Path("/opt"), project_files=()).project_files == ()


def test_for_app_reads_the_dot_config_project_file(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    root = write(cwd / "myapp.toml")
    named = write(cwd / ".config" / "myapp.toml")
    entry = write(cwd / ".config" / "myapp" / "config.toml")
    hierarchy = Hierarchy.for_app("myapp", search_parents=False, system_root=None)
    assert hierarchy.discover(cwd=cwd, home=home) == [root, named, entry]


def test_names_the_file_a_write_belongs_in(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    hierarchy = layout(tmp_path / "etc" / "demo")
    assert hierarchy.writable_location("project", cwd=cwd, home=home) == cwd / ".config" / "demo" / "config.toml"
    assert hierarchy.writable_location("user", cwd=cwd, home=home) == home / ".config" / "demo" / "config.toml"
    assert hierarchy.writable_location("system", cwd=cwd, home=home) == tmp_path / "etc" / "demo" / "config.toml"
    assert hierarchy.writable_location("unknown", cwd=cwd, home=home) is None
    assert layout().writable_location("system", cwd=cwd, home=home) is None

    multi = Hierarchy(
        project_dirs=(Path(".config") / "demo", Path(".legacy") / "demo"),
        user_dirs=(Path(".config") / "demo",),
    )
    assert multi.writable_location("project", cwd=cwd, home=home) == cwd / ".config" / "demo" / "config.toml"


def test_for_app_honors_xdg_config_home(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    xdg = tmp_path / "xdg"
    home = tmp_path / "home"
    config = write(xdg / "demo" / "config.toml")
    write(home / ".config" / "demo" / "config.toml")
    monkeypatch.setenv("XDG_CONFIG_HOME", str(xdg))

    hierarchy = Hierarchy.for_app("demo")
    assert hierarchy.user_dirs == (xdg / "demo",)
    assert hierarchy.discover(cwd=tmp_path / "project", home=home) == [config]

    assert Hierarchy.for_app("demo", xdg_config_home=xdg).user_dirs == (xdg / "demo",)
    assert Hierarchy.for_app("demo", use_xdg=False).user_dirs == (Path(".config") / "demo",)

    monkeypatch.setenv("XDG_CONFIG_HOME", "")
    assert Hierarchy.for_app("demo").user_dirs == (Path(".config") / "demo",)
    monkeypatch.setenv("XDG_CONFIG_HOME", "relative/path")
    assert Hierarchy.for_app("demo").user_dirs == (Path(".config") / "demo",)


def test_for_app_can_drop_parent_search_and_system_scope(tmp_path: Path) -> None:
    cwd = tmp_path / "repo" / "nested"
    home = tmp_path / "home"
    parent = write(tmp_path / "repo" / ".config" / "demo" / "config.toml")
    child = write(cwd / ".config" / "demo" / "config.toml")
    machine = write(tmp_path / "etc" / "demo" / "config.toml")

    hierarchy = Hierarchy.for_app("demo", search_parents=False, system_root=None)
    assert hierarchy.system_dirs == ()
    assert hierarchy.search_parents is False
    assert hierarchy.discover(cwd=cwd, home=home) == [child]
    scopes = {location.scope for location in hierarchy.locations(cwd=cwd, home=home)}
    assert scopes == {"project", "user"}

    default = Hierarchy.for_app("demo", system_root=tmp_path / "etc")
    assert default.discover(cwd=cwd, home=home) == [child, parent, machine]


def test_project_file_variants_keep_their_own_group(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    for name in ("extra.toml", "myapp.toml", ".extra.toml", ".myapp.toml"):
        write(cwd / name)
    hierarchy = Hierarchy(
        project_dirs=(Path(".config") / "demo",),
        user_dirs=(Path(".config") / "demo",),
        project_files=("extra.toml", "myapp.toml"),
    )
    found = [location.path for location in hierarchy.locations(cwd=cwd, home=home) if location.path.is_file()]
    assert found == [
        cwd / ".extra.toml",
        cwd / "extra.toml",
        cwd / ".myapp.toml",
        cwd / "myapp.toml",
    ]


def test_multiple_directories_per_scope_keep_their_order(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    home = tmp_path / "home"
    named = write(cwd / "demo.toml")
    canonical = write(cwd / ".config" / "demo" / "config.toml")
    legacy = write(cwd / ".legacy" / "demo" / "config.toml")
    hierarchy = Hierarchy(
        project_dirs=(Path(".config") / "demo", Path(".legacy") / "demo"),
        user_dirs=(),
        project_files=("demo.toml",),
    )
    assert hierarchy.discover(cwd=cwd, home=home) == [named, canonical, legacy]


def test_parent_search_applies_to_every_project_directory(tmp_path: Path) -> None:
    cwd = tmp_path / "repo" / "nested"
    home = tmp_path / "home"
    parent_canonical = write(tmp_path / "repo" / ".config" / "demo" / "config.toml")
    parent_legacy = write(tmp_path / "repo" / ".legacy" / "demo" / "config.toml")
    child_legacy = write(cwd / ".legacy" / "demo" / "config.toml")
    hierarchy = Hierarchy(
        project_dirs=(Path(".config") / "demo", Path(".legacy") / "demo"),
        user_dirs=(),
        search_parents=True,
    )
    assert hierarchy.discover(cwd=cwd, home=home) == [child_legacy, parent_canonical, parent_legacy]


def test_for_app_searches_parent_directories(tmp_path: Path) -> None:
    cwd = tmp_path / "repo" / "nested"
    home = tmp_path / "home"
    parent = write(tmp_path / "repo" / ".config" / "demo" / "config.toml")
    child = write(cwd / ".config" / "demo" / "config.toml")
    assert Hierarchy.for_app("demo").discover(cwd=cwd, home=home) == [child, parent]


def test_discover_skips_missing_files(tmp_path: Path) -> None:
    assert layout().discover(cwd=tmp_path / "project", home=tmp_path / "home") == []


def test_discover_ignores_non_toml_dropins(tmp_path: Path) -> None:
    cwd = tmp_path / "project"
    write(cwd / ".config" / "demo" / "conf.d" / "10-a.toml")
    (cwd / ".config" / "demo" / "conf.d" / "notes.txt").write_text("x", encoding="utf-8", newline="\n")
    assert layout().discover(cwd=cwd, home=tmp_path / "home") == [cwd / ".config" / "demo" / "conf.d" / "10-a.toml"]


def test_discover_uses_process_directories_by_default() -> None:
    assert all(path.is_file() for path in layout().discover())


def test_expand_file(tmp_path: Path) -> None:
    path = write(tmp_path / "conf.toml")
    assert layout().expand([path]) == [path]


def test_expand_directory(tmp_path: Path) -> None:
    main = write(tmp_path / "config.toml")
    main_local = write(tmp_path / "config.local.toml")
    main_dot = write(tmp_path / ".config.toml")
    extra = write(tmp_path / "extra.toml")
    hidden = write(tmp_path / ".hidden.toml")
    nested = write(tmp_path / "conf.d" / "10-more.toml")
    nested_last = write(tmp_path / "conf.d" / "20-last.toml")
    assert layout().expand([tmp_path]) == [main_local, main_dot, main, hidden, extra, nested_last, nested]


def test_expand_directory_without_entry_file(tmp_path: Path) -> None:
    extra = write(tmp_path / "extra.toml")
    assert layout().expand([tmp_path]) == [extra]


def test_expand_missing_entry(tmp_path: Path) -> None:
    with pytest.raises(HierarchyError, match="does not exist"):
        layout().expand([tmp_path / "absent"])


def test_expand_deduplicates(tmp_path: Path) -> None:
    path = write(tmp_path / "conf.toml")
    assert layout().expand([path, path]) == [path]


def layout(system_dir: Path | None = None) -> Hierarchy:
    return Hierarchy(
        project_dirs=(Path(".config") / "demo",),
        user_dirs=(Path(".config") / "demo",),
        project_files=("demo.toml",),
        system_dirs=() if system_dir is None else (system_dir,),
    )


def write(path: Path) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("", encoding="utf-8", newline="\n")
    return path
