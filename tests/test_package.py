"""Smoke tests for the generated package scaffold."""

from __future__ import annotations

from importlib.resources import files

import config_hierarchy
from config_hierarchy import __about__


def test_package_exposes_version() -> None:
    """Importing the package and its metadata module must work."""
    assert config_hierarchy.__version__
    assert __about__.__title__ == "config_hierarchy"


def test_package_ships_py_typed() -> None:
    """The PEP 561 marker must be installed with the package."""
    assert files("config_hierarchy").joinpath("py.typed").is_file()
