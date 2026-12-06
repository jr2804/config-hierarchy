"""Pytest configuration and fixtures for Config Hierarchy."""

from __future__ import annotations

from pathlib import Path

import pytest

_test_dir = Path(__file__).parent


@pytest.fixture(scope="session")
def data_dir() -> Path:
    """Return the path to the test data directory."""
    return _test_dir / "data"


@pytest.fixture(scope="session")
def cache_subdir(request: pytest.FixtureRequest, subdir: str) -> Path:
    """Return a subdirectory in the pytest cache directory.

    Can be used by other fixtures to easily get a cache directory.
    """
    return Path(request.config.cache.mkdir(subdir))


@pytest.fixture(autouse=True)
def without_an_ambient_xdg_config_home(monkeypatch: pytest.MonkeyPatch) -> None:
    """Keep the ambient `XDG_CONFIG_HOME` out of the tests.

    The user scope follows the variable when it names an absolute path, so a
    machine that sets it — a CI runner does — would otherwise decide what the
    tests see. A test that wants the XDG behaviour sets the variable itself.
    """
    monkeypatch.delenv("XDG_CONFIG_HOME", raising=False)
