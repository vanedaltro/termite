"""Compose nodes for Termite's document protocol."""

from __future__ import annotations

from dataclasses import asdict
from typing import Any, Dict, Iterable, List, Mapping, Optional, Tuple

#: A scene node: the JSON object the document protocol takes.
Node = Dict[str, Any]

__all__ = [
    "Node", "bar_chart", "big_text", "chart_points", "column", "heatmap", "histogram", "label",
    "row", "table_row",
]


def label(key: int, text: str, style: Any = None) -> Node:
    """A label node; ``style`` is a :class:`termite_tui.Style`, or ``None`` for the default."""
    node: Node = {"key": key, "kind": "label", "text": text}
    if style is not None:
        node["style"] = asdict(style)
    return node


def row(key: int, *children: Node) -> Node:
    """A row node that lays its children out side by side."""
    return {"key": key, "kind": "row", "children": list(children)}


def column(key: int, *children: Node) -> Node:
    """A column node that stacks its children."""
    return {"key": key, "kind": "column", "children": list(children)}


def table_row(key: int, cells: Mapping[Any, str]) -> Node:
    """A table row whose cells map column keys to text."""
    return {"key": key, "cells": {str(column_id): text for column_id, text in cells.items()}}


def bar_chart(key: int, rows: int, series: Iterable[Mapping[str, Any]],
              categories: Iterable[str] = (), **options: Any) -> Node:
    """A categorical bar chart (ABI 1.131).

    ``series`` holds dictionaries with ``values`` and optional ``name``,
    ``style`` and ``fill``. ``options`` passes ``layout`` (``grouped``,
    ``stacked`` or ``percent``), ``orientation``, ``range``, ``bar_width``,
    ``bar_gap``, ``group_gap``, ``axis`` and ``legend`` through unchanged.
    """
    return {"key": key, "kind": "bar_chart", "rows": rows, "categories": list(categories),
            "series": [dict(entry) for entry in series], **options}


def histogram(key: int, rows: int, samples: Iterable[float], **options: Any) -> Node:
    """A histogram of raw samples (ABI 1.131).

    ``options`` passes ``bins`` or ``bin_width``, ``range``, ``cumulative``,
    ``orientation``, ``name``, ``style``, ``fill``, ``bar_width``, ``gap``
    and ``axis`` through unchanged.
    """
    return {"key": key, "kind": "histogram", "rows": rows, "samples": list(samples), **options}


def heatmap(key: int, values: Optional[Iterable[Iterable[Optional[float]]]] = None, *,
            calendar: Optional[Mapping[str, Any]] = None, **options: Any) -> Node:
    """A heatmap of rows of values, or a calendar of daily values (ABI 1.131).

    Pass ``values`` as rows of numbers or ``None``, or ``calendar`` as
    ``{"first_weekday": 0, "days": [...]}``. ``options`` passes
    ``row_labels``, ``column_labels``, ``scale``, ``range``, ``cells``,
    ``cell_width``, ``show_values``, ``decimals``, ``legend``, ``shading``
    and ``rows`` through unchanged.
    """
    node: Node = {"key": key, "kind": "heatmap", **options}
    if calendar is not None:
        node["calendar"] = calendar
    else:
        node["values"] = [list(row) for row in values or ()]
    return node


def big_text(key: int, text: str, *, font: Optional[str] = None,
             align: Optional[str] = None) -> Node:
    """Large block-character text: ``font`` is ``"block"`` or ``"half"``."""
    node: Node = {"key": key, "kind": "big_text", "text": text}
    if font is not None:
        node["font"] = font
    if align is not None:
        node["align"] = align
    return node


def chart_points(points: Iterable[Tuple[float, float]]) -> List[Dict[str, float]]:
    """Encode ``(x, y)`` pairs for ``append_chart_points`` and chart datasets."""
    return [{"x": x, "y": y} for x, y in points]
