"""Widgets for :mod:`termite_tui.app`, each mapped onto a scene-protocol node kind.

==========================  =========================================
Widget                      Scene node
==========================  =========================================
Label, Static               ``label``
Button                      ``button``
Input                       ``editor`` (``field`` mode)
TextArea (Editor)           ``editor`` (``document`` mode)
Checkbox, Switch            ``choice`` (``checkbox``, ``switch``)
RadioSet                    ``choice`` (``radio``, ``set`` mode)
Select                      ``choice`` (``select``)
ListView                    ``choice`` (``list``)
DataTable                   ``table``
Tree                        ``tree``
Markdown                    ``markdown``
MarkdownViewer              ``markdown_viewer``
Log                         ``log``
ProgressBar                 ``progress_bar``
Sparkline                   ``sparkline``
Chart                       ``chart`` (presentation)
BarChart, Histogram         ``bar_chart``, ``histogram``
Heatmap, BigText            ``heatmap``, ``big_text``
Digits, Rule, Placeholder   ``digits``, ``rule``, ``placeholder``
LoadingIndicator            ``loading_indicator``
Header, Footer              ``header``, ``footer``
TabbedContent, Tabs         ``panes`` (``tabs`` mode)
Split                       ``split``
CustomWidget                ``custom`` (drawing commands)
Container, Vertical         ``column``
Horizontal                  ``row``
Grid, VerticalScroll, ...   ``column`` / ``row`` with default CSS
==========================  =========================================

The public names are those in ``__all__``.

.. deprecated:: 0.6
   ``ScrollView``: use ``VerticalScroll``.
"""

from typing import TYPE_CHECKING as _TYPE_CHECKING, Any as _Any
import warnings as _warnings

from ._charts import BarChart, BigText, Chart, Heatmap, Histogram
from ._containers import (
    Center, Container, Grid, Horizontal, HorizontalScroll, Middle, Orientation, Split,
    TabbedContent, TabPane, Tabs, Vertical, VerticalScroll,
)
from ._controls import (
    Button, ButtonVariant, Checkbox, Editor, Input, InputType, Label, ListItem, ListView,
    RadioSet, Select, Static, Switch, TextArea,
)
from ._custom import Canvas, CustomEvent, CustomWidget, encode_color
from ._data import (
    DataTable, Digits, Footer, Header, LoadingIndicator, Log, Markdown, MarkdownViewer,
    Placeholder, ProgressBar, Rule, Sparkline, Tree, TreeNode,
)

if _TYPE_CHECKING:
    from ._containers import ScrollView as ScrollView
else:
    def __getattr__(name: str) -> _Any:
        if name == "ScrollView":
            _warnings.warn("termite_tui.widgets.ScrollView is deprecated since 0.6 and will be "
                           "removed in 0.7; use VerticalScroll", DeprecationWarning, stacklevel=2)
            from ._containers import ScrollView
            return ScrollView
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "BarChart", "BigText", "Button", "ButtonVariant", "Canvas", "Center", "Chart", "Checkbox",
    "Container", "CustomEvent", "CustomWidget", "DataTable", "Digits", "Editor", "Footer", "Grid",
    "Header", "Heatmap", "Histogram", "Horizontal", "HorizontalScroll", "Input", "InputType",
    "Label", "ListItem", "ListView", "LoadingIndicator", "Log", "Markdown", "MarkdownViewer",
    "Middle", "Orientation", "Placeholder", "ProgressBar", "RadioSet", "Rule", "Select",
    "Sparkline", "Split", "Static", "Switch", "TabbedContent", "TabPane", "Tabs", "TextArea",
    "Tree", "TreeNode", "Vertical", "VerticalScroll", "encode_color",
]
