"""Key bindings: ``BINDINGS`` entries and key names."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Dict, Iterable, List, Optional, Tuple, Union

_NAMED: Dict[str, Union[str, Dict[str, Any]]] = {
    "enter": "enter", "return": "enter", "tab": "tab", "escape": "escape", "esc": "escape",
    "backspace": "backspace", "delete": "delete", "insert": "insert",
    "up": "up", "down": "down", "left": "left", "right": "right",
    "home": "home", "end": "end", "pageup": "page_up", "page_up": "page_up",
    "pagedown": "page_down", "page_down": "page_down",
    "space": {"character": " "},
    "plus": {"character": "+"}, "minus": {"character": "-"},
    "question_mark": {"character": "?"}, "exclamation_mark": {"character": "!"},
    "comma": {"character": ","}, "full_stop": {"character": "."},
    "slash": {"character": "/"}, "colon": {"character": ":"},
    "semicolon": {"character": ";"}, "equals_sign": {"character": "="},
    "underscore": {"character": "_"}, "asterisk": {"character": "*"},
}
_MODIFIERS = {"ctrl": "control", "control": "control", "shift": "shift", "alt": "alt",
              "option": "alt", "meta": "meta", "super": "super_key", "cmd": "super_key",
              "hyper": "hyper"}
_DISPLAY = {"page_up": "pageup", "page_down": "pagedown"}


def parse_key(key: str) -> Dict[str, Any]:
    """Turn ``"q"``, ``"+"``, ``"ctrl+c"``, ``"shift+tab"`` or ``"f2"`` into a protocol shortcut."""
    if not key:
        raise ValueError("empty key")
    parts = key.split("+") if len(key) > 1 else [key]
    if parts[-1] == "" and len(parts) >= 2:
        # "ctrl++" is Ctrl with the plus key.
        parts = parts[:-2] + ["+"]
    *modifiers, name = parts
    modifier_flags: Dict[str, bool] = {}
    for modifier in modifiers:
        flag = _MODIFIERS.get(modifier.lower())
        if flag is None:
            raise ValueError(f"unknown modifier {modifier!r} in key {key!r}")
        modifier_flags[flag] = True
    symbol: Union[str, Dict[str, Any]]
    lowered = name.lower()
    if len(name) == 1:
        symbol = {"character": name}
    elif lowered in _NAMED:
        symbol = _NAMED[lowered]
    elif lowered.startswith("f") and lowered[1:].isdigit() and 1 <= int(lowered[1:]) <= 24:
        symbol = {"function": int(lowered[1:])}
    else:
        raise ValueError(f"unknown key name {name!r} in {key!r}")
    shortcut: Dict[str, Any] = {"key": symbol}
    if modifier_flags:
        shortcut["modifiers"] = modifier_flags
    return shortcut


def key_name(interaction: Dict[str, Any]) -> Tuple[str, Optional[str]]:
    """The Textual-style key name and printable character of a key interaction."""
    symbol = interaction.get("key")
    character: Optional[str] = None
    if isinstance(symbol, dict) and "character" in symbol:
        character = str(symbol["character"])
        name = {" ": "space"}.get(character, character)
    elif isinstance(symbol, dict) and "function" in symbol:
        name = f"f{symbol['function']}"
    else:
        name = _DISPLAY.get(str(symbol), str(symbol))
    modifiers = interaction.get("modifiers") or {}
    prefix = "".join(f"{label}+" for flag, label in (
        ("control", "ctrl"), ("alt", "alt"), ("super_key", "super"), ("shift", "shift"))
        if modifiers.get(flag) and not (flag == "shift" and character is not None))
    if prefix:
        character = None
    return prefix + name, character


@dataclass(frozen=True)
class Binding:
    """One key binding: ``key`` (comma-separated alternatives), the ``action`` it
    runs and the ``description`` the footer and command palette show.

    ``show=False`` keeps the binding out of the footer. ``priority=True``
    lets an app or screen binding win over widget bindings for the same key.
    """

    key: str
    action: str
    description: str = ""
    show: bool = True
    key_display: Optional[str] = None
    priority: bool = False
    id: Optional[str] = None

    def keys(self) -> List[str]:
        """The keys this binding matches: ``key`` split at commas (a lone ``","`` is the comma key)."""
        if self.key == ",":
            return [","]
        return [part.strip() for part in self.key.split(",") if part.strip()]


BindingType = Union[Binding, Tuple[str, str], Tuple[str, str, str]]


def make_bindings(entries: Iterable[BindingType]) -> List[Binding]:
    """Normalise ``BINDINGS`` entries (tuples or :class:`Binding`)."""
    result: List[Binding] = []
    for entry in entries:
        if isinstance(entry, Binding):
            result.append(entry)
        elif isinstance(entry, tuple) and len(entry) in (2, 3):
            result.append(Binding(*entry))
        else:
            raise TypeError(f"invalid binding {entry!r}")
    return result
