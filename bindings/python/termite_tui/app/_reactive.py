"""Reactive attributes with validation, watchers and computed values."""

from __future__ import annotations

from typing import Any, Callable, Generic, Optional, Type, TypeVar, Union, cast, overload

T = TypeVar("T")


class _Missing:
    pass


_MISSING = _Missing()


class reactive(Generic[T]):
    """A class attribute whose changes update the interface.

    Assigning a new value runs ``validate_<name>(value)`` first (its return
    value is stored), then ``watch_<name>`` with ``(new)`` or ``(old, new)``,
    then refreshes any ``compute_<name>`` values of the same object. A widget
    repaints only its own node, so a label's new text reaches the runtime as
    one keyed ``update`` operation. ``recompose=True`` rebuilds the widget's
    children from ``compose()`` instead, keeping the runtime keys of children
    that match by type and id. ``init=True`` (the default) calls the watcher
    once with the initial value when the widget mounts.

    A callable default is a factory, so ``reactive(list)`` gives each
    instance its own list.
    """

    def __init__(self, default: Union[T, Callable[[], T]], *, layout: bool = False,
                 repaint: bool = True, init: bool = True, always_update: bool = False,
                 recompose: bool = False) -> None:
        self._default = default
        self.layout = layout
        self.repaint = repaint
        self.init = init
        self.always_update = always_update
        self.recompose = recompose
        self.name = ""
        self._attribute = ""

    def __set_name__(self, owner: Type[Any], name: str) -> None:
        self.name = name
        self._attribute = f"_reactive_{name}"

    def default_value(self) -> T:
        """The default value; a callable default is called for a fresh value."""
        if callable(self._default):
            return self._default()
        return self._default

    def _stored(self, obj: Any) -> T:
        """The stored value, initialising it from the default on first use."""
        value = obj.__dict__.get(self._attribute, _MISSING)
        if value is _MISSING:
            value = self.default_value()
            obj.__dict__[self._attribute] = value
        return cast(T, value)

    @overload
    def __get__(self, obj: None, objtype: Optional[Type[Any]] = None) -> "reactive[T]": ...

    @overload
    def __get__(self, obj: object, objtype: Optional[Type[Any]] = None) -> T: ...

    def __get__(self, obj: Optional[object], objtype: Optional[Type[Any]] = None) -> Any:
        if obj is None:
            return self
        compute = getattr(obj, f"compute_{self.name}", None)
        if compute is not None:
            return compute()
        return self._stored(obj)

    def __set__(self, obj: Any, value: T) -> None:
        if getattr(obj, f"compute_{self.name}", None) is not None:
            raise AttributeError(f"{self.name!r} is computed by compute_{self.name}()")
        validate = getattr(obj, f"validate_{self.name}", None)
        if validate is not None:
            value = validate(value)
        old = self._stored(obj)
        obj.__dict__[self._attribute] = value
        if self.always_update or old != value:
            changed = getattr(obj, "_reactive_changed", None)
            if changed is not None:
                changed(self, old, value)


class var(reactive[T]):
    """A reactive attribute that never repaints; watchers and computes still run."""

    def __init__(self, default: Union[T, Callable[[], T]], *, init: bool = True,
                 always_update: bool = False) -> None:
        super().__init__(default, repaint=False, init=init, always_update=always_update)


def reactives(cls: type) -> "dict[str, reactive[Any]]":
    """Every reactive attribute of ``cls`` by name, base classes first."""
    found: "dict[str, reactive[Any]]" = {}
    for base in reversed(cls.__mro__):
        for name, value in vars(base).items():
            if isinstance(value, reactive):
                found[name] = value
    return found
