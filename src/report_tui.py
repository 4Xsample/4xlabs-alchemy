"""
Rich-markup rendering for the TUI pipeline report.

This module is imported only by the Textual interface (:mod:`src.app`). The
web API uses :mod:`src.report` and must not import Textual or this module.
"""

from __future__ import annotations

from .pipeline import format_size
from .report import ReportData, fmt_duration
from .report_style import BAR_OK, BRIGHT, DIM, ERR, MID, WARN, _esc, _trunc


def build_report_tui(data: ReportData, width: int = 80) -> str:
    """Build Rich-markup content for the TUI report screen.

    *width* is the usable content width (terminal minus borders/padding).
    All decorative elements adapt to this value.
    """
    ok = len(data.successes)
    fail = len(data.failures)
    total = len(data.results)

    # Inner content area: 2 char left margin ("  ") + 2 header box border
    # so box interior is width - 6.  Keep a minimum of 30.
    box_w = max(30, width - 6)
    rule_w = max(20, width - 4)
    # Name column gets roughly 40 % of available space, rest for info
    name_w = max(12, int(box_w * 0.4))
    err_w = max(10, box_w - name_w - 6)  # 6 = marker + spaces

    lines: list[str] = []

    # ── Header ──
    lines.append("")
    lines.append(f"  [bold {BRIGHT}]╔{'═' * box_w}╗[/]")
    lines.append(f"  [bold {BRIGHT}]║{'TRANSMUTATOR — REPORT FINAL':^{box_w}}║[/]")
    lines.append(f"  [bold {BRIGHT}]╚{'═' * box_w}╝[/]")
    lines.append("")

    # ── Phase summary ──
    if data.extract_total:
        e_col = BAR_OK if data.extract_done == data.extract_total else WARN
        lines.append(
            f"  [{BRIGHT}]EXTRACCIÓ :[/]  "
            f"[{e_col}]{data.extract_done}/{data.extract_total} fitxers importats[/]"
        )

    c_col = BAR_OK if fail == 0 else WARN
    lines.append(
        f"  [{BRIGHT}]CONVERSIÓ :[/]  "
        f"[{c_col}]{ok} èxits, {fail} errors de {total}[/]"
    )

    if data.load_total:
        l_col = BAR_OK if data.load_done == data.load_total else WARN
        lines.append(
            f"  [{BRIGHT}]CÀRREGA   :[/]  "
            f"[{l_col}]{data.load_done}/{data.load_total} fitxers enviats a Plex[/]"
        )
    lines.append("")

    # ── Successes ──
    if data.successes:
        lines.append(f"  [bold {BAR_OK}]✓ ÈXITS ({ok})[/]")
        lines.append(f"  [{DIM}]{'─' * rule_w}[/]")
        for mf, cr in data.successes:
            name = _esc(_trunc(mf.path.name, name_w))
            if cr.original_size and cr.output_size and cr.original_size > 0:
                orig = format_size(cr.original_size)
                out = format_size(cr.output_size)
                pct = (cr.original_size - cr.output_size) / cr.original_size * 100
                info = f"{orig} → {out}  {pct:+.0f}%"
            elif cr.original_size:
                info = format_size(cr.original_size)
            else:
                info = ""
            dur = fmt_duration(cr.duration_seconds)
            lines.append(
                f"  [{BAR_OK}]✓[/] [{BRIGHT}]{name}[/]  [{MID}]{info}[/]  [{DIM}]{dur}[/]"
            )
        lines.append("")

    # ── Errors ──
    if data.failures:
        lines.append(f"  [bold {ERR}]✗ ERRORS ({fail})[/]")
        lines.append(f"  [{DIM}]{'─' * rule_w}[/]")
        for mf, cr in data.failures:
            name = _esc(_trunc(mf.path.name, name_w))
            err = _esc(_trunc(cr.error or "Error desconegut", err_w))
            lines.append(
                f"  [{ERR}]✗[/] [{BRIGHT}]{name}[/]  [{WARN}]{err}[/]"
            )
        lines.append("")

    # ── No results ──
    if not data.results:
        lines.append(f"  [{DIM}]Cap fitxer processat.[/]")
        lines.append("")

    # ── Statistics ──
    lines.append(f"  [bold {BRIGHT}]⚡ ESTADÍSTIQUES[/]")
    lines.append(f"  [{DIM}]{'─' * rule_w}[/]")
    lines.append(
        f"  [{BRIGHT}]Temps total  :[/]  [{MID}]{fmt_duration(data.total_duration)}[/]"
    )
    lines.append(
        f"  [{BRIGHT}]Espai origen :[/]  [{MID}]{format_size(data.total_original_size)}[/]"
    )
    lines.append(
        f"  [{BRIGHT}]Espai final  :[/]  [{MID}]{format_size(data.total_output_size)}[/]"
    )

    saved = data.space_saved
    ratio = data.compression_ratio
    if saved > 0:
        lines.append(
            f"  [{BRIGHT}]Estalviat    :[/]  "
            f"[{BAR_OK}]{format_size(saved)} ({ratio:.1f}%)[/]"
        )
    else:
        lines.append(f"  [{BRIGHT}]Estalviat    :[/]  [{DIM}]—[/]")

    lines.append("")
    lines.append(f"  [{DIM}]{data.timestamp.strftime('%Y-%m-%d %H:%M:%S')}[/]")
    lines.append(f"  [{DIM}]4Xsample Industries (tm) — Transmutator V2[/]")
    lines.append("")

    return "\n".join(lines)