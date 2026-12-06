"""Errors raised while discovering or loading configuration files."""

from __future__ import annotations

from pathlib import Path

from . import _native


class HierarchyError(Exception):
    """A configuration file cannot be discovered, read or parsed."""


class UnresolvedVariableError(HierarchyError):
    """A placeholder refers to a variable that is not set.

    The name of the variable and the file that used it are attributes, so a
    caller can report both without parsing the message.
    """

    def __init__(self, message: str, *, variable: str, path: Path) -> None:
        """Build the error from the message and the details it carries."""
        super().__init__(message)
        self.variable = variable
        self.path = path


class UnsupportedFormatError(HierarchyError):
    """A file has a format the library does not support.

    The extension that was found and the file are attributes.
    """

    def __init__(self, message: str, *, extension: str, path: Path) -> None:
        """Build the error from the message and the details it carries."""
        super().__init__(message)
        self.extension = extension
        self.path = path


def translate(error: BaseException) -> HierarchyError:
    """The Python error that carries the details of a native error.

    The errors a caller has to branch on get their own type; everything else
    keeps the generic one.
    """
    if isinstance(error, _native.NativeUnresolvedVariable):
        return UnresolvedVariableError(
            str(error),
            variable=error.variable,
            path=Path(error.path),
        )
    if isinstance(error, _native.NativeUnsupportedFormat):
        return UnsupportedFormatError(
            str(error),
            extension=error.extension,
            path=Path(error.path),
        )
    return HierarchyError(str(error))
