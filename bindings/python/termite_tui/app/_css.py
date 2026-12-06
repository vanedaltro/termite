"""Stylesheet helpers: map Python widget type selectors onto Termite classes.

Termite type selectors name the runtime's component kinds (``button``,
``editor``, ``choice``, ...). The application layer also lets a stylesheet
name a Python widget class, such as ``Input`` or a user-defined ``TodoItem``.
Every rendered node carries the names of its Python classes as stylesheet
classes, and :func:`rewrite_type_selectors` turns a type selector that names
a registered Python widget class into the matching class selector before
the stylesheet reaches the runtime. Declarations, variables, comments and
strings are left untouched.
"""

from __future__ import annotations

import re
from typing import AbstractSet, List

_IDENTIFIER = re.compile(r"(?<![\w\-.#:$&@%])([A-Za-z_][\w-]*)")
_SKIP = re.compile(r"/\*.*?\*/|\"(?:\\.|[^\"\\])*\"|'(?:\\.|[^'\\])*'", re.S)


def _rewrite_prelude(prelude: str, names: AbstractSet[str]) -> str:
    """Rewrite the type selectors in one selector list."""
    def replace(match: "re.Match[str]") -> str:
        name = match.group(1)
        return "." + name if name in names else name

    pieces: List[str] = []
    position = 0
    for skipped in _SKIP.finditer(prelude):
        pieces.append(_IDENTIFIER.sub(replace, prelude[position:skipped.start()]))
        pieces.append(skipped.group(0))
        position = skipped.end()
    pieces.append(_IDENTIFIER.sub(replace, prelude[position:]))
    return "".join(pieces)


def rewrite_type_selectors(css: str, names: AbstractSet[str]) -> str:
    """Return ``css`` with type selectors for ``names`` turned into class selectors.

    A selector list is the text before each ``{`` back to the previous
    ``{``, ``}`` or ``;``, so nested rules are rewritten too, while
    declarations (which end in ``;`` or ``}``) and ``$variable`` definitions
    are copied as written.
    """
    out: List[str] = []
    segment = 0
    index = 0
    length = len(css)
    while index < length:
        char = css[index]
        if css.startswith("/*", index):
            end = css.find("*/", index + 2)
            index = length if end < 0 else end + 2
            continue
        if char in "\"'":
            index += 1
            while index < length and css[index] != char:
                index += 2 if css[index] == "\\" else 1
            index += 1
            continue
        if char == "{":
            out.append(_rewrite_prelude(css[segment:index], names))
            out.append("{")
            segment = index + 1
        elif char in "};":
            out.append(css[segment:index + 1])
            segment = index + 1
        index += 1
    out.append(css[segment:])
    return "".join(out)
