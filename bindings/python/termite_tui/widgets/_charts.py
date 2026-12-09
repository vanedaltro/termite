"""Charts, plots and big text."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING, Any, ClassVar, Dict, Iterable, List, Mapping, Optional, Sequence, Tuple, Union,
)

from ..app._accessibility import pop_accessible_options
from ..app._message import Message
from ..app._widget import Widget

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ..app._accessibility import AccessibleOptions

Point = Tuple[float, float]


class _Plot(Widget):
    """A plot node without children."""


class Chart(_Plot):
    """A line or scatter chart (a ``chart`` node with a presentation).

    ``datasets`` are mappings with ``points`` (``(x, y)`` pairs or
    ``{"x", "y"}`` objects), and optional ``name``, ``kind`` (``line``,
    ``scatter``, ...) and styles. Further presentation fields (``x``, ``y``,
    ``legend``, ``annotations``, ...) pass through ``options``.
    ``interactive=True`` adds the crosshair, zoom and pan, which post
    :class:`Chart.CursorMoved` and :class:`Chart.ViewChanged`.
    """

    _node_kind: ClassVar[str] = "chart"
    can_focus: ClassVar[bool] = True

    class CursorMoved(Message):
        """The crosshair moved to a data point, or was cleared (``cursor`` is ``None``)."""

        def __init__(self, chart: "Chart", cursor: Optional[Dict[str, Any]]) -> None:
            super().__init__()
            self.chart = chart
            self.cursor = cursor

    class ViewChanged(Message):
        """The visible range changed by zooming or panning; ``view`` holds the new range."""

        def __init__(self, chart: "Chart", view: Dict[str, Any], zoomed: bool) -> None:
            super().__init__()
            self.chart = chart
            self.view = view
            self.zoomed = zoomed

    def __init__(self, datasets: Iterable[Mapping[str, Any]] = (), *, rows: int = 10,
                 interactive: Union[bool, Mapping[str, Any]] = False,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, **options: Any) -> None:
        accessibility = pop_accessible_options(options)
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.datasets: List[Dict[str, Any]] = [self._dataset(entry) for entry in datasets]
        self.rows = rows
        self.interactive = interactive
        self.options = options

    @staticmethod
    def _points(points: Iterable[Any]) -> List[Dict[str, float]]:
        result = []
        for point in points:
            if isinstance(point, Mapping):
                result.append({"x": point["x"], "y": point["y"]})
            else:
                x, y = point
                result.append({"x": x, "y": y})
        return result

    def _dataset(self, entry: Mapping[str, Any]) -> Dict[str, Any]:
        dataset = dict(entry)
        dataset.setdefault("kind", "line")
        dataset["points"] = self._points(dataset.get("points", ()))
        return dataset

    def set_datasets(self, datasets: Iterable[Mapping[str, Any]]) -> None:
        """Replace every dataset and redraw the chart."""
        self.datasets = [self._dataset(entry) for entry in datasets]
        self.refresh()

    def append(self, dataset: Union[int, str], points: Iterable[Any]) -> Dict[str, Any]:
        """Push points onto a mounted chart's dataset (``append_chart_points``)."""
        encoded = self._points(points)
        target = dataset if isinstance(dataset, int) else next(
            i for i, entry in enumerate(self.datasets) if entry.get("name") == dataset)
        self.datasets[target]["points"].extend(encoded)
        if not self.is_mounted:
            return {}
        reply: Dict[str, Any] = self._call("append_chart_points", key=self._key, dataset=dataset,
                                           points=encoded)
        self._last_shallow = self._shallow_node()
        return reply

    def _node_fields(self) -> Dict[str, Any]:
        presentation: Dict[str, Any] = {"rows": self.rows, "datasets": self.datasets}
        presentation.update(self.options)
        fields: Dict[str, Any] = {"presentation": presentation}
        if self.interactive:
            fields["interactive"] = dict(self.interactive) \
                if isinstance(self.interactive, Mapping) else {}
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        kind = outcome.get("kind")
        if kind == "chart_cursor":
            self._post(Chart.CursorMoved(self, outcome.get("cursor")))
        elif kind == "chart_view":
            self._post(Chart.ViewChanged(self, outcome["view"], bool(outcome.get("zoomed"))))


class BarChart(_Plot):
    """Grouped, stacked or percent bars over categories (a ``bar_chart`` node)."""

    _node_kind: ClassVar[str] = "bar_chart"

    def __init__(self, series: Iterable[Mapping[str, Any]], categories: Sequence[str] = (), *,
                 rows: int = 10, name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, **options: Any) -> None:
        accessibility = pop_accessible_options(options)
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.series = [dict(entry) for entry in series]
        self.categories = list(categories)
        self.rows = rows
        self.options = options

    def _node_fields(self) -> Dict[str, Any]:
        return {"rows": self.rows, "categories": self.categories, "series": self.series,
                **self.options}


class Histogram(_Plot):
    """A histogram of raw samples (a ``histogram`` node)."""

    _node_kind: ClassVar[str] = "histogram"

    def __init__(self, samples: Iterable[float], *, rows: int = 10,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, **options: Any) -> None:
        accessibility = pop_accessible_options(options)
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.samples = list(samples)
        self.rows = rows
        self.options = options

    def _node_fields(self) -> Dict[str, Any]:
        return {"rows": self.rows, "samples": self.samples, **self.options}


class Heatmap(_Plot):
    """Rows of values shaded by magnitude (a ``heatmap`` node)."""

    _node_kind: ClassVar[str] = "heatmap"

    def __init__(self, values: Iterable[Iterable[Optional[float]]], *,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, **options: Any) -> None:
        accessibility = pop_accessible_options(options)
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.values = [list(row) for row in values]
        self.options = options

    def _node_fields(self) -> Dict[str, Any]:
        return {"values": self.values, **self.options}


class BigText(_Plot):
    """Large block-character text (a ``big_text`` node).

    :meth:`update` changes the text with the runtime's ``set_big_text``
    operation rather than a resubmission.
    """

    _node_kind: ClassVar[str] = "big_text"

    def __init__(self, text: str = "", *, font: Optional[str] = None,
                 align: Optional[str] = None, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._text = text
        self.font = font
        self.align = align

    @property
    def text(self) -> str:
        """The text drawn in large glyphs."""
        return self._text

    def update(self, text: str) -> None:
        """Show new text; a mounted widget changes with one ``set_big_text`` operation."""
        self._text = text
        if self.is_mounted:
            self._call("set_big_text", key=self._key, text=text)
            self._last_shallow = self._shallow_node()

    def _node_fields(self) -> Dict[str, Any]:
        fields: Dict[str, Any] = {"text": self._text}
        if self.font is not None:
            fields["font"] = self.font
        if self.align is not None:
            fields["align"] = self.align
        return fields
