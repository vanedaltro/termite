"""Third-party widgets drawn with the scene protocol's drawing commands."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from typing import TYPE_CHECKING, Any, ClassVar, Dict, List, Optional, Sequence, Tuple, Union

from ..app._widget import Widget

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ..app._accessibility import AccessibleOptions

Color = Union[int, str]

_TYPE_NAME = re.compile(r"^[a-z][a-z0-9_-]{0,63}$")
_HEX = re.compile(r"^#([0-9a-fA-F]{6})$")


def encode_color(color: Color) -> int:
    """A protocol color code from ``"#rrggbb"`` or an integer code."""
    if isinstance(color, int):
        return color
    match = _HEX.match(color)
    if match is None:
        raise ValueError(f"color {color!r} must be '#rrggbb' or a protocol color code")
    return 0x01000000 | int(match.group(1), 16)


def _style(fg: Optional[Color], bg: Optional[Color], bold: Optional[bool]) -> Dict[str, Any]:
    style: Dict[str, Any] = {}
    if fg is not None:
        style["foreground"] = encode_color(fg)
    if bg is not None:
        style["background"] = encode_color(bg)
    if bold is not None:
        style["bold"] = bold
    return style


class Canvas:
    """Collects drawing commands for one paint of a :class:`CustomWidget`.

    Coordinates start at the widget's top-left cell. Later commands replace
    the cells they cover, and anything outside ``columns`` × ``rows`` is
    clipped.
    """

    def __init__(self, columns: int, rows: int) -> None:
        self.columns = columns
        self.rows = rows
        self.commands: List[Dict[str, Any]] = []

    def command(self, geometry: Dict[str, Any], *, marker: Optional[str] = None,
                fg: Optional[Color] = None, bg: Optional[Color] = None,
                bold: Optional[bool] = None) -> "Canvas":
        """Add a raw ``drawing`` command (any shape the protocol accepts)."""
        entry: Dict[str, Any] = {"geometry": geometry}
        if marker is not None:
            entry["marker"] = marker
        style = _style(fg, bg, bold)
        if style:
            entry["style"] = style
        self.commands.append(entry)
        return self

    def text(self, x: int, y: int, text: str, *, fg: Optional[Color] = None,
             bg: Optional[Color] = None, bold: Optional[bool] = None) -> "Canvas":
        """Write ``text`` starting at cell (``x``, ``y``); returns the canvas for chaining."""
        return self.command({"shape": "text", "at": {"x": x, "y": y}, "text": text},
                            fg=fg, bg=bg, bold=bold)

    def point(self, x: int, y: int, marker: str = "•", *, fg: Optional[Color] = None,
              bg: Optional[Color] = None, bold: Optional[bool] = None) -> "Canvas":
        """Mark one cell with ``marker``; returns the canvas for chaining."""
        return self.command({"shape": "point", "at": {"x": x, "y": y}}, marker=marker,
                            fg=fg, bg=bg, bold=bold)

    def line(self, x0: int, y0: int, x1: int, y1: int, marker: str = "•", *,
             fg: Optional[Color] = None, bg: Optional[Color] = None,
             bold: Optional[bool] = None) -> "Canvas":
        """Draw a line of ``marker`` from (``x0``, ``y0``) to (``x1``, ``y1``); returns the canvas."""
        return self.command({"shape": "line", "from": {"x": x0, "y": y0},
                             "to": {"x": x1, "y": y1}}, marker=marker, fg=fg, bg=bg, bold=bold)

    def rectangle(self, x: int, y: int, width: int, height: int, marker: str = "•", *,
                  fg: Optional[Color] = None, bg: Optional[Color] = None,
                  bold: Optional[bool] = None) -> "Canvas":
        """The outline of a rectangle."""
        return self.command({"shape": "rectangle", "at": {"x": x, "y": y}, "width": width,
                             "height": height}, marker=marker, fg=fg, bg=bg, bold=bold)

    def fill(self, x: int, y: int, width: int, height: int, marker: str = " ", *,
             fg: Optional[Color] = None, bg: Optional[Color] = None,
             bold: Optional[bool] = None) -> "Canvas":
        """Fill a rectangle with ``marker``; returns the canvas for chaining."""
        return self.command({"shape": "fill", "at": {"x": x, "y": y}, "width": width,
                             "height": height}, marker=marker, fg=fg, bg=bg, bold=bold)

    def clear(self, x: int, y: int, width: int, height: int) -> "Canvas":
        """Blank the cells of a rectangle; returns the canvas for chaining."""
        return self.command({"shape": "clear", "at": {"x": x, "y": y}, "width": width,
                             "height": height})

    def circle(self, x: int, y: int, radius: int, marker: str = "•", *,
               fg: Optional[Color] = None, bg: Optional[Color] = None,
               bold: Optional[bool] = None) -> "Canvas":
        """Draw a circle of ``marker`` around (``x``, ``y``); returns the canvas for chaining."""
        return self.command({"shape": "circle", "center": {"x": x, "y": y}, "radius": radius},
                            marker=marker, fg=fg, bg=bg, bold=bold)


@dataclass(frozen=True)
class CustomEvent:
    """One input for a :class:`CustomWidget` (a ``custom_event`` outcome).

    ``kind`` is ``"key"``, ``"pointer"``, ``"paste"`` or ``"focus"``. Keys
    carry ``key`` (a protocol key such as ``"up"`` or ``{"character": "x"}``),
    ``modifiers`` and ``repeat``; pointers carry ``column`` and ``row``
    relative to the widget and ``pointer`` (``{"down": "left"}``, ...).
    """

    kind: str
    key: Any = None
    modifiers: Dict[str, bool] = field(default_factory=dict)
    repeat: bool = False
    column: int = 0
    row: int = 0
    pointer: Any = None
    text: str = ""
    focused: bool = False

    @property
    def character(self) -> Optional[str]:
        """The typed character of a key event, if any."""
        if isinstance(self.key, dict):
            value = self.key.get("character")
            return value if isinstance(value, str) else None
        return None

    @property
    def pressed(self) -> bool:
        """Whether this is a left pointer press."""
        return self.kind == "pointer" and self.pointer == {"down": "left"}

    @classmethod
    def from_outcome(cls, event: Dict[str, Any]) -> "CustomEvent":
        """Build an event from a ``custom_event`` outcome of the document protocol."""
        return cls(kind=str(event.get("kind")), key=event.get("key"),
                   modifiers={name: bool(value) for name, value
                              in (event.get("modifiers") or {}).items() if value},
                   repeat=bool(event.get("repeat", False)), column=int(event.get("column", 0)),
                   row=int(event.get("row", 0)), pointer=event.get("pointer"),
                   text=str(event.get("text", "")), focused=bool(event.get("focused", False)))


def _type_name(cls: type) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "-", cls.__name__).lower()


class CustomWidget(Widget):
    """A widget published from Python, painted with drawing commands.

    Subclass it, implement :meth:`render` to draw onto a :class:`Canvas` of
    the widget's size, and :meth:`on_event` to react to keys (while it has
    focus), pointer reports over it, pastes and focus changes. Return
    ``True`` from ``on_event`` to repaint. The runtime type name, matched by
    stylesheet type selectors, is ``WIDGET_TYPE`` or the class name in
    kebab case (``GanttChart`` becomes ``gantt-chart``)::

        class Knob(CustomWidget):
            can_focus = True
            SIZE = (7, 1)

            def __init__(self) -> None:
                super().__init__()
                self.value = 0

            def render(self, canvas: Canvas) -> None:
                canvas.text(0, 0, f"knob {self.value}")

            def on_event(self, event: CustomEvent) -> bool:
                if event.kind == "key" and event.key == "up":
                    self.value += 1
                    return True
                return False
    """

    _node_kind: ClassVar[str] = "custom"
    #: The runtime type name; derived from the class name when empty.
    WIDGET_TYPE: ClassVar[str] = ""
    #: The widget's natural size in cells (columns, rows).
    SIZE: ClassVar[Tuple[int, int]] = (10, 1)
    #: Placeholder accessibility metadata: ``role``, ``label``, ``value``.
    ACCESSIBILITY: ClassVar[Optional[Dict[str, str]]] = None

    def __init__(self, *, size: Optional[Sequence[int]] = None, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        columns, rows = size if size is not None else self.SIZE
        if columns <= 0 or rows <= 0:
            raise ValueError("a custom widget needs at least one column and one row")
        self._size = (int(columns), int(rows))

    @classmethod
    def widget_type(cls) -> str:
        """The runtime type name: ``WIDGET_TYPE``, or the class name in kebab case."""
        name = cls.WIDGET_TYPE or _type_name(cls)
        if not _TYPE_NAME.match(name):
            raise ValueError(f"widget type {name!r} must be lowercase letters, digits, '-' "
                             "or '_', starting with a letter")
        return name

    @property
    def canvas_size(self) -> Tuple[int, int]:
        """The canvas size in cells as ``(columns, rows)``; starts at ``SIZE``."""
        return self._size

    def resize(self, columns: int, rows: int) -> None:
        """Change the canvas size and lay the widget out again."""
        self._size = (columns, rows)
        self.refresh(layout=True)

    def render(self, canvas: Canvas) -> None:
        """Draw the widget. The default draws nothing."""

    def on_event(self, event: CustomEvent) -> Optional[bool]:
        """React to an input; return ``True`` to repaint."""
        return False

    def accessibility(self) -> Optional[Dict[str, str]]:
        """Accessibility metadata (``role``, ``label``, ``value``); returns ``ACCESSIBILITY`` by default."""
        return self.ACCESSIBILITY

    def paint(self) -> List[Dict[str, Any]]:
        """The drawing commands of one paint, as sent to the runtime."""
        canvas = Canvas(*self._size)
        self.render(canvas)
        return canvas.commands

    def _renders_text(self) -> bool:
        return False

    def _node_fields(self) -> Dict[str, Any]:
        columns, rows = self._size
        fields: Dict[str, Any] = {"widget": self.widget_type(), "columns": columns,
                                  "rows": rows, "commands": self.paint(),
                                  "can_focus": bool(self.can_focus)}
        accessibility = self.accessibility()
        if accessibility:
            fields["accessibility"] = dict(accessibility)
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") != "custom_event":
            return
        if self.on_event(CustomEvent.from_outcome(outcome.get("event") or {})):
            self.refresh()
