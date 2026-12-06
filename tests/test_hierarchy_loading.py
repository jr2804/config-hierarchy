"""Tests for reading, merging and overlaying configuration files."""

from __future__ import annotations

from pathlib import Path

import pytest

from config_hierarchy import (
    HierarchyError,
    MergedConfig,
    UnresolvedVariableError,
    UnsupportedFormatError,
    load,
)


def test_load_keeps_order(tmp_path: Path) -> None:
    first = write(tmp_path / "a.toml", "[groups.x]\nsources = ['one']\n")
    second = write(tmp_path / "b.toml", "[groups.y]\nsources = ['two']\n")
    merged = load([first, second])
    assert [config.path for config in merged.files] == [first, second]


def test_load_unreadable_file(tmp_path: Path) -> None:
    with pytest.raises(HierarchyError, match="cannot read"):
        load([tmp_path])


def test_load_invalid_toml(tmp_path: Path) -> None:
    path = write(tmp_path / "bad.toml", "not = [valid\n")
    with pytest.raises(HierarchyError, match="bad.toml"):
        load([path])


def test_load_rejects_other_formats(tmp_path: Path) -> None:
    yaml = write(tmp_path / "c.yaml", "crawl:\n")
    with pytest.raises(HierarchyError, match=r"unsupported config format '\.yaml'"):
        load([yaml])
    with pytest.raises(HierarchyError, match="only TOML is supported"):
        load([yaml])
    with pytest.raises(HierarchyError, match="c.yaml"):
        load([yaml])

    json = write(tmp_path / "c.json", "{}\n")
    with pytest.raises(HierarchyError, match=r"unsupported config format '\.json'"):
        load([json])

    plain = write(tmp_path / "config", "a = 1\n")
    assert load([plain]).files[0].path == plain


def test_resolve_paths_against_the_declaring_file(tmp_path: Path) -> None:
    # The absolute path is built from the temporary directory, because a path
    # like `/srv/cache` is rooted but not absolute on Windows.
    absolute = tmp_path / "srv" / "cache"
    project = write(
        tmp_path / "project" / "config.toml",
        f"[cache]\ndir = '.cache'\nabs = '{absolute}'\nport = 8080\n",
    )
    user = write(tmp_path / "home" / ".config" / "app" / "config.toml", "[cache]\ndir = 'cache'\n")
    overlay = load([project, user]).overlay()

    resolved = overlay.resolve_paths({"cache.dir", "cache.abs", "cache.port"})
    assert resolved["cache.dir"] == tmp_path / "project" / ".cache"
    assert resolved["cache.abs"] == absolute
    assert "cache.port" not in resolved


def test_resolve_path_report_keeps_the_provenance(tmp_path: Path) -> None:
    project = write(tmp_path / "project" / "config.toml", "[cache]\ndir = '../shared/cache'\n")
    overlay = load([project]).overlay()

    report = overlay.resolve_path_report({"cache.dir"})
    assert len(report) == 1
    assert report[0].key == "cache.dir"
    assert report[0].resolved is True
    assert report[0].value == tmp_path / "shared" / "cache"
    assert report[0].path == project


def test_interpolates_string_values(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "[tools]\nnode = '${NODE}'\nport = 8080\n")
    merged = load([path], interpolate=True, env={"NODE": "25"})
    assert merged.files[0].data["tools"]["node"] == "25"
    assert merged.files[0].data["tools"]["port"] == 8080


def test_interpolation_defaults_and_escapes(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "x = '${UNSET:-fallback}'\ny = '$${LITERAL}'\n")
    merged = load([path], interpolate=True, env={})
    assert merged.files[0].data["x"] == "fallback"
    assert merged.files[0].data["y"] == "${LITERAL}"


def test_interpolation_is_strict_by_default(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "x = '${MISSING}'\n")
    with pytest.raises(HierarchyError, match="MISSING is not set"):
        load([path], interpolate=True, env={})
    lenient = load([path], interpolate=True, env={}, strict=False)
    assert lenient.files[0].data["x"] == "${MISSING}"


def test_an_unset_variable_has_its_own_error(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "x = '${MISSING}'\n")
    with pytest.raises(UnresolvedVariableError) as caught:
        load([path], interpolate=True, env={})

    error = caught.value
    assert error.variable == "MISSING"
    assert error.path == path
    assert "MISSING is not set" in str(error)
    assert isinstance(error, HierarchyError)


def test_an_unsupported_format_has_its_own_error(tmp_path: Path) -> None:
    yaml = write(tmp_path / "c.yaml", "crawl:\n")
    with pytest.raises(UnsupportedFormatError) as caught:
        load([yaml])

    error = caught.value
    assert error.extension == ".yaml"
    assert error.path == yaml
    assert isinstance(error, HierarchyError)


def test_values_are_verbatim_without_interpolation(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "x = '${NODE}'\n")
    merged = load([path], env={"NODE": "25"})
    assert merged.files[0].data["x"] == "${NODE}"


def test_tables_merge_in_order(tmp_path: Path) -> None:
    first = write(tmp_path / "a.toml", "[groups.x]\nsources = ['one']\n")
    second = write(tmp_path / "b.toml", "[groups.y]\nsources = ['two']\n")
    merged = load([first, second])
    tables, duplicates = merged.tables("groups")
    assert list(tables) == ["x", "y"]
    assert tables["x"].body["sources"] == ["one"]
    assert tables["x"].path == first
    assert duplicates == ()


def test_tables_report_duplicates(tmp_path: Path) -> None:
    first = write(tmp_path / "a.toml", "[groups.x]\nsources = ['one']\n")
    second = write(tmp_path / "b.toml", "[groups.x]\nsources = ['two']\n")
    merged = load([first, second])
    tables, duplicates = merged.tables("groups")
    assert tables["x"].body["sources"] == ["one"]
    assert len(duplicates) == 1
    assert duplicates[0].name == "x"
    assert duplicates[0].kept.path == first
    assert duplicates[0].dropped.path == second


def test_tables_section_not_a_table(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", 'groups = "x"\n')
    with pytest.raises(HierarchyError, match=r"\[groups\] must be a table"):
        load([path]).tables("groups")


def test_tables_entry_not_a_table(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "groups = { x = 1 }\n")
    with pytest.raises(HierarchyError, match="groups.x must be a table"):
        load([path]).tables("groups")


def test_single_closest_wins(tmp_path: Path) -> None:
    first = write(tmp_path / "a.toml", "[skillset]\nname = 'first'\n")
    second = write(tmp_path / "b.toml", "[skillset]\nname = 'second'\n")
    selected, overridden = load([first, second]).single("skillset")
    assert selected is not None
    assert selected.body["name"] == "first"
    assert selected.path == first
    assert [entry.body["name"] for entry in overridden] == ["second"]


def test_single_absent(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "[groups.x]\nsources = ['one']\n")
    selected, overridden = load([path]).single("skillset")
    assert selected is None
    assert overridden == ()


def test_single_not_a_table(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", 'skillset = "x"\n')
    with pytest.raises(HierarchyError, match=r"\[skillset\] must be a table"):
        load([path]).single("skillset")


def test_empty_configuration(tmp_path: Path) -> None:
    path = write(tmp_path / "a.toml", "")
    merged = MergedConfig(files=load([path]).files)
    assert merged.tables("groups") == ({}, ())
    assert merged.single("skillset") == (None, ())


def write(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")
    return path
