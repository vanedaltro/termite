"""Text, buttons and form controls."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING, Any, ClassVar, Dict, Generic, Iterable, List, Literal, Optional, Sequence, Tuple,
    TypeVar, Union,
)

from ..app._message import Message
from ..app._widget import Widget

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ..app._accessibility import AccessibleOptions

V = TypeVar("V")

#: The ``variant`` of :class:`Button`; it adds the class ``-<variant>``.
ButtonVariant = Literal["default", "primary", "success", "warning", "error"]

#: The ``type`` of :class:`Input`: what text it accepts.
InputType = Literal["text", "integer", "number"]


class _Stateful(Widget):
    """A control whose value lives in the runtime once mounted.

    The runtime keeps a mounted control's value across keyed resubmissions,
    so assigning a new value from Python remounts the control under a fresh
    internal key (and gives focus back if it had it).
    """

    def _remount(self) -> None:
        if not self.is_mounted or self._app is None:
            return
        app = self._app
        had_focus = self.has_focus
        old = self._key
        if old is not None and app._widgets.get(old) is self:
            del app._widgets[old]
        self._key = app._next_key()
        app._widgets[self._key] = self
        app._structure_changed(self)
        if had_focus:
            app._focus(self)


def _preedit(widget: Widget) -> Optional[Tuple[str, int]]:
    if widget._key is None or widget._app is None:
        return None
    state = widget._call("widget_state", key=widget._key)
    preedit = state.get("preedit") if isinstance(state, dict) else None
    if not isinstance(preedit, dict):
        return None
    text = str(preedit.get("text", ""))
    caret = int(preedit.get("caret", len(text.encode("utf-8"))))
    return text, len(text.encode("utf-8")[:caret].decode("utf-8", "ignore"))


class Static(Widget):
    """A block of text (a ``label`` node). :meth:`update` replaces the text."""

    _node_kind: ClassVar[str] = "label"

    def __init__(self, renderable: object = "", *, expand: bool = False, shrink: bool = False,
                 markup: bool = True, name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._renderable = str(renderable)

    @property
    def renderable(self) -> str:
        """The text shown, as set by the constructor or :meth:`update`."""
        return self._renderable

    def update(self, renderable: object = "") -> None:
        """Show new text; a mounted label changes with one keyed ``update`` operation."""
        self._renderable = str(renderable)
        self.refresh()

    def _node_fields(self) -> Dict[str, Any]:
        return {"text": self._renderable}


class Label(Static):
    """A line of text (a ``label`` node)."""


class Button(Widget):
    """A push button (a ``button`` node). Pressing it posts :class:`Button.Pressed`.

    ``action`` names an action to run on press, for example ``"app.quit"``.
    """

    _node_kind: ClassVar[str] = "button"
    can_focus: ClassVar[bool] = True

    class Pressed(Message):
        """The button was activated with Enter, Space or a click."""

        def __init__(self, button: "Button") -> None:
            super().__init__()
            self.button = button

    def __init__(self, label: str = "", variant: ButtonVariant = "default", *,
                 name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False, action: Optional[str] = None,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._label = label
        self.variant = variant
        self.action = action
        if variant != "default":
            self._add_class_name(f"-{variant}")

    @property
    def label(self) -> str:
        """The button's text; setting it redraws the button."""
        return self._label

    @label.setter
    def label(self, value: str) -> None:
        self._label = value
        self.refresh()

    def press(self) -> "Button":
        """Press the button from code."""
        if not self.disabled:
            self._post(Button.Pressed(self))
        return self

    def _node_fields(self) -> Dict[str, Any]:
        assert self._key is not None
        fields: Dict[str, Any] = {"text": self._label, "action": self._key}
        if self.disabled:
            fields["disabled"] = True
        return fields

    def _on_activate(self) -> None:
        self.press()

    def _message_default(self, message: Message) -> None:
        if isinstance(message, Button.Pressed) and message.button is self and self.action:
            self.run_action(self.action)


class Input(_Stateful):
    """A one-line text field (an ``editor`` node in ``field`` mode)."""

    _node_kind: ClassVar[str] = "editor"
    can_focus: ClassVar[bool] = True
    _consumes_text: ClassVar[bool] = True

    class Changed(Message):
        """The text changed."""

        def __init__(self, input: "Input", value: str) -> None:
            super().__init__()
            self.input = input
            self.value = value

    class Submitted(Message):
        """The user pressed Enter."""

        def __init__(self, input: "Input", value: str) -> None:
            super().__init__()
            self.input = input
            self.value = value

    def __init__(self, value: str = "", placeholder: str = "", *, password: bool = False,
                 restrict: Optional[str] = None, type: InputType = "text",
                 max_length: int = 0, suggestions: Sequence[str] = (),
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        if type not in ("text", "integer", "number"):
            raise ValueError("type must be 'text', 'integer' or 'number'")
        self._value = value
        self.placeholder = placeholder
        self.password = password
        self.restrict = restrict
        self.type = type
        self.max_length = max_length
        self.suggestions = list(suggestions)

    @property
    def value(self) -> str:
        """The text in the field; setting it replaces the text."""
        return self._value

    @value.setter
    def value(self, value: str) -> None:
        if value != self._value:
            self._value = value
            self._remount()

    def clear(self) -> None:
        """Empty the field."""
        self.value = ""

    @property
    def preedit(self) -> Optional[Tuple[str, int]]:
        """The open input-method composition as ``(text, caret)``, or None.

        The preedit is shown at the caret with an underline (style it with the
        ``preedit`` part) but is not part of the value until it is committed.
        ``caret`` is a character index into ``text``.
        """
        return _preedit(self)

    def _node_fields(self) -> Dict[str, Any]:
        options: Dict[str, Any] = {}
        if self.placeholder:
            options["placeholder"] = self.placeholder
        if self.password:
            options["mask"] = "•"
        if self.disabled:
            options["read_only"] = True
        if self.suggestions:
            options["suggestions"] = list(self.suggestions)
        restrict: Dict[str, Any] = {}
        if self.type != "text":
            restrict["type"] = self.type
        if self.restrict:
            restrict["pattern"] = self.restrict
        if self.max_length:
            restrict["max_length"] = self.max_length
        if restrict:
            options["restrict"] = restrict
        fields: Dict[str, Any] = {"mode": "field", "value": self._value}
        if options:
            fields["options"] = options
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") != "edit":
            return
        event = outcome.get("event")
        if event == "changed":
            state = self._call("widget_state", key=self._key)
            self._value = str(state.get("value", ""))
            self._post(Input.Changed(self, self._value))
        elif isinstance(event, dict) and "submitted" in event:
            self._value = str(event["submitted"])
            self._post(Input.Submitted(self, self._value))


class TextArea(_Stateful):
    """A multi-line editor (an ``editor`` node in ``document`` mode)."""

    _node_kind: ClassVar[str] = "editor"
    can_focus: ClassVar[bool] = True
    _consumes_text: ClassVar[bool] = True

    class Changed(Message):
        """The text was edited; :attr:`text` is the new text."""

        def __init__(self, text_area: "TextArea") -> None:
            super().__init__()
            self.text_area = text_area

        @property
        def text(self) -> str:
            """The editor's text after the edit."""
            return self.text_area.text

    def __init__(self, text: str = "", *, language: Optional[str] = None,
                 read_only: bool = False, show_line_numbers: bool = False,
                 soft_wrap: bool = True, rows: int = 8, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._text = text
        self.language = language
        self.read_only = read_only
        self.show_line_numbers = show_line_numbers
        self.soft_wrap = soft_wrap
        self.rows = rows

    @property
    def text(self) -> str:
        """The whole text; setting it is :meth:`load_text`."""
        return self._text

    @text.setter
    def text(self, value: str) -> None:
        self.load_text(value)

    def load_text(self, text: str) -> None:
        """Replace the whole text (the editor is remounted when the text differs)."""
        if text != self._text:
            self._text = text
            self._remount()

    @property
    def preedit(self) -> Optional[Tuple[str, int]]:
        """The open input-method composition as ``(text, caret)``, or None.

        The preedit is shown at the caret with an underline (style it with the
        ``preedit`` part) but is not part of the value until it is committed.
        ``caret`` is a character index into ``text``.
        """
        return _preedit(self)

    def _node_fields(self) -> Dict[str, Any]:
        options: Dict[str, Any] = {}
        if self.read_only or self.disabled:
            options["read_only"] = True
        if self.show_line_numbers:
            options["line_numbers"] = True
        if self.soft_wrap:
            options["soft_wrap"] = True
        if self.language in ("rust", "json"):
            options["syntax"] = self.language
        fields: Dict[str, Any] = {"mode": "document", "value": self._text, "rows": self.rows}
        if options:
            fields["options"] = options
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") == "edit" and outcome.get("event") == "changed":
            state = self._call("widget_state", key=self._key)
            self._text = str(state.get("value", ""))
            self._post(TextArea.Changed(self))


Editor = TextArea


class _Toggle(_Stateful):
    """A single-item checkbox or switch (a ``choice`` node)."""

    _node_kind: ClassVar[str] = "choice"
    _control: ClassVar[str] = "checkbox"
    can_focus: ClassVar[bool] = True

    def __init__(self, label: str = "", value: bool = False, *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._label = label
        self._value = value

    @property
    def value(self) -> bool:
        return self._value

    @value.setter
    def value(self, value: bool) -> None:
        if value != self._value:
            self._value = value
            self._remount()
            self._changed()

    def toggle(self) -> None:
        self.value = not self._value

    def _node_fields(self) -> Dict[str, Any]:
        item: Dict[str, Any] = {"key": 1, "label": self._label}
        if self.disabled:
            item["disabled"] = True
        return {"control": self._control, "items": [item], "selected": [1] if self._value else []}

    def _changed(self) -> None:
        pass

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") == "chosen":
            self._value = 1 in outcome.get("selected", [])
            self._changed()


class Checkbox(_Toggle):
    """A labelled check box. Toggling it posts :class:`Checkbox.Changed`."""

    class Changed(Message):
        """The check box was toggled; ``value`` is the new state."""

        def __init__(self, checkbox: "Checkbox", value: bool) -> None:
            super().__init__()
            self.checkbox = checkbox
            self.value = value

    def _changed(self) -> None:
        self._post(Checkbox.Changed(self, self._value))


class Switch(_Toggle):
    """An on/off switch. Toggling it posts :class:`Switch.Changed`."""

    _control: ClassVar[str] = "switch"

    class Changed(Message):
        """The switch was toggled; ``value`` is the new state."""

        def __init__(self, switch: "Switch", value: bool) -> None:
            super().__init__()
            self.switch = switch
            self.value = value

    def __init__(self, value: bool = False, *, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__("", value, name=name, id=id, classes=classes, disabled=disabled,
                         **accessibility)

    def _changed(self) -> None:
        self._post(Switch.Changed(self, self._value))


class RadioSet(_Stateful):
    """A set of mutually exclusive options (a ``radio`` choice node in ``set`` mode).

    Every option shows on its own row. The arrow keys move a cursor, and
    Space, Enter or a click presses an option and posts
    :class:`RadioSet.Changed`. Nothing is pressed until then unless ``value``
    names an option.
    """

    _node_kind: ClassVar[str] = "choice"
    can_focus: ClassVar[bool] = True

    class Changed(Message):
        """An option was chosen; ``index`` and ``pressed`` are its position and label."""

        def __init__(self, radio_set: "RadioSet", index: int, pressed: str) -> None:
            super().__init__()
            self.radio_set = radio_set
            self.index = index
            self.pressed = pressed

    def __init__(self, *labels: str, value: Optional[int] = None,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self.labels = list(labels)
        self._index = value if value is not None else -1

    @property
    def pressed_index(self) -> int:
        """The selected option, or -1 for none."""
        return self._index

    @pressed_index.setter
    def pressed_index(self, index: int) -> None:
        if index != self._index:
            self._index = index
            self._remount()

    @property
    def pressed_label(self) -> Optional[str]:
        """The label of the chosen option, or ``None`` when none is chosen."""
        return self.labels[self._index] if 0 <= self._index < len(self.labels) else None

    def _node_fields(self) -> Dict[str, Any]:
        return {"control": "radio", "radio_mode": "set", "rows": max(1, len(self.labels)),
                "items": [{"key": index + 1, "label": label}
                          for index, label in enumerate(self.labels)],
                "selected": [self._index + 1] if self._index >= 0 else []}

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        if outcome.get("kind") == "chosen" and outcome.get("selected"):
            index = int(outcome["selected"][0]) - 1
            if index != self._index and 0 <= index < len(self.labels):
                self._index = index
                self._post(RadioSet.Changed(self, index, self.labels[index]))


class _Blank:
    def __repr__(self) -> str:
        return "Select.BLANK"


class Select(_Stateful, Generic[V]):
    """A drop-down of ``(label, value)`` options (a ``select`` choice node)."""

    _node_kind: ClassVar[str] = "choice"
    can_focus: ClassVar[bool] = True
    BLANK: ClassVar[Any] = _Blank()

    class Changed(Message):
        """An option was chosen or the choice cleared; ``value`` is the new value or :attr:`Select.BLANK`."""

        def __init__(self, select: "Select[Any]", value: Any) -> None:
            super().__init__()
            self.select = select
            self.value = value

    def __init__(self, options: Iterable[Tuple[str, V]], *, prompt: str = "Select",
                 value: Any = BLANK, floating: bool = False, name: Optional[str] = None,
                 id: Optional[str] = None, classes: Optional[str] = None,
                 disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._options: List[Tuple[str, V]] = list(options)
        self.prompt = prompt
        self.floating = floating
        self._value: Any = value

    @property
    def value(self) -> Any:
        """The selected value, or :attr:`Select.BLANK`."""
        return self._value

    @value.setter
    def value(self, value: Any) -> None:
        if value != self._value:
            self._value = value
            self._remount()

    def set_options(self, options: Iterable[Tuple[str, V]]) -> None:
        """Replace the options; the value becomes :attr:`Select.BLANK`."""
        self._options = list(options)
        self._value = Select.BLANK
        self._remount()

    def _index_of(self, value: Any) -> Optional[int]:
        for index, (_, option) in enumerate(self._options):
            if option == value:
                return index
        return None

    def _node_fields(self) -> Dict[str, Any]:
        index = self._index_of(self._value) if self._value is not Select.BLANK else None
        fields: Dict[str, Any] = {
            "control": "select", "prompt": self.prompt,
            "items": [{"key": i + 1, "label": label} for i, (label, _) in enumerate(self._options)],
            "selected": [index + 1] if index is not None else [],
        }
        if self.floating:
            fields["presentation"] = "floating"
        return fields

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        kind = outcome.get("kind")
        if kind == "chosen" and outcome.get("selected"):
            self._value = self._options[int(outcome["selected"][0]) - 1][1]
            self._post(Select.Changed(self, self._value))
        elif kind == "select_cleared":
            self._value = Select.BLANK
            self._post(Select.Changed(self, self._value))


class ListItem:
    """An entry of a :class:`ListView`: a label and optional ``id`` and ``data``."""

    def __init__(self, label: str, *, id: Optional[str] = None, data: Any = None) -> None:
        self.label = label
        self.id = id
        self.data = data

    def __repr__(self) -> str:
        return f"ListItem({self.label!r})"


class ListView(_Stateful):
    """A scrolling list of items (a ``list`` choice node).

    Moving the cursor posts :class:`ListView.Highlighted`; Enter, Space or a
    click posts :class:`ListView.Selected`.
    """

    _node_kind: ClassVar[str] = "choice"
    can_focus: ClassVar[bool] = True

    class Highlighted(Message):
        """The cursor moved; ``item`` and ``index`` are the highlighted item, or ``None``."""

        def __init__(self, list_view: "ListView", item: Optional[ListItem],
                     index: Optional[int]) -> None:
            super().__init__()
            self.list_view = list_view
            self.item = item
            self.index = index

    class Selected(Message):
        """An item was activated with Enter or a click."""

        def __init__(self, list_view: "ListView", item: ListItem, index: int) -> None:
            super().__init__()
            self.list_view = list_view
            self.item = item
            self.index = index

    def __init__(self, *items: Union[str, ListItem], rows: Optional[int] = None,
                 name: Optional[str] = None, id: Optional[str] = None,
                 classes: Optional[str] = None, disabled: bool = False,
                 **accessibility: Unpack[AccessibleOptions]) -> None:
        super().__init__(name=name, id=id, classes=classes, disabled=disabled, **accessibility)
        self._items: List[ListItem] = [self._item(item) for item in items]
        self.rows = rows
        self.index: Optional[int] = 0 if self._items else None

    @staticmethod
    def _item(item: Union[str, ListItem]) -> ListItem:
        return item if isinstance(item, ListItem) else ListItem(str(item))

    @property
    def items(self) -> Tuple[ListItem, ...]:
        """The items, in order."""
        return tuple(self._items)

    def __len__(self) -> int:
        return len(self._items)

    def append(self, item: Union[str, ListItem]) -> None:
        """Add an item (a label or a :class:`ListItem`) at the end."""
        self._items.append(self._item(item))
        self.refresh()

    def extend(self, items: Iterable[Union[str, ListItem]]) -> None:
        """Add items at the end."""
        self._items.extend(self._item(item) for item in items)
        self.refresh()

    def clear(self) -> None:
        """Remove every item."""
        self._items = []
        self.index = None
        self._remount()

    def set_items(self, items: Iterable[Union[str, ListItem]]) -> None:
        """Replace every item and reset the cursor."""
        self._items = [self._item(item) for item in items]
        self.index = 0 if self._items else None
        self._remount()

    def _node_fields(self) -> Dict[str, Any]:
        return {"control": "list", "rows": self.rows if self.rows else max(1, len(self._items)),
                "items": [{"key": index + 1, "label": item.label}
                          for index, item in enumerate(self._items)]}

    def _on_widget_outcome(self, outcome: Dict[str, Any]) -> None:
        kind = outcome.get("kind")
        item = outcome.get("item")
        index = int(item) - 1 if isinstance(item, int) else None
        valid = index is not None and 0 <= index < len(self._items)
        if kind == "cursor":
            self.index = index if valid else None
            self._post(ListView.Highlighted(
                self, self._items[index] if valid and index is not None else None, self.index))
        elif kind == "activated" and valid and index is not None:
            self.index = index
            self._post(ListView.Selected(self, self._items[index], index))
