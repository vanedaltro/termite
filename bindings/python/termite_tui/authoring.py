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
