"""Widgets, screens, composition and selector queries."""

from __future__ import annotations

import inspect
import re
from dataclasses import dataclass
from typing import (
    TYPE_CHECKING, Any, Callable, ClassVar, Dict, FrozenSet, Iterable, Iterator, List, Optional,
    Tuple, Type, TypeVar, Union, overload,
)

from ._accessibility import Accessible, AccessibleOptions, accessible_from, check_live, check_role
from ._binding import BindingType
from ._message import Message, call_with_optional, decorated_handlers, positional_arity
from ._reactive import reactive, reactives

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._app import App, Severity, Timer
    from ._worker import Worker, WorkType

W = TypeVar("W", bound="Widget")
ComposeResult = Iterable["Widget"]

_REGISTRY: Dict[str, Type["Widget"]] = {}


def _no_text(self: "Widget") -> str:
    """Text for a widget without children. Override to draw a custom widget."""
    return ""


_IDENTIFIER = re.compile(r"-?[A-Za-z_][\w-]*\Z")
HIDDEN_CLASS = "-display-none"


class NoMatches(LookupError):
    """No widget matches a query."""


class WrongType(TypeError):
    """The widget a query found is not of the expected type."""


class MountError(RuntimeError):
    """A widget tree was composed or mounted incorrectly."""


def widget_type_names() -> FrozenSet[str]:
    """Names of every Widget subclass, for stylesheet type selectors."""
    return frozenset(_REGISTRY)


def _check_identifier(value: str, what: str) -> str:
    if not isinstance(value, str) or not _IDENTIFIER.match(value):
        raise ValueError(f"{what} {value!r} must be letters, digits, '-' or '_', "
                         "not starting with a digit")
    return value


# ─── Selectors ──────────────────────────────────────────────────────────────


@dataclass(frozen=True)
class _Compound:
    type_name: Optional[str]
    id: Optional[str]
    classes: Tuple[str, ...]

    def matches(self, widget: "Widget") -> bool:
        if self.type_name is not None and self.type_name != "*" and not any(
                cls.__name__ == self.type_name for cls in type(widget).__mro__):
            return False
        if self.id is not None and widget.id != self.id:
            return False
        return all(widget.has_class(name) for name in self.classes)


_SELECTOR_TOKEN = re.compile(r"\s*>\s*|\s+|\*|[A-Za-z_][\w-]*|#-?[\w-]+|\.-?[\w-]+")
_SELECTORS: Dict[str, List[List[Tuple[str, _Compound]]]] = {}


def parse_selector(selector: str) -> List[List[Tuple[str, _Compound]]]:
    """Parse ``"#id"``, ``".cls"``, ``"Type"``, ``"A > B"``, ``"A B"`` and comma lists.

    Each alternative is a list of ``(combinator, compound)`` pairs from the
    leftmost compound; the combinator links the compound to the previous one
    (``" "`` descendant, ``">"`` child, ``""`` for the first).
    """
    cached = _SELECTORS.get(selector)
    if cached is not None:
        return cached
    alternatives: List[List[Tuple[str, _Compound]]] = []
    for text in selector.split(","):
        text = text.strip()
        if not text:
            raise ValueError(f"empty selector in {selector!r}")
        chain: List[Tuple[str, _Compound]] = []
        combinator = ""
        type_name: Optional[str] = None
        ident: Optional[str] = None
        classes: List[str] = []
        started = False
        position = 0

        def finish() -> None:
            nonlocal type_name, ident, classes, started
            if started:
                chain.append((combinator, _Compound(type_name, ident, tuple(classes))))
            type_name, ident, classes, started = None, None, [], False

        while position < len(text):
            match = _SELECTOR_TOKEN.match(text, position)
            if match is None:
                raise ValueError(f"unsupported selector {selector!r} at {text[position:]!r}")
            token = match.group(0)
            position = match.end()
            if not token.strip() or token.strip() == ">":
                finish()
                combinator = ">" if ">" in token else " "
                continue
            if started and token[0] not in "#.":
                raise ValueError(f"unsupported selector {selector!r}")
            started = True
            if token[0] == "#":
                ident = token[1:]
            elif token[0] == ".":
                classes.append(token[1:])
            else:
                type_name = token
        finish()
        if not chain:
            raise ValueError(f"empty selector {selector!r}")
        alternatives.append(chain)
    _SELECTORS[selector] = alternatives
    return alternatives


def match_selector(selector: str, widget: "Widget") -> bool:
    """Whether ``widget`` matches the simple ``selector``."""
    for chain in parse_selector(selector):
        if _match_chain(chain, len(chain) - 1, widget):
            return True
    return False


def _match_chain(chain: List[Tuple[str, _Compound]], index: int, widget: "Widget") -> bool:
    combinator, compound = chain[index]
    if not compound.matches(widget):
        return False
    if index == 0:
        return True
    parent = widget.parent
    if combinator == ">":
        return parent is not None and _match_chain(chain, index - 1, parent)
    while parent is not None:
        if _match_chain(chain, index - 1, parent):
            return True
        parent = parent.parent
    return False


# ─── Composition ────────────────────────────────────────────────────────────


class _ComposeContext:
    def __init__(self) -> None:
        self.stack: List[Widget] = []
        self.result: List[Widget] = []


_CONTEXTS: List[_ComposeContext] = []


def compose(node: "DOMNode") -> List["Widget"]:
    """Run ``node.compose()`` and return its top-level widgets.

    Widgets yielded inside a ``with Container():`` block become that
    container's children; a container leaving its block joins its own
    enclosing container or the result.
    """
    context = _ComposeContext()
    _CONTEXTS.append(context)
    try:
        produced = node.compose()
        if produced is not None:
            for child in produced:
                if not isinstance(child, Widget):
                    raise MountError(f"compose() of {type(node).__name__} yielded "
                                     f"{child!r}, which is not a Widget")
                if context.stack:
                    context.stack[-1]._add_child(child)
                else:
                    context.result.append(child)
    finally:
        _CONTEXTS.pop()
    if context.stack:
        raise MountError("a container context was left open in compose()")
    return context.result


# ─── DOM nodes ──────────────────────────────────────────────────────────────


class DOMNode:
    """What apps, screens and widgets share: reactives, messages, actions and bindings."""

    BINDINGS: ClassVar[List[BindingType]] = []

    def __init__(self) -> None:
        self._computed: Dict[str, Any] = {}

    # Composition -----------------------------------------------------------

    def compose(self) -> ComposeResult:
        """Yield child widgets. Containers can be used as context managers."""
        return ()

    # Reactives --------------------------------------------------------------

    def _reactive_ready(self) -> bool:
        return False

    def _reactive_changed(self, attribute: reactive[Any], old: Any, new: Any) -> None:
        if not self._reactive_ready():
            return
        self._call_watcher(attribute.name, old, new)
        self._refresh_computed()
        if attribute.recompose:
            self._reactive_recompose()
        elif attribute.repaint:
            self._reactive_repaint(attribute.layout)

    def _reactive_recompose(self) -> None:
        pass

    def _reactive_repaint(self, layout: bool) -> None:
        pass

    def _call_watcher(self, name: str, old: Any, new: Any) -> None:
        watcher = getattr(self, f"watch_{name}", None)
        if watcher is None:
            return
        if positional_arity(watcher) >= 2:
            result = watcher(old, new)
        else:
            result = call_with_optional(watcher, new)
        self._handle_result(result)

    def _refresh_computed(self) -> None:
        for name, attribute in reactives(type(self)).items():
            compute = getattr(self, f"compute_{name}", None)
            if compute is None:
                continue
            value = compute()
            previous = self._computed.get(name, attribute)
            self._computed[name] = value
            if previous is not attribute and previous != value:
                self._call_watcher(name, previous, value)

    def _init_reactives(self) -> None:
        """Seed computed values and run ``init`` watchers once, at mount."""
        for name, attribute in reactives(type(self)).items():
            compute = getattr(self, f"compute_{name}", None)
            value = compute() if compute is not None else attribute._stored(self)
            if compute is not None:
                self._computed[name] = value
            if attribute.init:
                watcher = getattr(self, f"watch_{name}", None)
                if watcher is not None:
                    if positional_arity(watcher) >= 2:
                        self._handle_result(watcher(value, value))
                    else:
                        self._handle_result(call_with_optional(watcher, value))

    def _handle_result(self, result: Any) -> None:
        app = self._app_or_none()
        if app is not None:
            app._handle_result(result, self)
        elif hasattr(result, "__await__"):
            raise TypeError("an async handler needs an asyncio-driven app")

    def _app_or_none(self) -> Optional["App[Any]"]:
        return None

    # Messages ---------------------------------------------------------------

    def _message_parent(self) -> Optional["DOMNode"]:
        return None

    def _handle_message(self, message: Message) -> None:
        """Run this node's handlers for ``message``."""
        for handler in self._message_handlers(message):
            self._handle_result(call_with_optional(handler, message))

    def _message_handlers(self, message: Message) -> Iterator[Callable[..., Any]]:
        """This node's handlers for ``message``, in order.

        The generator checks :meth:`Message.stop` after each handler returns,
        so the asyncio loop can await an ``async def`` handler before asking
        for the next one.
        """
        called = set()
        for method_name, (message_type, selector, attributes) in decorated_handlers(type(self)):
            if not isinstance(message, message_type) or method_name in called:
                continue
            if selector is not None:
                control = message.control
                if control is None or not match_selector(selector, control):
                    continue
            if attributes and not all(
                    isinstance(getattr(message, name, None), Widget)
                    and match_selector(value, getattr(message, name))
                    for name, value in attributes.items()):
                continue
            called.add(method_name)
            yield getattr(self, method_name)
            if message.is_stopped:
                return
        handler = getattr(self, message.handler_name, None)
        if handler is not None and message.handler_name not in called:
            yield handler

    def post_message(self, message: Message) -> bool:
        """Queue ``message``; it is handled here, then by each ancestor in turn."""
        app = self._app_or_none()
        if app is None:
            return False
        app._queue_message(message, self)
        return True

    # Workers ----------------------------------------------------------------

    def run_worker(self, work: "WorkType", *, name: str = "", group: str = "default",
                   description: str = "", exit_on_error: bool = True, start: bool = True,
                   exclusive: bool = False, thread: bool = False) -> "Worker[Any]":
        """Run ``work`` in the background and return its :class:`Worker`.

        ``work`` is a coroutine, a coroutine function, or (with
        ``thread=True``) a plain callable that runs in a thread. The worker
        belongs to this node: it is cancelled when the node unmounts or the
        app exits, and it posts :class:`Worker.StateChanged` here.
        ``exclusive=True`` first cancels this node's workers in ``group``.
        """
        from ._worker import Worker, WorkerDeclarationError
        app = self._app_or_none()
        if app is None:
            raise MountError("run_worker() needs a running app")
        if not thread and callable(work) and not inspect.iscoroutinefunction(work) \
                and not inspect.iscoroutinefunction(getattr(work, "func", None)):
            raise WorkerDeclarationError(
                f"{work!r} is not a coroutine function; pass thread=True to run it in a thread")
        worker: Worker[Any] = Worker(self, work, name=name, group=group,
                                     description=description, exit_on_error=exit_on_error,
                                     thread=thread, exclusive=exclusive)
        worker._app = app
        if exclusive:
            app.workers.cancel_group(self, group)
        app.workers._add(worker)
        if start:
            worker.start()
        return worker

    # Actions ----------------------------------------------------------------

    def run_action(self, action: str) -> None:
        """Run an action string such as ``"increment"``, ``"app.quit"`` or ``"set(3)"``."""
        app = self._app_or_none()
        if app is None:
            raise MountError("run_action() needs a running app")
        app._run_action(action, self)


class Widget(DOMNode):
    """A node of the interface, rendered onto one scene-protocol node.

    Subclass it and implement :meth:`compose` to build a widget from others,
    or :meth:`render` to show a line of text. Ids and classes are strings;
    the runtime's integer keys are allocated internally and stay stable while
    the widget is mounted.
    """

    DEFAULT_CSS: ClassVar[str] = ""
    can_focus: ClassVar[bool] = False
    _node_kind: ClassVar[str] = "column"

    def __init_subclass__(cls, **kwargs: Any) -> None:
        super().__init_subclass__(**kwargs)
        if not cls.__name__.startswith("_"):
            _REGISTRY[cls.__name__] = cls

    def __init__(self, *children: "Widget", name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False, **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__()
        self._id = None if id is None else _check_identifier(id, "id")
        self._classes: List[str] = []
        for value in (classes or "").split():
            self._add_class_name(value)
        self.name = name
        self._children: List[Widget] = []
        self._parent: Optional[Widget] = None
        self._app: Optional[App[Any]] = None
        self._key: Optional[int] = None
        self._mounted = False
        self._composed = False
        self._previous: Optional[Widget] = None
        self._last_shallow: Optional[Dict[str, Any]] = None
        self._pending_timers: List[Timer] = []
        self._disabled = disabled
        self._border_title: Optional[str] = None
        self._border_subtitle: Optional[str] = None
        self._tooltip: Optional[str] = None
        self._accessible = accessible_from(accessibility)
        for child in children:
            self._add_child(child)

    def __repr__(self) -> str:
        details = "".join(f" {label}={value!r}" for label, value in
                          (("id", self._id), ("classes", " ".join(self._classes) or None))
                          if value)
        return f"<{type(self).__name__}{details}>"

    # Tree -------------------------------------------------------------------

    @property
    def id(self) -> Optional[str]:
        """The id given to the constructor (``#id`` in selectors), or ``None``."""
        return self._id

    @property
    def parent(self) -> Optional["Widget"]:
        """The widget this one is mounted in, or ``None``."""
        return self._parent

    @property
    def children(self) -> Tuple["Widget", ...]:
        """The mounted child widgets, in order."""
        return tuple(self._children)

    @property
    def app(self) -> "App[Any]":
        """The app the widget is mounted in; raises :class:`MountError` before it is mounted."""
        if self._app is None:
            raise MountError(f"{self!r} is not mounted in an app")
        return self._app

    @property
    def screen(self) -> "Screen":
        """The screen the widget is on; raises :class:`MountError` when it is on none."""
        node: Optional[Widget] = self
        while node is not None and not isinstance(node, Screen):
            node = node._parent
        if node is None:
            raise MountError(f"{self!r} is not on a screen")
        return node

    @property
    def is_mounted(self) -> bool:
        """Whether the widget's node is in the runtime's tree."""
        return self._mounted

    def _app_or_none(self) -> Optional["App[Any]"]:
        return self._app

    def _message_parent(self) -> Optional[DOMNode]:
        return self._parent if self._parent is not None else self._app

    def _reactive_ready(self) -> bool:
        return self._mounted

    def _add_child(self, child: "Widget") -> None:
        if not isinstance(child, Widget):
            raise MountError(f"{child!r} is not a Widget")
        if child._parent is not None and child._parent is not self:
            raise MountError(f"{child!r} already has a parent")
        child._parent = self
        self._children.append(child)

    def __enter__(self: W) -> W:
        if not _CONTEXTS:
            raise MountError("containers are context managers only inside compose()")
        _CONTEXTS[-1].stack.append(self)
        return self

    def __exit__(self, *exc: Any) -> None:
        context = _CONTEXTS[-1]
        context.stack.pop()
        if context.stack:
            context.stack[-1]._add_child(self)
        else:
            context.result.append(self)

    def walk_children(self) -> Iterator["Widget"]:
        """Every descendant, depth first in tree order."""
        for child in self._children:
            yield child
            yield from child.walk_children()

    def ancestors(self) -> Iterator["Widget"]:
        """The widget's parent, then its parent, up to the screen."""
        node = self._parent
        while node is not None:
            yield node
            node = node._parent

    # Queries ----------------------------------------------------------------

    @overload
    def query(self, selector: Type[W]) -> List[W]: ...

    @overload
    def query(self, selector: Optional[str] = None) -> List["Widget"]: ...

    def query(self, selector: Union[str, Type[W], None] = None) -> List[Any]:
        """Descendants matching ``selector`` (``#id``, ``.class``, a type name or class)."""
        found: List[Widget] = []
        for widget in self.walk_children():
            if selector is None:
                found.append(widget)
            elif isinstance(selector, str):
                if match_selector(selector, widget):
                    found.append(widget)
            elif isinstance(widget, selector):
                found.append(widget)
        return found

    @overload
    def query_one(self, selector: Type[W]) -> W: ...

    @overload
    def query_one(self, selector: str) -> "Widget": ...

    @overload
    def query_one(self, selector: str, expect_type: Type[W]) -> W: ...

    def query_one(self, selector: Union[str, Type[W]],
                  expect_type: Optional[Type[W]] = None) -> Any:
        """The first descendant matching ``selector``, optionally checking its type."""
        for widget in self.walk_children():
            matched = (match_selector(selector, widget) if isinstance(selector, str)
                       else isinstance(widget, selector))
            if matched:
                if expect_type is not None and not isinstance(widget, expect_type):
                    raise WrongType(f"{selector!r} matched {widget!r}, "
                                    f"expected {expect_type.__name__}")
                return widget
        raise NoMatches(f"no widget matches {selector!r} under {self!r}")

    # Classes ----------------------------------------------------------------

    @property
    def classes(self) -> FrozenSet[str]:
        """The widget's CSS classes."""
        return frozenset(self._classes)

    def _add_class_name(self, value: str) -> bool:
        _check_identifier(value, "class")
        if value in self._classes:
            return False
        self._classes.append(value)
        return True

    def has_class(self, *names: str) -> bool:
        """Whether the widget has every class in ``names``."""
        return all(name in self._classes for name in names)

    def add_class(self: W, *names: str) -> W:
        """Add CSS classes and restyle the widget if any was new; returns the widget."""
        if any([self._add_class_name(name) for name in names]):
            self.refresh()
        return self

    def remove_class(self: W, *names: str) -> W:
        """Remove CSS classes and restyle the widget if any was present; returns the widget."""
        before = len(self._classes)
        self._classes = [value for value in self._classes if value not in names]
        if len(self._classes) != before:
            self.refresh()
        return self

    def toggle_class(self: W, *names: str) -> W:
        """Add each class the widget lacks and remove each it has; returns the widget."""
        for name in names:
            if name in self._classes:
                self._classes.remove(name)
            else:
                self._add_class_name(name)
        if names:
            self.refresh()
        return self

    def set_class(self: W, add: bool, *names: str) -> W:
        """Add the classes when ``add`` is true, remove them otherwise; returns the widget."""
        return self.add_class(*names) if add else self.remove_class(*names)

    @property
    def display(self) -> bool:
        """``False`` hides the widget with ``display: none`` and keeps its state."""
        return HIDDEN_CLASS not in self._classes

    @display.setter
    def display(self, value: bool) -> None:
        self.set_class(not value, HIDDEN_CLASS)

    @property
    def disabled(self) -> bool:
        """Whether the widget was disabled; setting it refreshes the widget."""
        return self._disabled

    @disabled.setter
    def disabled(self, value: bool) -> None:
        if value != self._disabled:
            self._disabled = value
            self.refresh()

    @property
    def border_title(self) -> Optional[str]:
        """Text in the top border, or ``None``; setting it updates the widget."""
        return self._border_title

    @border_title.setter
    def border_title(self, value: Optional[str]) -> None:
        self._border_title = value
        self.refresh()

    @property
    def border_subtitle(self) -> Optional[str]:
        """Text in the bottom border, or ``None``; setting it updates the widget."""
        return self._border_subtitle

    @border_subtitle.setter
    def border_subtitle(self, value: Optional[str]) -> None:
        self._border_subtitle = value
        self.refresh()

    @property
    def tooltip(self) -> Optional[str]:
        """Text shown in a tooltip when the pointer rests on the widget, or ``None``."""
        return self._tooltip

    @tooltip.setter
    def tooltip(self, value: Optional[str]) -> None:
        self._tooltip = value
        self.refresh()

    # Accessibility ----------------------------------------------------------

    @property
    def accessible(self) -> Accessible:
        """The widget's accessibility overrides (see :class:`~termite_tui.app.Accessible`)."""
        return self._accessible

    @accessible.setter
    def accessible(self, value: Accessible) -> None:
        if not isinstance(value, Accessible):
            raise TypeError("accessible must be an Accessible")
        if value != self._accessible:
            self._accessible = value
            self.refresh()

    @property
    def accessible_name(self) -> Optional[str]:
        """The name a screen reader announces, replacing the label (an icon's meaning)."""
        return self._accessible.name

    @accessible_name.setter
    def accessible_name(self, value: Optional[str]) -> None:
        self.accessible = self._accessible.with_changes(name=value)

    @property
    def accessible_description(self) -> Optional[str]:
        """Extra text a screen reader reads after the name."""
        return self._accessible.description

    @accessible_description.setter
    def accessible_description(self, value: Optional[str]) -> None:
        self.accessible = self._accessible.with_changes(description=value)

    @property
    def role(self) -> Optional[str]:
        """A WAI-ARIA role replacing the built-in one (``"img"``, ``"status"``), or None."""
        return self._accessible.role

    @role.setter
    def role(self, value: Optional[str]) -> None:
        self.accessible = self._accessible.with_changes(role=check_role(value))

    @property
    def live(self) -> Optional[str]:
        """``"polite"`` or ``"assertive"`` announces changes of the widget's text or value."""
        return self._accessible.live

    @live.setter
    def live(self, value: Optional[str]) -> None:
        self.accessible = self._accessible.with_changes(live=check_live(value))

    @property
    def accessible_hidden(self) -> bool:
        """``True`` leaves a decorative widget and its children out of the accessibility tree."""
        return self._accessible.hidden

    @accessible_hidden.setter
    def accessible_hidden(self, value: bool) -> None:
        self.accessible = self._accessible.with_changes(hidden=bool(value))

    # Rendering --------------------------------------------------------------

    #: Text for a widget without children: override ``render(self) -> str``
    #: to show a line of text. It is typed loosely so that
    #: :class:`~termite_tui.widgets.CustomWidget` subclasses can override it
    #: as ``render(self, canvas)`` under ``mypy --strict``.
    render: Callable[..., Any] = _no_text

    def _renders_text(self) -> bool:
        return type(self).render is not Widget.render

    def _type_classes(self) -> List[str]:
        return [cls.__name__ for cls in type(self).__mro__
                if isinstance(cls, type) and issubclass(cls, Widget) and cls is not Widget
                and not cls.__name__.startswith("_")]

    def _node_fields(self) -> Dict[str, Any]:
        """The kind-specific fields of this widget's node."""
        if self._renders_text() and not self._children:
            return {"kind": "label", "text": str(self.render())}
        return {}

    def _shallow_node(self) -> Dict[str, Any]:
        """This widget's node without its children."""
        assert self._key is not None
        node: Dict[str, Any] = {"kind": self._node_kind, "key": self._key}
        if self._id is not None:
            node["id"] = self._id
        node["classes"] = self._type_classes() + self._classes
        if self._border_title is not None:
            node["border_title"] = self._border_title
        if self._border_subtitle is not None:
            node["border_subtitle"] = self._border_subtitle
        if self._tooltip is not None:
            node["tooltip"] = self._tooltip
        node.update(self._node_fields())
        accessible = self._accessible.node_field(self)
        if accessible is not None:
            node["accessible"] = accessible
        return node

    def _build(self) -> Dict[str, Any]:
        """This widget's complete node, recording what was sent for later diffs."""
        node = self._shallow_node()
        self._last_shallow = dict(node)
        if node["kind"] in ("row", "column"):
            node["children"] = [child._build() for child in self._children]
        else:
            self._attach_children(node)
        return node

    def _attach_children(self, node: Dict[str, Any]) -> None:
        """Add the built children to a node of another kind (tabs, grids, splits)."""
        for child in self._children:
            child._build()

    def refresh(self, *, layout: bool = False, recompose: bool = False) -> None:
        """Send this widget's changed node to the runtime at the next flush."""
        if recompose:
            self.recompose()
            return
        if self._mounted and self._app is not None:
            self._app._queue_refresh(self)

    def _reactive_repaint(self, layout: bool) -> None:
        self.refresh(layout=layout)

    def _reactive_recompose(self) -> None:
        self.recompose()

    def recompose(self) -> None:
        """Rebuild the children from :meth:`compose`, keeping matching runtime keys."""
        if self._app is None or not self._mounted:
            return
        old = list(self._children)
        for child in old:
            self._app._unmount(child)
        self._children = []
        fresh = compose(self)
        _transfer_keys(old, fresh)
        for child in fresh:
            self._add_child(child)
            self._app._mount(child, self)
        self._app._structure_changed(self)

    # Lifecycle and dynamic changes -------------------------------------------

    def mount(self, *widgets: "Widget", before: Optional[Union[int, "Widget"]] = None,
              after: Optional[Union[int, "Widget"]] = None) -> None:
        """Add widgets as children of this widget, at the end or around a sibling."""
        position = len(self._children)
        if before is not None:
            position = before if isinstance(before, int) else self._children.index(before)
        elif after is not None:
            position = (after if isinstance(after, int) else self._children.index(after)) + 1
        for offset, widget in enumerate(widgets):
            if widget._parent is not None:
                raise MountError(f"{widget!r} already has a parent")
            widget._parent = self
            self._children.insert(position + offset, widget)
            if self._app is not None and (self._mounted or self._key is not None):
                self._app._mount(widget, self)
        if self._app is not None:
            self._app._structure_changed(self)

    def remove(self) -> None:
        """Remove this widget and its descendants from the interface."""
        parent = self._parent
        if parent is None:
            return
        parent._children.remove(self)
        if self._app is not None:
            app = self._app
            app._unmount(self)
            app._structure_changed(parent)
        self._parent = None

    def remove_children(self, selector: Optional[str] = None) -> None:
        """Remove the child widgets, or only those matching ``selector``."""
        for child in list(self._children):
            if selector is None or match_selector(selector, child):
                child.remove()

    def on_mount(self) -> Any:
        """Called once the widget is in the runtime's tree."""

    def on_unmount(self) -> Any:
        """Called when the widget leaves the tree."""

    def focus(self) -> None:
        """Move keyboard focus to this widget."""
        if self._app is not None:
            self._app._focus(self)

    @property
    def has_focus(self) -> bool:
        """Whether the widget has keyboard focus."""
        return self._app is not None and self._app.focused is self

    def blur(self) -> None:
        """Give up keyboard focus if the widget has it."""
        if self._app is not None and self.has_focus:
            self._app._focus(None)

    # Scrolling ----------------------------------------------------------------

    @property
    def runtime_key(self) -> Optional[int]:
        """The integer key of the widget's runtime node while it is mounted, else ``None``.

        Use it with :meth:`termite_tui.app.Pilot.call` (or ``Session.call``)
        to send document operations about this widget from tests. It changes
        when the widget is remounted.
        """
        return self._key if self._mounted else None

    def _when_synced(self, action: Callable[[int], Any]) -> None:
        """Run ``action(key)`` once the widget's pending changes have reached the runtime."""
        app = self.app
        if self._key is None:
            raise MountError(f"{self!r} is not mounted")
        try:
            dirty = self.screen._dirty
        except MountError:
            dirty = True
        if self._mounted and not dirty and id(self) not in app._refresh_queue \
                and not app._pending_mounts:
            action(self._key)
            return

        def deferred() -> None:
            if self._mounted and self._key is not None and self._app is app:
                action(self._key)

        app._after_flush.append(deferred)
        app._kick()

    def _scroll_fields(self, animate: bool, duration: Optional[float],
                       force: bool) -> Dict[str, Any]:
        fields: Dict[str, Any] = {}
        if force:
            fields["force"] = True
        if animate:
            seconds = 0.3 if duration is None else duration
            fields["motion"] = {"timing": {"millis": max(0, int(round(seconds * 1000)))}}
        return fields

    def scroll_to(self, x: Optional[int] = None, y: Optional[int] = None, *,
                  animate: bool = False, duration: Optional[float] = None,
                  force: bool = False) -> None:
        """Scroll this scrolling container to the offset ``x``, ``y`` in cells.

        An omitted axis stays where it is. ``animate=True`` moves over
        ``duration`` seconds (0.3 by default) on the session clock; unlike
        Textual, scrolling is immediate by default. ``force=True`` also moves
        an axis that the stylesheet's overflow locks.
        """
        fields = self._scroll_fields(animate, duration, force)
        if x is not None:
            fields["x"] = int(x)
        if y is not None:
            fields["y"] = int(y)
        self._when_synced(lambda key: self._call("scroll_to", key=key, **fields))

    def scroll_relative(self, x: Optional[int] = None, y: Optional[int] = None, *,
                        animate: bool = False, duration: Optional[float] = None,
                        force: bool = False) -> None:
        """Scroll this scrolling container by ``x`` and ``y`` cells (negative values go back)."""
        fields = self._scroll_fields(animate, duration, force)
        if x is not None:
            fields["x"] = int(x)
        if y is not None:
            fields["y"] = int(y)
        self._when_synced(lambda key: self._call("scroll_by", key=key, **fields))

    def scroll_home(self, *, animate: bool = False, duration: Optional[float] = None,
                    force: bool = False) -> None:
        """Scroll this scrolling container to its top-left corner."""
        self.scroll_to(0, 0, animate=animate, duration=duration, force=force)

    def scroll_end(self, *, animate: bool = False, duration: Optional[float] = None,
                   force: bool = False) -> None:
        """Scroll this scrolling container to its bottom, at the left edge."""
        fields = self._scroll_fields(animate, duration, force)

        def scroll(key: int) -> None:
            state = self._call("scroll_state", key=key)
            self._call("scroll_to", key=key, x=0, y=int(state["max_y"]), **fields)

        self._when_synced(scroll)

    def scroll_visible(self, *, animate: bool = False, duration: Optional[float] = None,
                       top: bool = False, force: bool = False) -> None:
        """Scroll the containers around this widget until it is visible.

        ``top=True`` puts it at the top of the nearest container instead of
        the nearest edge.
        """
        fields = self._scroll_fields(animate, duration, force)
        if top:
            fields["align"] = {"y": "start"}
        self._when_synced(lambda key: self._call("reveal_component", key=key, **fields))

    @property
    def scroll_offset(self) -> Tuple[int, int]:
        """The scroll offset of this scrolling container as ``(x, y)`` cells."""
        if self._key is None or not self._mounted:
            raise MountError(f"{self!r} is not mounted")
        state = self._call("scroll_state", key=self._key)
        return int(state["x"]), int(state["y"])

    # Timers and scheduling -----------------------------------------------------

    def set_interval(self, interval: float, callback: Optional[Callable[..., Any]] = None, *,
                     repeat: int = 0, pause: bool = False,
                     name: Optional[str] = None) -> "Timer":
        """Call ``callback`` every ``interval`` seconds on the session clock.

        ``repeat`` limits the number of calls (0 repeats until stopped). The
        timer belongs to this widget and stops when it unmounts.
        """
        from ._app import Timer
        timer = Timer(self, interval, callback, repeat=repeat or None, repeating=True,
                      pause=pause, name=name)
        timer._schedule()
        return timer

    def set_timer(self, delay: float, callback: Optional[Callable[..., Any]] = None, *,
                  pause: bool = False, name: Optional[str] = None) -> "Timer":
        """Call ``callback`` once after ``delay`` seconds on the session clock."""
        from ._app import Timer
        timer = Timer(self, delay, callback, repeat=None, repeating=False, pause=pause, name=name)
        timer._schedule()
        return timer

    def call_later(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> bool:
        """Run ``callback`` after this widget's current work, in its message pump."""
        app = self._app
        if app is None:
            return False
        return app._schedule_call_later(self, callback, args, kwargs)

    def call_after_refresh(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> bool:
        """Run ``callback`` after the current work; the same as :meth:`call_later`."""
        return self.call_later(callback, *args, **kwargs)

    def notify(self, message: str, *, title: Optional[str] = None,
               severity: "Severity" = "information", timeout: Optional[float] = None) -> None:
        """Show a toast from the app (see :meth:`App.notify`)."""
        self.app.notify(message, title=title, severity=severity, timeout=timeout)

    # Protocol events ------------------------------------------------------------

    def _on_mounted(self) -> None:
        """The widget's node reached the runtime (send buffered operations here)."""

    def _call(self, op: str, **fields: Any) -> Any:
        """Send a document request about this mounted widget."""
        return self.app._call(op, **fields)

    def _on_activate(self) -> None:
        """The runtime reported this widget's action (buttons)."""

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        """The runtime reported a ``poll_widget`` outcome for this widget."""

    def _post(self, message: Message) -> None:
        message._sender = self
        self.post_message(message)

    def _message_default(self, message: Message) -> None:
        """React to ``message`` after it bubbled, unless a handler prevented it."""


def _transfer_keys(old: List[Widget], fresh: List[Widget]) -> None:
    """Give recomposed widgets the keys of the widgets they replace."""
    unused = list(old)
    for widget in fresh:
        for candidate in unused:
            if type(candidate) is type(widget) and candidate._id == widget._id \
                    and candidate._key is not None:
                widget._key = candidate._key
                widget._previous = candidate
                unused.remove(candidate)
                break


class Screen(Widget):
    """A full view: the app pushes screens onto a stack and pops them again.

    ``CSS`` adds stylesheet rules while the screen is installed and
    ``BINDINGS`` apply while it is the active screen.
    """

    CSS: ClassVar[str] = ""
    #: A selector for the widget to focus when the screen mounts.
    AUTO_FOCUS: ClassVar[Optional[str]] = None

    def __init__(self, name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None) -> None:
        super().__init__(name=name, id=id, classes=classes)
        self._runtime_name: Optional[str] = None
        self._callback: Optional[Callable[[Any], Any]] = None
        self._dirty = False

    @property
    def is_modal(self) -> bool:
        """Whether the screen is drawn over the previous one; ``False`` for a plain screen."""
        return False

    def dismiss(self, result: Any = None) -> None:
        """Pop this screen and pass ``result`` to the ``push_screen`` callback."""
        app = self.app
        if app.screen is not self:
            raise MountError("only the active screen can be dismissed")
        app.pop_screen(result)

    def action_dismiss(self, result: Any = None) -> None:
        """The ``dismiss`` action: dismiss this screen with ``result``."""
        self.dismiss(result)


class ModalScreen(Screen):
    """A screen drawn over the previous one; Escape dismisses it with ``None``.

    ``MODAL_WIDTH`` and ``MODAL_HEIGHT`` size the dialog in cells (``int``)
    or as a fraction of the terminal (``float``); it is centred.
    """

    MODAL_WIDTH: ClassVar[Union[int, float]] = 0.6
    MODAL_HEIGHT: ClassVar[Union[int, float]] = 0.5

    @property
    def is_modal(self) -> bool:
        """Always ``True``: a modal screen is drawn over the previous one."""
        return True

    def modal_bounds(self, columns: int, rows: int) -> Dict[str, int]:
        """The dialog's cell rectangle (``x``, ``y``, ``width``, ``height``) for a terminal of the given size.
        """
        def size(value: Union[int, float], total: int) -> int:
            cells = int(value * total) if isinstance(value, float) else int(value)
            return max(1, min(cells, total))
        width, height = size(self.MODAL_WIDTH, columns), size(self.MODAL_HEIGHT, rows)
        return {"x": (columns - width) // 2, "y": (rows - height) // 2,
                "width": width, "height": height}
