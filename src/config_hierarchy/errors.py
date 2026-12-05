"""Errors raised while discovering or loading configuration files."""

from __future__ import annotations


class HierarchyError(Exception):
    """A configuration file cannot be discovered, read or parsed."""
