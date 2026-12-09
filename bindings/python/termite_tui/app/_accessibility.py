"""Accessibility overrides for widgets: roles, names, live regions (ABI 1.140)."""

from __future__ import annotations

from dataclasses import dataclass, replace
from typing import TYPE_CHECKING, Any, Dict, FrozenSet, Mapping, Optional

from typing import TypedDict

if TYPE_CHECKING:
    from ._widget import Widget

#: The WAI-ARIA 1.2 roles the runtime accepts in an ``accessible`` override.
ROLES: FrozenSet[str] = frozenset((
    "application", "dialog", "alertdialog", "region", "group", "banner", "contentinfo",
    "heading", "text", "paragraph", "button", "checkbox", "switch", "radio", "radiogroup",
    "combobox", "listbox", "option", "list", "listitem", "tree", "treeitem", "table", "grid",
    "row", "columnheader", "rowheader", "cell", "gridcell", "tablist", "tab", "tabpanel",
    "textbox", "searchbox", "document", "log", "status", "alert", "timer", "progressbar",
    "meter", "slider", "img", "figure", "separator", "scrollbar", "toolbar", "menu", "menuitem",
    "tooltip", "none",
))

#: Live-region politeness values: ``off`` keeps the built-in behaviour off.
LIVE: FrozenSet[str] = frozenset(("off", "polite", "assertive"))


def check_role(role: Optional[str]) -> Optional[str]:
    if role is not None and role not in ROLES:
        raise ValueError(f"unknown accessibility role {role!r}; use a WAI-ARIA 1.2 role such "
                         "as 'button', 'img' or 'status'")
    return role


def check_live(live: Optional[str]) -> Optional[str]:
    if live is not None and live not in LIVE:
        raise ValueError(f"live must be 'off', 'polite' or 'assertive', not {live!r}")
    return live


@dataclass(frozen=True)
class Accessible:
    """How assistive technology sees a widget, on top of the built-in mapping.

    Every field left at ``None`` keeps what the runtime derives from the
    widget (a button's label, a checkbox's state). ``role`` is a WAI-ARIA
    1.2 role name, ``live`` is ``"polite"``, ``"assertive"`` or ``"off"``,
    and ``hidden=True`` removes a decorative widget and its children from
    the accessibility tree. The relationships name other mounted widgets;
    one that is not mounted is left out. Rendering never changes.
    """

    name: Optional[str] = None
    description: Optional[str] = None
    role: Optional[str] = None
    live: Optional[str] = None
    hidden: bool = False
    value_text: Optional[str] = None
    role_description: Optional[str] = None
    labelled_by: Optional["Widget"] = None
    described_by: Optional["Widget"] = None
    controls: Optional["Widget"] = None

    def __post_init__(self) -> None:
        check_role(self.role)
        check_live(self.live)

    def with_changes(self, **changes: Any) -> "Accessible":
        """A copy with some fields replaced."""
        return replace(self, **changes)

    def node_field(self, owner: "Widget") -> Optional[Dict[str, Any]]:
        """The scene ``accessible`` object of ``owner``, or None when nothing is overridden."""
        field: Dict[str, Any] = {}
        for name in ("role", "name", "description", "value_text", "live", "role_description"):
            value = getattr(self, name)
            if value is not None:
                field[name] = value
        for name in ("labelled_by", "described_by", "controls"):
            widget = getattr(self, name)
            if widget is not None and _same_view(owner, widget):
                field[name] = widget._key
        if self.hidden:
            field["hidden"] = True
        return field or None


def _same_view(owner: "Widget", other: "Widget") -> bool:
    """Whether ``other`` is mounted in the app on the same screen as ``owner``."""
    from ._widget import MountError
    app = owner._app
    if app is None or other._key is None or app._widgets.get(other._key) is not other:
        return False
    try:
        return other.screen is owner.screen
    except MountError:
        return False


class AccessibleOptions(TypedDict, total=False):
    """The accessibility keyword arguments every widget constructor accepts."""

    accessible_name: Optional[str]
    accessible_description: Optional[str]
    role: Optional[str]
    live: Optional[str]
    accessible_hidden: bool


_KEYWORDS = {"accessible_name": "name", "accessible_description": "description",
             "role": "role", "live": "live", "accessible_hidden": "hidden"}


def accessible_from(options: Mapping[str, Any]) -> Accessible:
    """Build an :class:`Accessible` from widget keyword arguments."""
    unknown = set(options) - set(_KEYWORDS)
    if unknown:
        raise TypeError(f"unexpected keyword argument {sorted(unknown)[0]!r}")
    return Accessible(**{_KEYWORDS[name]: value for name, value in options.items()
                         if value is not None})


def pop_accessible_options(options: Dict[str, Any]) -> Dict[str, Any]:
    """Remove the accessibility keywords from a widget's free-form options."""
    return {name: options.pop(name) for name in list(options) if name in _KEYWORDS}
