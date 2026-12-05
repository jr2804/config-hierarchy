"""Version information for Config Hierarchy."""

from __future__ import annotations

from importlib.metadata import PackageNotFoundError, version

__title__ = "config_hierarchy"
__description__ = "Discover, merge and overlay a layered TOML configuration hierarchy."
__author__ = "Jan.Reimes"
__email__ = "jan.reimes@head-acoustics.com"
__license__ = "MIT"
__copyright__ = "Copyright 2026, Jan.Reimes"

try:
    __version__ = version("config-hierarchy")
except PackageNotFoundError:  # pragma: no cover - installed packages always have metadata
    __version__ = "0.0.0"  # Fallback for development mode
