"""Tests for the layers that do not come from a file."""

from __future__ import annotations

from pathlib import Path

import pytest

from config_hierarchy import MergedConfig, cli_layer, env_layer


def test_env_layer_nests_the_variables() -> None:
    layer = env_layer("APP_", env={"APP_ROUTING__PREFERENCE": "quality", "APP_NODE": "25"})
    assert len(layer) == 1
    assert layer[0].path == Path("<env:APP_>")
    assert layer[0].data == {"routing": {"preference": "quality"}, "node": "25"}


def test_env_layer_ignores_the_other_variables() -> None:
    assert env_layer("APP_", env={"OTHER_NODE": "25"}) == ()


def test_env_layer_honours_the_aliases() -> None:
    layer = env_layer("APP_", env={"APP_PREFERENCE": "quality"}, aliases={"preference": "ui.preference"})
    assert layer[0].data == {"ui": {"preference": "quality"}}


def test_env_layer_ignores_an_empty_alias() -> None:
    assert env_layer("APP_", env={"APP_PREFERENCE": "quality"}, aliases={"preference": "."}) == ()


def test_env_layer_ignores_a_bare_prefix() -> None:
    assert env_layer("APP_", env={"APP_": "quality"}) == ()


def test_env_layer_reads_the_process_environment(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("CONFIG_HIERARCHY_TEST_VALUE", "42")
    layer = env_layer("CONFIG_HIERARCHY_TEST_")
    assert layer[0].data == {"value": "42"}


def test_cli_layer_nests_the_dotted_keys() -> None:
    layer = cli_layer("demo", {"routing.preference": "quality", "node": "25"})
    assert len(layer) == 1
    assert layer[0].path == Path("<cli:demo>")
    assert layer[0].data == {"routing": {"preference": "quality"}, "node": "25"}


def test_cli_layer_without_values_is_empty() -> None:
    assert cli_layer("demo", {}) == ()


def test_cli_layer_ignores_an_empty_key() -> None:
    assert cli_layer("demo", {"": "quality"}) == ()


def test_a_layer_wins_over_the_files() -> None:
    layer = env_layer("APP_", env={"APP_NODE": "25"})
    merged = MergedConfig(files=(*layer,))
    overlay = merged.overlay()
    assert overlay.data == {"node": "25"}
    assert overlay.settings[0].key == "node"
    assert str(overlay.settings[0].path) == "<env:APP_>"
