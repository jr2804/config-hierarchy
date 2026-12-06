"""Discover and merge a hierarchy of TOML configuration files."""

from __future__ import annotations

from .__about__ import __version__
from .discovery import Hierarchy, Location
from .errors import HierarchyError, UnresolvedVariableError, UnsupportedFormatError
from .layers import cli_layer, cli_origin, env_layer, env_origin
from .loading import ConfigFile, Duplicate, MergedConfig, Overlay, Overridden, ResolvedPath, Setting, SingleEntry, TableEntry, load

__all__ = [
    "ConfigFile",
    "Duplicate",
    "Hierarchy",
    "HierarchyError",
    "Location",
    "MergedConfig",
    "Overlay",
    "Overridden",
    "ResolvedPath",
    "Setting",
    "SingleEntry",
    "TableEntry",
    "UnresolvedVariableError",
    "UnsupportedFormatError",
    "__version__",
    "cli_layer",
    "cli_origin",
    "env_layer",
    "env_origin",
    "load",
]
