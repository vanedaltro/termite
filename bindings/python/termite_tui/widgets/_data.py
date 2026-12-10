"""Chrome, documents, logs, progress, tables and trees."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING, Any, Callable, ClassVar, Dict, Generic, Iterable, List, Optional, Sequence,
    Tuple, TypeVar,
)

from ..app._message import Message
from ..app._widget import MountError, Widget
from ._containers import Orientation
from ._controls import _Stateful

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ..app._accessibility import AccessibleOptions

T = TypeVar("T")


class Header(Widget):
    """The app title and subtitle across the top (a ``header`` node)."""

    _node_kind: ClassVar[str] = "header"
    DEFAULT_CSS = "Header { dock: top; }"

    def __init__(self, show_clock: bool = False, *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.show_clock = show_clock

    def _node_fields(self) -> Dict[str, Any]:
        return {"clock": {}} if self.show_clock else {}


class Footer(Widget):
    """The active key bindings across the bottom (a ``footer`` node)."""

    _node_kind: ClassVar[str] = "footer"
    DEFAULT_CSS = "Footer { dock: bottom; }"


class Rule(Widget):
    """A horizontal or vertical line."""

    _node_kind: ClassVar[str] = "rule"

    def __init__(self, orientation: Orientation = "horizontal", line_style: str = "solid", *,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.orientation = orientation
        self.line_style = line_style

    def _node_fields(self) -> Dict[str, Any]:
        fields: Dict[str, Any] = {"orientation": self.orientation}
        if self.line_style != "solid":
            fields["stroke"] = self.line_style
        return fields


class Placeholder(Widget):
    """A labelled box for laying out an interface before its content exists."""

    _node_kind: ClassVar[str] = "placeholder"

    def __init__(self, label: str = "Placeholder", *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.label = label

    def _node_fields(self) -> Dict[str, Any]:
        return {"text": self.label}


class Digits(Widget):
    """Large digits drawn with box characters (a ``digits`` node)."""

    _node_kind: ClassVar[str] = "digits"

    def __init__(self, value: str = "", *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._value = value

    @property
    def value(self) -> str:
        """The digits shown."""
        return self._value

    def update(self, value: str) -> None:
        """Change the digits in place with the runtime's ``set_digits`` operation."""
        self._value = value
        if self.is_mounted:
            self._call("set_digits", key=self._key, text=value)
            self._last_shallow = self._shallow_node()

    def _node_fields(self) -> Dict[str, Any]:
        return {"text": self._value}


class LoadingIndicator(Widget):
    """An animated busy indicator."""

    _node_kind: ClassVar[str] = "loading_indicator"


class Markdown(Widget):
    """Rendered Markdown (a ``markdown`` node). :meth:`update` replaces the source."""

    _node_kind: ClassVar[str] = "markdown"

    def __init__(self, markdown: str = "", *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._markdown = markdown

    @property
    def source(self) -> str:
        """The Markdown source shown."""
        return self._markdown

    def update(self, markdown: str) -> None:
        """Show new Markdown source."""
        self._markdown = markdown
        self.refresh()

    def _node_fields(self) -> Dict[str, Any]:
        return {"source": self._markdown}


class MarkdownViewer(_Stateful):
    """A scrolling, focusable Markdown document (a ``markdown_viewer`` node).

    Up, Down, Page Up, Page Down, Home and End scroll; Left and Right select
    a link and Enter follows it, which posts :class:`MarkdownViewer.LinkClicked`.
    :attr:`headings` lists the document's headings and
    :meth:`scroll_to_heading` brings one into view, which is all a table of
    contents needs.
    """

    _node_kind: ClassVar[str] = "markdown_viewer"
    can_focus: ClassVar[bool] = True
    DEFAULT_CSS = "MarkdownViewer { height: 1fr; }"

    class LinkClicked(Message):
        """Enter or a click activated the link to ``href``."""

        def __init__(self, viewer: "MarkdownViewer", href: str) -> None:
            super().__init__()
            self.markdown_viewer = viewer
            self.href = href

    def __init__(self, markdown: str = "", *, rows: int = 1000, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._markdown = markdown
        self.rows = rows

    @property
    def source(self) -> str:
        """The Markdown source shown."""
        return self._markdown

    def update(self, markdown: str) -> None:
        """Show a new document from its top (the viewer remounts)."""
        self._markdown = markdown
        self._remount()

    @property
    def headings(self) -> List[Tuple[int, str]]:
        """The ``(level, title)`` of each heading, in document order.

        Needs a running app, because the runtime's Markdown parser finds them.
        """
        if self._app is None:
            return []
        found = self._call("markdown_headings", source=self._markdown)
        return [(int(heading["level"]), str(heading["title"])) for heading in found]

    def scroll_to_heading(self, index: int) -> None:
        """Scroll so the zero-based heading ``index`` is at the top."""
        if self.is_mounted:
            self._call("jump_markdown", key=self._key, heading=index)

    def _node_fields(self) -> Dict[str, Any]:
        return {"source": self._markdown, "rows": self.rows}

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        target = outcome.get("target")
        if outcome.get("kind") == "text_activated" and isinstance(target, dict) \
                and isinstance(target.get("link"), str):
            self._post(MarkdownViewer.LinkClicked(self, target["link"]))


# Past the last line: the runtime clamps a log offset to its end.
_LOG_END = 2**31 - 1


class Log(Widget):
    """An append-only log (a ``log`` node).

    Writes after mount go straight to the runtime with ``append_log_lines``;
    they never resubmit the scene.
    """

    _node_kind: ClassVar[str] = "log"
    can_focus: ClassVar[bool] = True

    def __init__(self, *, max_lines: Optional[int] = None, auto_scroll: bool = True,
                 rows: int = 10, name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.max_lines = max_lines
        self.auto_scroll = auto_scroll
        self.rows = rows
        self._buffer: List[str] = []
        self._partial = ""
        self._line_count = 0

    @property
    def line_count(self) -> int:
        """The number of complete lines written since the last :meth:`clear`."""
        return self._line_count

    def write(self, text: str) -> "Log":
        """Write text; complete lines are shown, a trailing partial line waits."""
        lines = (self._partial + text).split("\n")
        self._partial = lines.pop()
        if lines:
            self.write_lines(lines)
        return self

    def write_line(self, line: str) -> "Log":
        """Append one line; returns the log for chaining."""
        return self.write_lines([line])

    def write_lines(self, lines: Iterable[str]) -> "Log":
        """Append lines, scrolling to the end when ``auto_scroll`` is set; returns the log."""
        lines = [str(line) for line in lines]
        self._line_count += len(lines)
        if self.is_mounted:
            self._call("append_log_lines", key=self._key, lines=lines,
                       scroll_end=self.auto_scroll)
        else:
            self._buffer.extend(lines)
        return self

    def clear(self) -> "Log":
        """Remove every line; returns the log for chaining."""
        self._buffer = []
        self._partial = ""
        self._line_count = 0
        if self.is_mounted:
            self._call("clear_log", key=self._key)
        return self

    def _scroll_log(self, x: Optional[int], y: Optional[int]) -> None:
        def scroll(key: int) -> None:
            if x is None or y is None:
                current = self._call("widget_state", key=key)["scroll"]
                fields = {"x": current[0] if x is None else x, "y": current[1] if y is None else y}
            else:
                fields = {"x": x, "y": y}
            self._call("scroll_log", key=key, **fields)

        self._when_synced(scroll)

    def scroll_to(self, x: Optional[int] = None, y: Optional[int] = None, *,
                  animate: bool = False, duration: Optional[float] = None,
                  force: bool = False) -> None:
        """Scroll the log to column ``x`` and line ``y``; an omitted axis stays where it is.

        A log scrolls at once, so ``animate``, ``duration`` and ``force`` have
        no effect. Scrolling back to the last line resumes following the tail
        when ``auto_scroll`` is set.
        """
        self._scroll_log(None if x is None else max(0, int(x)),
                         None if y is None else max(0, int(y)))

    def scroll_relative(self, x: Optional[int] = None, y: Optional[int] = None, *,
                        animate: bool = False, duration: Optional[float] = None,
                        force: bool = False) -> None:
        """Scroll the log by ``x`` columns and ``y`` lines (negative values go back)."""
        def scroll(key: int) -> None:
            current = self._call("widget_state", key=key)["scroll"]
            self._call("scroll_log", key=key, x=max(0, current[0] + int(x or 0)),
                       y=max(0, current[1] + int(y or 0)))

        self._when_synced(scroll)

    def scroll_home(self, *, animate: bool = False, duration: Optional[float] = None,
                    force: bool = False) -> None:
        """Scroll to the first line, which stops following the tail."""
        self._scroll_log(0, 0)

    def scroll_end(self, *, animate: bool = False, duration: Optional[float] = None,
                   force: bool = False) -> None:
        """Scroll to the last line, which resumes following the tail when ``auto_scroll`` is set."""
        self._scroll_log(0, _LOG_END)

    @property
    def scroll_offset(self) -> Tuple[int, int]:
        """The log's scroll offset as ``(column, line)``."""
        if self._key is None or not self.is_mounted:
            raise MountError(f"{self!r} is not mounted")
        x, y = self._call("widget_state", key=self._key)["scroll"]
        return int(x), int(y)

    def _on_mounted(self) -> None:
        if self._buffer:
            buffered, self._buffer = self._buffer, []
            self._call("append_log_lines", key=self._key, lines=buffered,
                       scroll_end=self.auto_scroll)

    def _node_fields(self) -> Dict[str, Any]:
        fields: Dict[str, Any] = {"rows": self.rows, "follow_tail": self.auto_scroll}
        if self.max_lines is not None:
            fields["max_lines"] = self.max_lines
        return fields


class ProgressBar(Widget):
    """A progress bar with percentage and ETA (a ``progress_bar`` node)."""

    _node_kind: ClassVar[str] = "progress_bar"

    def __init__(self, total: Optional[float] = None, *, show_bar: bool = True,
                 show_percentage: bool = True, show_eta: bool = True,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.total = total
        self.progress = 0.0
        self.show_bar = show_bar
        self.show_percentage = show_percentage
        self.show_eta = show_eta

    @property
    def percentage(self) -> Optional[float]:
        """Progress as a fraction from 0 to 1, or ``None`` while the total is unknown or zero."""
        if not self.total:
            return None
        return min(1.0, self.progress / self.total)

    def advance(self, advance: float = 1) -> None:
        """Add ``advance`` to the progress."""
        self.update(advance=advance)

    def update(self, *, total: Optional[float] = None, progress: Optional[float] = None,
               advance: Optional[float] = None) -> None:
        """Set the total or the progress, or add ``advance`` to the progress, and redraw."""
        if total is not None:
            self.total = total
        if progress is not None:
            self.progress = progress
        if advance is not None:
            self.progress += advance
        self.refresh()

    def _node_fields(self) -> Dict[str, Any]:
        fields: Dict[str, Any] = {"progress": self.progress}
        if self.total is not None:
            fields["total"] = self.total
        for name in ("show_bar", "show_percentage", "show_eta"):
            if not getattr(self, name):
                fields[name] = False
        return fields


class Sparkline(Widget):
    """A one-row chart of recent values (a ``sparkline`` node)."""

    _node_kind: ClassVar[str] = "sparkline"

    def __init__(self, data: Sequence[float] = (), *, columns: Optional[int] = None,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._data = [float(value) for value in data]
        self.columns = columns

    @property
    def data(self) -> List[float]:
        """The values drawn; setting them redraws the sparkline."""
        return list(self._data)

    @data.setter
    def data(self, values: Sequence[float]) -> None:
        self._data = [float(value) for value in values]
        self.refresh()

    def _node_fields(self) -> Dict[str, Any]:
        return {"samples": [int(round(value)) for value in self._data],
                "columns": self.columns or max(1, len(self._data))}


class DataTable(_Stateful, Generic[T]):
    """Rows and columns with a cursor (a ``table`` node).

    Column and row keys are strings; :meth:`add_row` returns the row key.
    Moving the cursor posts :class:`DataTable.RowHighlighted` and Enter
    posts :class:`DataTable.RowSelected` and :class:`DataTable.CellSelected`.
    """

    _node_kind: ClassVar[str] = "table"
    can_focus: ClassVar[bool] = True

    class RowHighlighted(Message):
        """The cursor moved to a row; ``cursor_row`` is its index and ``row_key`` its key."""

        def __init__(self, data_table: "DataTable[Any]", cursor_row: int, row_key: str) -> None:
            super().__init__()
            self.data_table = data_table
            self.cursor_row = cursor_row
            self.row_key = row_key

    class RowSelected(Message):
        """A row was activated with Enter or a click."""

        def __init__(self, data_table: "DataTable[Any]", cursor_row: int, row_key: str) -> None:
            super().__init__()
            self.data_table = data_table
            self.cursor_row = cursor_row
            self.row_key = row_key

    class CellSelected(Message):
        """A cell was activated; ``value`` is its content. Posted after :class:`DataTable.RowSelected`."""

        def __init__(self, data_table: "DataTable[Any]", value: Any, row_key: str,
                     column_key: str) -> None:
            super().__init__()
            self.data_table = data_table
            self.value = value
            self.row_key = row_key
            self.column_key = column_key

    class HeaderSelected(Message):
        """A column header was selected; ``column_key`` and ``label`` identify the column."""

        def __init__(self, data_table: "DataTable[Any]", column_key: str, label: str) -> None:
            super().__init__()
            self.data_table = data_table
            self.column_key = column_key
            self.label = label

    def __init__(self, *, show_header: bool = True, show_cursor: bool = True,
                 height: Optional[int] = None, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.show_header = show_header
        self.show_cursor = show_cursor
        self.height = height
        self._columns: List[Dict[str, Any]] = []
        self._rows: List[Dict[str, Any]] = []
        self._ids = 0

    def _next_id(self) -> int:
        self._ids += 1
        return self._ids

    @property
    def row_count(self) -> int:
        """The number of rows."""
        return len(self._rows)

    @property
    def columns(self) -> List[str]:
        """The column keys, in order."""
        return [column["name"] for column in self._columns]

    @property
    def rows(self) -> List[str]:
        """The row keys, in order."""
        return [row["name"] for row in self._rows]

    def add_column(self, label: str, *, width: Optional[int] = None,
                   key: Optional[str] = None) -> str:
        """Add a column and return its key (``key``, or the label); keys must be unique."""
        name = key or label
        if any(column["name"] == name for column in self._columns):
            raise ValueError(f"duplicate column key {name!r}")
        self._columns.append({"id": self._next_id(), "name": name, "label": label,
                              "width": width})
        self.refresh()
        return name

    def add_columns(self, *labels: str) -> List[str]:
        """Add a column per label and return their keys."""
        return [self.add_column(label) for label in labels]

    def add_row(self, *cells: Any, key: Optional[str] = None) -> str:
        """Add a row of cells and return its key; a key is generated when none is given."""
        name = key if key is not None else f"row-{len(self._rows)}-{self._ids + 1}"
        if any(row["name"] == name for row in self._rows):
            raise ValueError(f"duplicate row key {name!r}")
        self._rows.append({"id": self._next_id(), "name": name, "cells": list(cells)})
        self.refresh()
        return name

    def add_rows(self, rows: Iterable[Sequence[Any]]) -> List[str]:
        """Add rows of cells and return their keys."""
        return [self.add_row(*row) for row in rows]

    def remove_row(self, row_key: str) -> None:
        """Remove the row with key ``row_key``."""
        self._rows = [row for row in self._rows if row["name"] != row_key]
        self.refresh()

    def clear(self, columns: bool = False) -> None:
        """Remove every row, and every column too when ``columns`` is true."""
        self._rows = []
        if columns:
            self._columns = []
        self.refresh()

    def _row(self, row_key: str) -> Dict[str, Any]:
        for row in self._rows:
            if row["name"] == row_key:
                return row
        raise LookupError(f"no row {row_key!r}")

    def get_row(self, row_key: str) -> List[Any]:
        """The cells of the row with key ``row_key``."""
        return list(self._row(row_key)["cells"])

    def get_cell(self, row_key: str, column_key: str) -> Any:
        """The value in the given row and column, or ``None`` when the row is shorter."""
        cells = self._row(row_key)["cells"]
        index = self.columns.index(column_key)
        return cells[index] if index < len(cells) else None

    def update_cell(self, row_key: str, column_key: str, value: Any) -> None:
        """Set the value in the given row and column and redraw the table."""
        cells = self._row(row_key)["cells"]
        index = self.columns.index(column_key)
        while len(cells) <= index:
            cells.append("")
        cells[index] = value
        self.refresh()

    def sort(self, *columns: str, key: Optional[Callable[[Any], Any]] = None,
             reverse: bool = False) -> "DataTable[T]":
        """Sort the rows by the values in ``columns`` (column keys), in order of priority.

        Without columns the rows sort by all their values. ``key`` receives
        the value of the one column, or a tuple of the values of several, and
        returns what to compare. The sort is stable; returns the table.
        """
        indexes = [self.columns.index(column) for column in columns]

        def value(row: Dict[str, Any]) -> Any:
            cells = row["cells"]
            values = [cells[index] if index < len(cells) else None
                      for index in (indexes or range(len(self._columns)))]
            result: Any = values[0] if len(indexes) == 1 else tuple(values)
            return key(result) if key is not None else result

        self._rows.sort(key=value, reverse=reverse)
        self.refresh()
        return self

    def move_cursor(self, *, row: Optional[int] = None, column: Optional[int] = None,
                    animate: bool = False, scroll: bool = True) -> None:
        """Move the cursor to the row and column indexes given; an omitted one stays.

        ``scroll=False`` keeps the viewport where it is, and ``animate=True``
        scrolls to the cursor over 200 ms of the session clock.
        """
        fields: Dict[str, Any] = {}
        if row is not None:
            if not 0 <= row < len(self._rows):
                raise IndexError(f"row index {row} is out of range")
            fields["row"] = self._rows[row]["id"]
        if column is not None:
            if not 0 <= column < len(self._columns):
                raise IndexError(f"column index {column} is out of range")
            fields["column"] = self._columns[column]["id"]
        if not scroll:
            fields["reveal"] = False
        if animate:
            fields["animate"] = True
        self._when_synced(lambda key: self._call("move_table_cursor", key=key, **fields))

    def _node_fields(self) -> Dict[str, Any]:
        columns = []
        for column in self._columns:
            entry: Dict[str, Any] = {"key": column["id"], "header": column["label"]}
            if column["width"] is not None:
                entry["width"] = column["width"]
            columns.append(entry)
        rows = [{"key": row["id"], "cells": {
            str(column["id"]): str(row["cells"][index]) if index < len(row["cells"]) else ""
            for index, column in enumerate(self._columns)}} for row in self._rows]
        fields: Dict[str, Any] = {"columns": columns, "rows": rows}
        options: Dict[str, Any] = {}
        if not self.show_header:
            options["header"] = False
        if self.height is not None:
            options["height"] = self.height
        if options:
            fields["options"] = options
        if not self.show_cursor:
            fields["show_cursor"] = False
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        kind = outcome.get("kind")
        if kind == "table_selected":
            position = outcome["position"]
            index = next((i for i, row in enumerate(self._rows)
                          if row["id"] == position.get("row")), None)
            if index is None:
                return
            row = self._rows[index]
            if outcome.get("activated"):
                self._post(DataTable.RowSelected(self, index, row["name"]))
                column = next((c for c in self._columns if c["id"] == position.get("column")),
                              None)
                if column is not None:
                    self._post(DataTable.CellSelected(
                        self, self.get_cell(row["name"], column["name"]), row["name"],
                        column["name"]))
            else:
                self._post(DataTable.RowHighlighted(self, index, row["name"]))
        elif kind == "table_header_selected":
            column = next((c for c in self._columns if c["id"] == outcome.get("column")), None)
            if column is not None:
                self._post(DataTable.HeaderSelected(self, column["name"], column["label"]))


class TreeNode(Generic[T]):
    """A node of a :class:`Tree`, with a label, optional data and children."""

    def __init__(self, tree: "Tree[T]", label: str, data: Optional[T], *,
                 expand: bool = False, allow_expand: bool = True) -> None:
        self.tree = tree
        self.label = label
        self.data = data
        self.children: List[TreeNode[T]] = []
        self.parent: Optional[TreeNode[T]] = None
        self._expand = expand
        self._allow_expand = allow_expand
        self.id = tree._next_node_id()
        tree._nodes[self.id] = self

    def add(self, label: str, data: Optional[T] = None, *, expand: bool = False,
            allow_expand: bool = True) -> "TreeNode[T]":
        """Add a child branch and return it."""
        node = TreeNode(self.tree, label, data, expand=expand, allow_expand=allow_expand)
        node.parent = self
        self.children.append(node)
        self.tree.refresh()
        return node

    def add_leaf(self, label: str, data: Optional[T] = None) -> "TreeNode[T]":
        """Add a child that cannot be expanded and return it."""
        return self.add(label, data, allow_expand=False)

    def expand(self) -> "TreeNode[T]":
        """Show the node's children; returns the node for chaining."""
        self._expand = True
        return self

    def remove_children(self) -> None:
        """Remove the node's children."""
        self.children = []
        self.tree.refresh()

    @property
    def is_expanded(self) -> bool:
        """Whether the node's children are shown."""
        return self._expand

    def _entry(self) -> Dict[str, Any]:
        entry: Dict[str, Any] = {"key": self.id, "label": self.label}
        if self.children or self._allow_expand:
            entry["children"] = {"branch": [child._entry() for child in self.children]}
        return entry

    def __repr__(self) -> str:
        return f"TreeNode({self.label!r})"


class Tree(_Stateful, Generic[T]):
    """An expandable tree (a ``tree`` node) with a root :class:`TreeNode`."""

    _node_kind: ClassVar[str] = "tree"
    can_focus: ClassVar[bool] = True

    class NodeHighlighted(Message):
        """The cursor moved to ``node``."""

        def __init__(self, tree: "Tree[Any]", node: TreeNode[Any]) -> None:
            super().__init__()
            self.tree = tree
            self.node = node

    class NodeSelected(Message):
        """``node`` was activated with Enter or a click."""

        def __init__(self, tree: "Tree[Any]", node: TreeNode[Any]) -> None:
            super().__init__()
            self.tree = tree
            self.node = node

    class NodeExpanded(Message):
        """``node`` was expanded."""

        def __init__(self, tree: "Tree[Any]", node: TreeNode[Any]) -> None:
            super().__init__()
            self.tree = tree
            self.node = node

    class NodeCollapsed(Message):
        """``node`` was collapsed."""

        def __init__(self, tree: "Tree[Any]", node: TreeNode[Any]) -> None:
            super().__init__()
            self.tree = tree
            self.node = node

    def __init__(self, label: str, data: Optional[T] = None, *, rows: int = 10,
                 show_root: bool = True, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._node_ids = 0
        self._nodes: Dict[int, TreeNode[T]] = {}
        self.root: TreeNode[T] = TreeNode(self, label, data, expand=True)
        self.rows = rows
        self.show_root = show_root
        self.cursor_node: Optional[TreeNode[T]] = None

    def _next_node_id(self) -> int:
        self._node_ids += 1
        return self._node_ids

    def get_node_by_id(self, node_id: int) -> TreeNode[T]:
        """The node with id ``node_id``; raises ``KeyError`` when there is none."""
        return self._nodes[node_id]

    def _node_fields(self) -> Dict[str, Any]:
        entries = [self.root._entry()] if self.show_root else \
            [child._entry() for child in self.root.children]
        expanded = [node.id for node in self._nodes.values() if node._expand]
        return {"rows": self.rows, "entries": entries, "expanded": expanded}

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        node = self._nodes.get(outcome.get("item", -1))
        if node is None:
            return
        kind = outcome.get("kind")
        if kind == "cursor":
            self.cursor_node = node
            self._post(Tree.NodeHighlighted(self, node))
        elif kind == "activated":
            self.cursor_node = node
            self._post(Tree.NodeSelected(self, node))
        elif kind == "tree_expanded":
            node._expand = bool(outcome.get("expanded"))
            self._last_shallow = self._shallow_node()
            self._post(Tree.NodeExpanded(self, node) if node._expand
                       else Tree.NodeCollapsed(self, node))
