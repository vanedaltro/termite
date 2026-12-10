"""Layout containers."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any, ClassVar, Dict, List, Literal, Optional, Sequence, Union

from ..app._message import Message
from ..app._widget import Widget

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ..app._accessibility import AccessibleOptions


#: The ``orientation`` of :class:`Split` and :class:`Rule`.
Orientation = Literal["horizontal", "vertical"]


class Container(Widget):
    """A vertical container (a ``column`` node)."""

    _node_kind: ClassVar[str] = "column"


class Vertical(Container):
    """Children stacked top to bottom (a ``column`` node)."""


class Horizontal(Container):
    """Children side by side (a ``row`` node)."""

    _node_kind: ClassVar[str] = "row"


class VerticalScroll(Vertical):
    """A column that scrolls vertically when its children overflow."""

    DEFAULT_CSS = "VerticalScroll { overflow-y: auto; height: 1fr; }"


class ScrollView(VerticalScroll):
    """A scrolling column; another name for :class:`VerticalScroll`.

    .. deprecated:: 0.6
       Use :class:`VerticalScroll`. Textual's ``ScrollView`` is a different
       widget (a base for content that draws itself), so 0.7 removes the name.
    """

    DEFAULT_CSS = "ScrollView { overflow-y: auto; height: 1fr; }"


class HorizontalScroll(Horizontal):
    """A row that scrolls horizontally when its children overflow."""

    DEFAULT_CSS = "HorizontalScroll { overflow-x: auto; }"


class Grid(Container):
    """A stylesheet grid: set ``grid-size``, ``grid-columns`` and ``grid-gutter`` in CSS."""

    DEFAULT_CSS = "Grid { layout: grid; grid-size: 2; }"


class Center(Container):
    """Centres its children horizontally."""

    DEFAULT_CSS = "Center { align: center top; }"


class Middle(Container):
    """Centres its children vertically."""

    DEFAULT_CSS = "Middle { align: left middle; }"


class Split(Widget):
    """Resizable panes with a divider between neighbours (a ``split`` node).

    Each child becomes one pane. ``sizes`` optionally gives each pane's
    initial length in cells (``int``) or as a fraction (``float``).
    """

    _node_kind: ClassVar[str] = "split"

    class Resized(Message):
        """The user dragged a divider or collapsed a pane."""

        def __init__(self, split: "Split", sizes: List[int], collapsed: List[bool]) -> None:
            super().__init__()
            self.split = split
            self.sizes = sizes
            self.collapsed = collapsed

    def __init__(self, *children: Widget, orientation: Orientation = "horizontal",
                 sizes: Optional[Sequence[Union[int, float, None]]] = None,
                 collapsible: bool = False, step: int = 1, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(*children, name=name, id=id, classes=classes, **accessibility)
        if orientation not in ("horizontal", "vertical"):
            raise ValueError("orientation must be 'horizontal' or 'vertical'")
        self.orientation = orientation
        self.sizes = list(sizes) if sizes is not None else []
        self.collapsible = collapsible
        self.step = step

    def _node_fields(self) -> Dict[str, Any]:
        return {"orientation": self.orientation, "step": self.step}

    def _attach_children(self, node: Dict[str, Any]) -> None:
        panes: List[Dict[str, Any]] = []
        for index, child in enumerate(self._children):
            pane: Dict[str, Any] = {"node": child._build()}
            size = self.sizes[index] if index < len(self.sizes) else None
            if isinstance(size, float):
                pane["size"] = {"fraction": size}
            elif isinstance(size, int):
                pane["size"] = {"cells": size}
            if self.collapsible:
                pane["collapsible"] = True
            panes.append(pane)
        node["panes"] = panes

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") == "split_resized":
            self._post(Split.Resized(self, list(outcome["sizes"]), list(outcome["collapsed"])))


class TabPane(Container):
    """One page of a :class:`TabbedContent`, titled ``title``."""

    def __init__(self, title: str, *children: Widget, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(*children, name=name, id=id, classes=classes, disabled=disabled,
                         **accessibility)
        self.title = title


class TabbedContent(Widget):
    """Tabs over :class:`TabPane` children (a ``panes`` node in ``tabs`` mode).

    ``TabbedContent("A", "B")`` with plain children titles them in order.
    ``active`` is the id of the visible pane; assigning it switches pages
    with the runtime's ``set_pane`` operation.
    """

    _node_kind: ClassVar[str] = "panes"

    class TabActivated(Message):
        """The user switched to another pane."""

        def __init__(self, tabbed_content: "TabbedContent", pane: Optional[TabPane]) -> None:
            super().__init__()
            self.tabbed_content = tabbed_content
            self.pane = pane

    def __init__(self, *titles: str, initial: Optional[str] = None,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self._titles = list(titles)
        self._active = initial

    def _add_child(self, child: Widget) -> None:
        if not isinstance(child, TabPane):
            index = len(self._children)
            title = self._titles[index] if index < len(self._titles) else f"Tab {index + 1}"
            pane = TabPane(title)
            pane._add_child(child)
            child = pane
        super()._add_child(child)

    @property
    def active(self) -> Optional[str]:
        """The id of the shown pane; setting it shows that pane."""
        return self._active

    @active.setter
    def active(self, pane_id: str) -> None:
        pane = self.get_pane(pane_id)
        self._active = pane_id
        if self.is_mounted and pane._key is not None:
            self._call("set_pane", key=self._key, pane=pane._key)
            self._last_shallow = self._shallow_node()

    @property
    def active_pane(self) -> Optional[TabPane]:
        """The shown pane: the one with the :attr:`active` id, or the first pane."""
        for child in self._children:
            if isinstance(child, TabPane) and (self._active is None or child.id == self._active):
                return child
        return None

    def get_pane(self, pane_id: str) -> TabPane:
        """The pane with id ``pane_id``; raises ``LookupError`` when there is none."""
        for child in self._children:
            if isinstance(child, TabPane) and child.id == pane_id:
                return child
        raise LookupError(f"no pane with id {pane_id!r}")

    def _node_fields(self) -> Dict[str, Any]:
        fields: Dict[str, Any] = {"mode": "tabs"}
        pane = self.active_pane
        if pane is not None and pane._key is not None:
            fields["active"] = pane._key
        return fields

    def _attach_children(self, node: Dict[str, Any]) -> None:
        node["items"] = [{"label": child.title if isinstance(child, TabPane) else "",
                          "node": child._build()} for child in self._children]

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") != "pane_changed":
            return
        pane = None
        for child in self._children:
            if child._key == outcome.get("pane") and isinstance(child, TabPane):
                pane = child
        self._active = pane.id if pane is not None else None
        self._last_shallow = self._shallow_node()
        self._post(TabbedContent.TabActivated(self, pane))


class Tabs(Widget):
    """A row of tab labels without pages; ``active`` is the selected index."""

    _node_kind: ClassVar[str] = "panes"

    class TabActivated(Message):
        """A tab was activated; ``index`` and ``label`` identify it."""

        def __init__(self, tabs: "Tabs", index: int, label: str) -> None:
            super().__init__()
            self.tabs = tabs
            self.index = index
            self.label = label

    def __init__(self, *labels: str, active: int = 0, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, **accessibility)
        self.labels = list(labels)
        self.active = active
        self._page_keys: List[int] = []

    def _node_fields(self) -> Dict[str, Any]:
        app = self.app
        while len(self._page_keys) < len(self.labels):
            self._page_keys.append(app._next_key())
        fields: Dict[str, Any] = {"mode": "tabs", "items": [
            {"label": label, "node": {"kind": "label", "key": key, "text": ""}}
            for label, key in zip(self.labels, self._page_keys)]}
        if 0 <= self.active < len(self.labels):
            fields["active"] = self._page_keys[self.active]
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") == "pane_changed" and outcome.get("pane") in self._page_keys:
            self.active = self._page_keys.index(outcome["pane"])
            self._last_shallow = self._shallow_node()
            self._post(Tabs.TabActivated(self, self.active, self.labels[self.active]))
