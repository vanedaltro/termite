"""Python facade over Termite's versioned shared library."""

import ctypes as ct
import json
from dataclasses import dataclass
from enum import IntEnum
from pathlib import Path
import os
import sys
from typing import Any, Dict, Optional, Sequence


CAP_DASHBOARD_DOCUMENT = 1 << 0
CAP_INTERACTION_DOCUMENT = 1 << 1
CAP_CONTENT_DOCUMENT = 1 << 2
CAP_TRANSPORT_OPTIONS = 1 << 3
CAP_POINTER_BOUNDARIES = 1 << 4
CAP_FOCUS_EVENTS = 1 << 5
CAP_SCREEN_MODES = 1 << 6
CAP_HELP_PANELS = 1 << 7
CAP_MESSAGE_ROUTING = 1 << 8
CAP_REACTIVE_STATE = 1 << 9
CAP_SCROLL_REGIONS = 1 << 10
CAP_SCROLLBARS = 1 << 11
CAP_SCROLLBAR_INTERACTION = 1 << 12
CAP_SCROLLBAR_STYLESHEET = 1 << 13
CAP_THEME_PALETTES = 1 << 14
CAP_BORDER_CAPTIONS = 1 << 15
CAP_POINTER_SHAPES = 1 << 16
CAP_FORCE_SCROLL = 1 << 17
CAP_SESSION_SUBTITLE = 1 << 18
CAP_TERMINAL_SUSPENSION = 1 << 19
CAP_OUTPUT_ROUTING = 1 << 20
CAP_TIMER_CONTROL = 1 << 21
CAP_WORKER_GROUPS = 1 << 22
CAP_WORKER_PROGRESS = 1 << 23
CAP_TABLE_LABELS = 1 << 24
CAP_STYLED_TABLE_CELLS = 1 << 25
CAP_TABLE_ROW_HEIGHTS = 1 << 26
CAP_TABLE_ROW_STYLES = 1 << 27
CAP_TABLE_SORT_AND_WIDTHS = 1 << 28
CAP_FIELD_VALIDATORS = 1 << 29
CAP_INPUT_TEMPLATES = 1 << 30
CAP_VALIDATION_EVENTS = 1 << 31
CAP_PATTERN_VALIDATORS = 1 << 32
CAP_HOST_VALIDATORS = 1 << 33
CAP_LOG_OPERATIONS = 1 << 34
CAP_LOG_WRAP = 1 << 35
CAP_LOG_LINE_LIMIT = 1 << 36
CAP_LOG_TEXT_FORMAT = 1 << 37
CAP_LOG_REPR_HIGHLIGHT = 1 << 38
CAP_LOG_HIGHLIGHT_RULES = 1 << 39
CAP_LOG_RENDERABLE = 1 << 40
CAP_LOG_WRITE_SCROLL = 1 << 41
CAP_LOG_WIDTH_OPTIONS = 1 << 42
CAP_LOG_DEFERRED_WRITES = 1 << 43
CAP_LOG_ANIMATED_SCROLL = 1 << 44
CAP_COMPONENT_QUERIES = 1 << 45
CAP_TIMER_MISSED_TICKS = 1 << 46
CAP_TIMER_DIAGNOSTICS = 1 << 47
CAP_WORKER_STATES = 1 << 48
CAP_REACTIVE_REFRESH = 1 << 49
CAP_TABLE_CELL_GEOMETRY = 1 << 50
CAP_TABLE_CURSOR_STYLE = 1 << 51
CAP_TABLE_CURSOR_MOVEMENT = 1 << 52
CAP_TABLE_CLICK_ACTIVATION = 1 << 53
CAP_TABLE_ANIMATED_REVEAL = 1 << 54
CAP_ATTRIBUTED_SNAPSHOT = 1 << 55
CAP_ATTRIBUTED_TEXT = 1 << 56
CAP_TAB_STRIP = 1 << 57
CAP_CALENDAR_EVENTS = 1 << 58
CAP_CALENDAR_PRESENTATION = 1 << 59
CAP_LINE_GAUGE = 1 << 60
CAP_SPARKLINE_PRESENTATION = 1 << 61
CAP_FOOTER_ACTIONS = 1 << 62


class Kind(IntEnum):
    ROW = 1
    COLUMN = 2
    LABEL = 3
    BUTTON = 4


class Input(IntEnum):
    TAB = 1
    BACK_TAB = 2
    ENTER = 3
    ESCAPE = 4
    INTERRUPT = 5
    RESIZE = 6
    POINTER = 7


class EventKind(IntEnum):
    IDLE = 0
    UPDATED = 1
    RESIZED = 2
    ACTION = 3
    QUIT = 4
    TARGETED = 5


@dataclass(frozen=True)
class Style:
    foreground: int = 0
    background: int = 0
    bold: bool = False


@dataclass(frozen=True)
class Node:
    key: int
    kind: Kind
    parent: int = 0xFFFFFFFF
    text: str = ""
    action: int = 0
    disabled: bool = False
    style: Style = None


@dataclass(frozen=True)
class Event:
    kind: EventKind
    action: int
    columns: int
    rows: int


class TermiteError(RuntimeError):
    def __init__(self, status: int):
        super().__init__(f"Termite error {status}")
        self.status = status


class _Style(ct.Structure):
    _fields_ = [("foreground", ct.c_uint32), ("background", ct.c_uint32),
                ("bold", ct.c_uint32)]


class _Node(ct.Structure):
    _fields_ = [("key", ct.c_uint64), ("action", ct.c_uint64),
                ("text", ct.c_char_p), ("length", ct.c_uint32),
                ("parent", ct.c_uint32), ("kind", ct.c_uint32),
                ("flags", ct.c_uint32), ("style", _Style)]


class _Event(ct.Structure):
    _fields_ = [("action", ct.c_uint64), ("kind", ct.c_uint32),
                ("columns", ct.c_uint16), ("rows", ct.c_uint16)]


def _load():
    if sys.platform == "win32":
        filename = "termite_ffi.dll"
    elif sys.platform == "darwin":
        filename = "libtermite_ffi.dylib"
    else:
        filename = "libtermite_ffi.so"
    path = os.environ.get("TERMITE_LIBRARY") or str(Path(__file__).with_name(filename))
    if sys.platform == "win32" and os.path.isfile(path):
        # Windows resolves a relative DLL path against the search path, not
        # the working directory.
        path = os.path.abspath(path)
    lib = ct.CDLL(path)
    signatures = {
        "abi_version": (ct.c_uint32, []),
        "open": (ct.c_int32, [ct.c_uint32, ct.c_uint16, ct.c_uint16,
                             ct.POINTER(ct.c_uint64)]),
        "close": (ct.c_int32, [ct.c_uint64]),
        "submit": (ct.c_int32, [ct.c_uint64, ct.POINTER(_Node), ct.c_uint32]),
        "inject": (ct.c_int32, [ct.c_uint64, ct.c_uint32, ct.c_uint16, ct.c_uint16]),
        "poll": (ct.c_int32, [ct.c_uint64, ct.c_uint32, ct.POINTER(_Event)]),
        "draw": (ct.c_int32, [ct.c_uint64]),
        "snapshot": (ct.c_int32, [ct.c_uint64, ct.c_void_p, ct.c_size_t,
                                 ct.POINTER(ct.c_size_t)]),
    }
    for name, (result, args) in signatures.items():
        fn = getattr(lib, f"termite_{name}")
        fn.restype, fn.argtypes = result, args
    if lib.termite_abi_version() >> 16 != 1:
        raise RuntimeError("Termite ABI major version must be 1")
    if lib.termite_abi_version() & 0xFFFF >= 1:
        lib.termite_capabilities.argtypes = []
        lib.termite_capabilities.restype = ct.c_uint64
        lib.termite_runtime.argtypes = [ct.c_uint64, ct.c_char_p, ct.c_size_t]
        lib.termite_runtime.restype = ct.c_int32
        lib.termite_runtime_reply.argtypes = [
            ct.c_uint64, ct.c_void_p, ct.c_size_t, ct.POINTER(ct.c_size_t)]
        lib.termite_runtime_reply.restype = ct.c_int32
    if lib.termite_abi_version() & 0xFFFF >= 4:
        lib.termite_open_with_options.argtypes = [
            ct.c_char_p, ct.c_size_t, ct.POINTER(ct.c_uint64)]
        lib.termite_open_with_options.restype = ct.c_int32
    return lib


def _check(status):
    if status:
        raise TermiteError(status)


def _unsigned(value, bits):
    if not isinstance(value, int) or not 0 <= value < 2**bits:
        raise ValueError(f"expected an unsigned {bits}-bit integer")
    return value


class Session:
    """Owner-thread terminal session with explicit or context-managed close."""

    def __init__(self, *, headless: bool = False, columns: int = 0, rows: int = 0,
                 options: Optional[Dict[str, Any]] = None) -> None:
        self._lib = _load()
        handle = ct.c_uint64()
        if options is None:
            _check(self._lib.termite_open(headless, _unsigned(columns, 16),
                                         _unsigned(rows, 16), ct.byref(handle)))
        else:
            if headless or columns or rows:
                raise ValueError("pass session options or the legacy arguments")
            if not self.capabilities & CAP_TRANSPORT_OPTIONS:
                raise RuntimeError("Termite library lacks transport options")
            data = json.dumps({"version": 1, "options": options}).encode("utf-8")
            _check(self._lib.termite_open_with_options(data, len(data), ct.byref(handle)))
        self._handle = handle.value

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def close(self) -> None:
        if self._handle:
            status = self._lib.termite_close(self._handle)
            if status != 3:
                self._handle = 0
            _check(status)

    def submit(self, nodes: Sequence[Node]):
        wire = (_Node * len(nodes))()
        for index, node in enumerate(nodes):
            text = node.text.encode()
            style = node.style or Style()
            flags = int(node.disabled) | (2 if node.style is not None else 0)
            wire[index] = _Node(
                _unsigned(node.key, 64), _unsigned(node.action, 64),
                text, _unsigned(len(text), 32), _unsigned(node.parent, 32),
                node.kind, flags, _Style(_unsigned(style.foreground, 32),
                                         _unsigned(style.background, 32), style.bold))
        _check(self._lib.termite_submit(self._handle, wire, _unsigned(len(wire), 32)))

    def inject(self, kind: Input, columns=0, rows=0):
        _check(self._lib.termite_inject(self._handle, kind,
                                       _unsigned(columns, 16), _unsigned(rows, 16)))

    def poll(self, timeout_ms=0) -> Event:
        native = _Event()
        _check(self._lib.termite_poll(self._handle, _unsigned(timeout_ms, 32),
                                      ct.byref(native)))
        return Event(EventKind(native.kind), native.action, native.columns, native.rows)

    def draw(self) -> None:
        _check(self._lib.termite_draw(self._handle))

    def snapshot(self) -> bytes:
        length = ct.c_size_t()
        _check(self._lib.termite_snapshot(self._handle, None, 0, ct.byref(length)))
        data = (ct.c_uint8 * length.value)()
        _check(self._lib.termite_snapshot(self._handle, data, length, ct.byref(length)))
        return bytes(data)

    @property
    def capabilities(self) -> int:
        query = getattr(self._lib, "termite_capabilities", None)
        return query() if query is not None else 0

    @property
    def abi_version(self) -> int:
        """Return the packed major and minor ABI version."""
        return self._lib.termite_abi_version()

    def runtime(self, request: str) -> str:
        """Execute one dashboard document and return its JSON reply."""
        if not self.capabilities & CAP_DASHBOARD_DOCUMENT:
            raise RuntimeError("Termite library lacks dashboard document support")
        data = request.encode("utf-8")
        _check(self._lib.termite_runtime(self._handle, data, len(data)))
        length = ct.c_size_t()
        _check(self._lib.termite_runtime_reply(self._handle, None, 0, ct.byref(length)))
        reply = (ct.c_uint8 * length.value)()
        _check(self._lib.termite_runtime_reply(self._handle, reply, length, ct.byref(length)))
        return bytes(reply).decode("utf-8")

    def register_syntax_grammar(self, name: str, language) -> None:
        """Register a trusted generated grammar entry point by name.

        ``language`` is the parser's C entry point, such as
        ``ctypes.CDLL(path).tree_sitter_json``, or its address. Keep the loaded
        module alive until the grammar is removed or the session closes.
        """
        register = getattr(self._lib, "termite_register_syntax_grammar", None)
        if register is None:
            raise RuntimeError("Termite library lacks syntax grammar registration")
        register.argtypes = [ct.c_uint64, ct.c_char_p, ct.c_size_t, ct.c_void_p]
        register.restype = ct.c_int32
        address = language if isinstance(language, int) else ct.cast(language, ct.c_void_p).value
        if not address:
            raise ValueError("expected a grammar entry point")
        data = name.encode("utf-8")
        _check(register(self._handle, data, len(data), address))


from .capture import OutputCapture, capture_output  # noqa: E402
