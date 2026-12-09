"""Typed messages, the ``@on`` decorator and handler dispatch."""

from __future__ import annotations

import inspect
import re
from typing import (
    TYPE_CHECKING, Any, Callable, ClassVar, Dict, List, Optional, Tuple, Type, TypeVar,
)

if TYPE_CHECKING:
    from ._widget import Widget

F = TypeVar("F", bound=Callable[..., Any])

_CAMEL = re.compile(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])")


def snake_case(name: str) -> str:
    """``DataTable`` -> ``data_table``, ``RowSelected`` -> ``row_selected``."""
    return _CAMEL.sub("_", name).lower()


def _handler_suffix(cls: type) -> str:
    parts = cls.__qualname__.split(".")
    if "<locals>" in parts:
        parts = parts[len(parts) - parts[::-1].index("<locals>"):]
    return "_".join(snake_case(part) for part in parts)


class Message:
    """Base class for messages that widgets post to their ancestors.

    A message defined inside a widget class is handled by a method named after
    both, so ``Button.Pressed`` calls ``on_button_pressed``. Messages bubble
    from the widget that posted them through its containers to the screen and
    the app unless ``bubble = False`` (or ``class M(Message, bubble=False)``).
    """

    bubble: ClassVar[bool] = True
    handler_name: ClassVar[str] = "on_message"

    def __init_subclass__(cls, bubble: Optional[bool] = None, **kwargs: Any) -> None:
        super().__init_subclass__(**kwargs)
        if bubble is not None:
            cls.bubble = bubble
        cls.handler_name = "on_" + _handler_suffix(cls)

    def __init__(self) -> None:
        self._stopped = False
        self._prevented = False
        self._sender: Optional[Widget] = None

    @property
    def control(self) -> Optional[Widget]:
        """The widget the message is about; ``@on`` selectors match against it."""
        return self._sender

    @property
    def is_stopped(self) -> bool:
        """Whether :meth:`stop` ended the message's bubbling."""
        return self._stopped

    @property
    def is_prevented(self) -> bool:
        """Whether :meth:`prevent_default` asked the posting widget to skip its default reaction."""
        return self._prevented

    def stop(self, stop: bool = True) -> None:
        """Stop the message from bubbling to further ancestors."""
        self._stopped = stop

    def prevent_default(self, prevent: bool = True) -> None:
        """Skip the posting widget's default reaction to the message."""
        self._prevented = prevent

    def __repr__(self) -> str:
        fields = ", ".join(f"{name}={value!r}" for name, value in vars(self).items()
                           if not name.startswith("_"))
        return f"{type(self).__qualname__}({fields})"


HandlerSpec = Tuple[Type[Message], Optional[str], Dict[str, str]]


def on(message_type: Type[Message], selector: Optional[str] = None,
       **attributes: str) -> Callable[[F], F]:
    """Handle ``message_type`` with the decorated method.

    ``selector`` (``#id``, ``.class``, a widget type, or a combination) must
    match the message's :attr:`Message.control`. Keyword arguments match a
    selector against another widget attribute of the message, for example
    ``@on(TabbedContent.TabActivated, pane="#home")``.
    """
    if not (isinstance(message_type, type) and issubclass(message_type, Message)):
        raise TypeError("@on() expects a Message subclass")

    def decorator(method: F) -> F:
        specs: List[HandlerSpec] = list(getattr(method, "_termite_on", ()))
        specs.append((message_type, selector, dict(attributes)))
        setattr(method, "_termite_on", specs)
        return method

    return decorator


_HANDLERS: Dict[type, List[Tuple[str, HandlerSpec]]] = {}
_ARITY: Dict[Any, int] = {}


def decorated_handlers(cls: type) -> List[Tuple[str, HandlerSpec]]:
    """The ``@on`` handlers of ``cls`` and its bases, base classes first."""
    cached = _HANDLERS.get(cls)
    if cached is None:
        cached = []
        seen = set()
        for base in reversed(cls.__mro__):
            for name, value in vars(base).items():
                for spec in getattr(value, "_termite_on", ()):
                    if (name, id(spec)) not in seen:
                        seen.add((name, id(spec)))
                        cached.append((name, spec))
        _HANDLERS[cls] = cached
    return cached


def positional_arity(function: Callable[..., Any]) -> int:
    """How many positional arguments a bound callable accepts (capped at 2)."""
    key = getattr(function, "__func__", function)
    arity = _ARITY.get(key)
    if arity is None:
        try:
            parameters = inspect.signature(function).parameters.values()
        except (TypeError, ValueError):
            arity = 1
        else:
            arity = 0
            for parameter in parameters:
                if parameter.kind == parameter.VAR_POSITIONAL:
                    arity = 2
                    break
                if parameter.kind in (parameter.POSITIONAL_ONLY, parameter.POSITIONAL_OR_KEYWORD):
                    arity += 1
            arity = min(arity, 2)
        _ARITY[key] = arity
    return arity


def call_with_optional(function: Callable[..., Any], *arguments: Any) -> Any:
    """Call ``function`` with as many leading ``arguments`` as it accepts."""
    return function(*arguments[:positional_arity(function)])
