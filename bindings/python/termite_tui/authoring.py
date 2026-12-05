"""Compose nodes for Termite's document protocol."""

from dataclasses import asdict


def label(key, text, style=None):
    node = {"key": key, "kind": "label", "text": text}
    if style is not None:
        node["style"] = asdict(style)
    return node


def row(key, *children):
    return {"key": key, "kind": "row", "children": list(children)}


def column(key, *children):
    return {"key": key, "kind": "column", "children": list(children)}


def table_row(key, cells):
    return {"key": key, "cells": {str(column_id): text for column_id, text in cells.items()}}


def bar_chart(key, rows, series, categories=(), **options):
    """A categorical bar chart (ABI 1.131).

    ``series`` holds dictionaries with ``values`` and optional ``name``,
    ``style`` and ``fill``. ``options`` passes ``layout`` (``grouped``,
    ``stacked`` or ``percent``), ``orientation``, ``range``, ``bar_width``,
    ``bar_gap``, ``group_gap``, ``axis`` and ``legend`` through unchanged.
    """
    return {"key": key, "kind": "bar_chart", "rows": rows, "categories": list(categories),
            "series": [dict(entry) for entry in series], **options}


def histogram(key, rows, samples, **options):
    """A histogram of raw samples (ABI 1.131).

    ``options`` passes ``bins`` or ``bin_width``, ``range``, ``cumulative``,
    ``orientation``, ``name``, ``style``, ``fill``, ``bar_width``, ``gap``
    and ``axis`` through unchanged.
    """
    return {"key": key, "kind": "histogram", "rows": rows, "samples": list(samples), **options}


def heatmap(key, values=None, *, calendar=None, **options):
    """A heatmap of rows of values, or a calendar of daily values (ABI 1.131).

    Pass ``values`` as rows of numbers or ``None``, or ``calendar`` as
    ``{"first_weekday": 0, "days": [...]}``. ``options`` passes
    ``row_labels``, ``column_labels``, ``scale``, ``range``, ``cells``,
    ``cell_width``, ``show_values``, ``decimals``, ``legend``, ``shading``
    and ``rows`` through unchanged.
    """
    node = {"key": key, "kind": "heatmap", **options}
    if calendar is not None:
        node["calendar"] = calendar
    else:
        node["values"] = [list(row) for row in values]
    return node


def big_text(key, text, *, font=None, align=None):
    """Large block-character text: ``font`` is ``"block"`` or ``"half"``."""
    node = {"key": key, "kind": "big_text", "text": text}
    if font is not None:
        node["font"] = font
    if align is not None:
        node["align"] = align
    return node


def chart_points(points):
    """Encode ``(x, y)`` pairs for ``append_chart_points`` and chart datasets."""
    return [{"x": x, "y": y} for x, y in points]
