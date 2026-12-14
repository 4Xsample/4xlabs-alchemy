"""
Shared styling and text helpers for pipeline reports.

The module deliberately has no Textual dependency: report generation (web and
TUI) only needs plain strings and Rich markup, while the interactive widgets
live in :mod:`src.widgets`.
"""

from __future__ import annotations

# ── Pip-Boy colour palette ───────────────────────────────────────────

BRIGHT = "#4AEF98"
MID = "#2d8a4e"
DIM = "#1a3a1a"
BAR_OK = "#39FF14"
WARN = "#FFFF33"
ERR = "#D41227"

__all__ = [
    "BAR_OK",
    "BRIGHT",
    "DIM",
    "ERR",
    "MID",
    "WARN",
    "_esc",
    "_trunc",
]


def _esc(s: str) -> str:
    """Escape Rich markup brackets in arbitrary text."""
    return s.replace("[", "\\[")


def _trunc(name: str, width: int) -> str:
    """Truncate *name* to *width*, padding with spaces if shorter."""
    if len(name) <= width:
        return name.ljust(width)
    return name[: width - 2] + ".."