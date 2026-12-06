"""Tests for the config-hierarchy doctor command line."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from config_hierarchy.cli import main


def test_doctor_reports_files_and_settings(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    cwd = tmp_path / "project"
    local = write(cwd / "demo.local.toml", "[tools]\nnode = '25'\n")
    shared = write(cwd / "demo.toml", "[tools]\nnode = '24'\npython = '3.13'\n")
    write(tmp_path / "home" / ".config" / "demo" / "config.toml", "[tools]\npython = '3.12'\n")
    write(tmp_path / "etc" / "demo" / "config.toml", "[settings]\njobs = 8\n")

    assert main(arguments(tmp_path)) == 0
    out = capsys.readouterr().out
    assert "config-hierarchy doctor: demo" in out
    assert f"1. [project local] {local}" in out
    assert f"2. [project shared] {shared}" in out
    assert "[user shared]" in out
    assert "[system shared]" in out
    assert "searched but not found:" in out
    assert "tools.node = '25'  (from " + str(local) + ")" in out
    assert "overrides '24' from " + str(shared) in out
    assert "settings.jobs = 8" in out


def test_doctor_marks_drop_ins(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    dropin = write(tmp_path / "project" / ".config" / "demo" / "conf.d" / "10-a.toml", "[tools]\nnode = '24'\n")

    assert main(arguments(tmp_path)) == 0
    out = capsys.readouterr().out
    assert f"1. [project drop-in] {dropin}" in out


def test_doctor_json_report(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    cwd = tmp_path / "project"
    dot_local = write(cwd / ".demo.local.toml", "[tools]\nnode = '26'\n")
    local = write(cwd / "demo.local.toml", "[tools]\nnode = '25'\n")
    dot = write(cwd / ".demo.toml", "[tools]\nnode = '23'\n")
    shared = write(cwd / "demo.toml", "[tools]\nnode = '24'\n")

    assert main(arguments(tmp_path, "doctor", "--json")) == 0
    report = json.loads(capsys.readouterr().out)
    assert report["name"] == "demo"
    assert report["cwd"] == str(cwd)
    assert report["project_dirs"] == [str(tmp_path / "project" / ".config" / "demo")]
    assert report["user_dirs"] == [str(tmp_path / "home" / ".config" / "demo")]
    assert report["system_dirs"] == [str(tmp_path / "etc" / "demo")]
    assert report["search_parents"] is True
    assert [entry["path"] for entry in report["files"][:4]] == [
        str(cwd / ".demo.local.toml"),
        str(cwd / "demo.local.toml"),
        str(cwd / ".demo.toml"),
        str(cwd / "demo.toml"),
    ]
    assert report["files"][0] == {
        "path": str(cwd / ".demo.local.toml"),
        "scope": "project",
        "local": True,
        "dropin": False,
        "exists": True,
    }
    assert report["settings"] == [
        {
            "key": "tools.node",
            "value": "26",
            "path": str(dot_local),
            "overridden": [
                {"value": "25", "path": str(local)},
                {"value": "23", "path": str(dot)},
                {"value": "24", "path": str(shared)},
            ],
        }
    ]
    assert report["problems"] == []
    assert report["writable"] == {
        "project": str(tmp_path / "project" / ".config" / "demo" / "config.toml"),
        "user": str(tmp_path / "home" / ".config" / "demo" / "config.toml"),
        "system": str(tmp_path / "etc" / "demo" / "config.toml"),
    }


def test_doctor_project_file_adds_to_the_default_project_files(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    extra = write(tmp_path / "project" / "extra.toml", "[tools]\npython = '3.13'\n")
    default = write(tmp_path / "project" / "demo.toml", "[tools]\nnode = '25'\n")

    assert main(arguments(tmp_path, "doctor", "--project-file", "extra.toml", "--json")) == 0
    report = json.loads(capsys.readouterr().out)
    assert [entry["path"] for entry in report["files"] if entry["exists"]] == [str(extra), str(default)]
    assert [setting["key"] for setting in report["settings"]] == ["tools.python", "tools.node"]


def test_doctor_reports_the_environment_layer(tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch) -> None:
    write(tmp_path / "project" / "demo.toml", "[tools]\nnode = '25'\n")
    monkeypatch.setenv("DEMO_ROUTING__PREFERENCE", "quality")

    assert main(arguments(tmp_path, "doctor", "--env-prefix", "DEMO_", "--json")) == 0
    report = json.loads(capsys.readouterr().out)
    assert report["layers"] == [{"origin": "<env:DEMO_>", "keys": ["routing.preference"]}]
    assert report["settings"][0]["key"] == "routing.preference"
    assert report["settings"][0]["path"] == "<env:DEMO_>"

    assert main(arguments(tmp_path, "doctor", "--env-prefix", "DEMO_")) == 0
    out = capsys.readouterr().out
    assert "layers:" in out
    assert "<env:DEMO_>: routing.preference" in out


def test_doctor_without_any_file(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(arguments(tmp_path)) == 0
    out = capsys.readouterr().out
    assert "(none found)" in out
    assert "  (none)" in out


def test_doctor_reports_problems(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    bad = write(tmp_path / "project" / "demo.toml", "not = [valid\n")

    assert main(arguments(tmp_path)) == 1
    out = capsys.readouterr().out
    assert "problems:" in out
    assert f"- {bad}: " in out


def test_doctor_can_disable_parent_search(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    assert main(arguments(tmp_path, "doctor", "--no-parents", "--json")) == 0
    report = json.loads(capsys.readouterr().out)
    assert report["search_parents"] is False
    assert len(report["files"]) == 16


def test_doctor_check_alias_and_custom_names(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    custom = write(tmp_path / "project" / "custom.toml", "[tools]\nnode = '25'\n")
    entry = write(tmp_path / "project" / ".config" / "demo" / "main.toml", "[tools]\nnode = '24'\n")
    fragment = write(tmp_path / "project" / ".config" / "demo" / "fragments" / "10-a.toml", "[tools]\npython = '3.13'\n")

    assert main(arguments(tmp_path, "check", "--project-file", "custom.toml", "--entry", "main.toml", "--dropins", "fragments")) == 0
    out = capsys.readouterr().out
    assert f"1. [project shared] {custom}" in out
    assert f"2. [project shared] {entry}" in out
    assert f"3. [project drop-in] {fragment}" in out


def arguments(tmp_path: Path, command: str = "doctor", *extra: str) -> list[str]:
    return [
        command,
        "--name",
        "demo",
        "--cwd",
        str(tmp_path / "project"),
        "--home",
        str(tmp_path / "home"),
        "--system-root",
        str(tmp_path / "etc"),
        *extra,
    ]


def write(path: Path, text: str) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")
    return path
