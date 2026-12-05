"""Smoke tests for the generated package scaffold."""

from __future__ import annotations


import config_hierarchy
from config_hierarchy import __about__



def test_package_exposes_version() -> None:
    """Importing the package and its metadata module must work."""
    assert config_hierarchy.__version__
    assert __about__.__title__ == "config_hierarchy"



