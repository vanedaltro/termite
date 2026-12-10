"""Python facade over Termite's versioned shared library.

The public names are those in ``__all__``. Names that start with an
underscore and the imported standard-library modules are private.

.. deprecated:: 0.6
   ``Input``: use :class:`InputKind`, which no longer clashes with
   ``termite_tui.widgets.Input``.
"""

from __future__ import annotations

import ctypes as ct
import json
from dataclasses import dataclass
from enum import IntEnum
from pathlib import Path
import os
import sys
import threading
import warnings
from typing import (
    TYPE_CHECKING, Any, Dict, List, Optional, Protocol, Sequence, TypedDict, Union,
)

if sys.version_info < (3, 11):
    warnings.warn(
        "termite-tui 0.7 drops Python %d.%d, which no longer receives security fixes "
        "upstream; termite-tui 0.7 and 1.0 need Python 3.11 or later"
        % sys.version_info[:2],
        FutureWarning,
        stacklevel=2,
    )

#: The package version; the crates and the C library of a release share it.
__version__ = "0.6.0"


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

# ABI 1.136 event-loop features, reported by ``event_loop_features()``.
LOOP_WAKE = 1 << 0
LOOP_POST = 1 << 1
LOOP_WAIT_FD = 1 << 2
LOOP_WAIT_HANDLE = 1 << 3
LOOP_NEXT_DEADLINE = 1 << 4

# Status codes with a meaning callers may want to test (see :class:`Status`).
STATUS_WRONG_THREAD = 3
STATUS_CLOSED = 8
STATUS_QUEUE_FULL = 11


class Status(IntEnum):
    """Every status code of the C ABI, as in :attr:`TermiteError.status`.

    A code added in ABI 1.N is returned only by functions and operations
    added in 1.N or later; treat any unknown nonzero code as a failure.
    """

    OK = 0
    INVALID_ARGUMENT = 1
    INVALID_HANDLE = 2
    WRONG_THREAD = 3
    BUFFER_TOO_SMALL = 4
    INVALID_VIEW = 5
    TERMINAL_ERROR = 6
    PANIC = 7
    CLOSED = 8
    INVALID_UTF8 = 9
    UNSUPPORTED = 10
    QUEUE_FULL = 11


class Kind(IntEnum):
    """Node kinds for :attr:`Node.kind` (the C constants ``TERMITE_ROW`` and so on)."""

    ROW = 1
    COLUMN = 2
    LABEL = 3
    BUTTON = 4


class InputKind(IntEnum):
    """Inputs for :meth:`Session.inject` (the C constants ``TERMITE_TAB`` and so on).

    ``RESIZE`` takes the new size and ``POINTER`` the clicked cell as columns and rows.
    """

    TAB = 1
    BACK_TAB = 2
    ENTER = 3
    ESCAPE = 4
    INTERRUPT = 5
    RESIZE = 6
    POINTER = 7


class EventKind(IntEnum):
    """Event kinds in :attr:`Event.kind`.

    ``IDLE``: nothing happened. ``UPDATED``: state changed, so draw again. ``RESIZED``:
    the event holds the new size. ``ACTION``: a button or binding reported
    :attr:`Event.action`. ``QUIT``: the session should end. ``TARGETED``: a pointer press
    or a focusable container's activation hit the node whose key is in :attr:`Event.action`.
    """

    IDLE = 0
    UPDATED = 1
    RESIZED = 2
    ACTION = 3
    QUIT = 4
    TARGETED = 5


@dataclass(frozen=True)
class Style:
    """Colors and weight of a styled :class:`Node`.

    Colors are codes: 0 default, 1 white, 2 cyan, ``0x100 | index`` for the 256-color
    palette and ``0x01RRGGBB`` for RGB.
    """

    foreground: int = 0
    background: int = 0
    bold: bool = False


@dataclass(frozen=True)
class Node:
    """One node of a tree for :meth:`Session.submit`.

    ``key`` is unique in the tree, ``action`` is what a button reports when activated,
    and ``parent`` is the index of an earlier row or column (the default marks the root).
    A ``style`` styles the node.
    """

    key: int
    kind: Kind
    parent: int = 0xFFFFFFFF
    text: str = ""
    action: int = 0
    disabled: bool = False
    style: Optional[Style] = None


@dataclass(frozen=True)
class Event:
    """What :meth:`Session.poll` reports; ``columns`` and ``rows`` hold the size after a resize."""

    kind: EventKind
    action: int
    columns: int
    rows: int


@dataclass(frozen=True)
class Posted:
    """A message posted from any thread, read on the owner thread."""

    tag: int
    payload: Optional[str] = None

    def json(self) -> Any:
        """Decode the payload as JSON, or return None without one."""
        return None if self.payload is None else json.loads(self.payload)


def _status_name(status: int) -> str:
    try:
        return Status(status).name.lower().replace("_", " ")
    except ValueError:
        return "unknown status"


class TermiteError(RuntimeError):
    """A failed call: the C ABI status code in :attr:`status`.

    :attr:`op` names the document operation when the failure came from one,
    and :attr:`message` carries the detail when one is known. From ABI
    1.150 the library explains a failed call (``termite_last_error``):
    :attr:`details` is that object, with ``status``, ``kind``, ``op`` and
    ``message`` keys, and fills :attr:`message` and a missing :attr:`op`.
    ``kind`` is stable; the text of the message is not part of the API, so
    test :attr:`status` or ``details["kind"]`` instead.
    """

    def __init__(self, status: int, op: Optional[str] = None,
                 message: Optional[str] = None,
                 details: Optional[Dict[str, Any]] = None) -> None:
        if details is not None and details.get("status") != status:
            details = None
        if details is not None:
            op = op or details.get("op")
            message = message or details.get("message")
        text = f"Termite error {status} ({_status_name(status)})"
        if op:
            text += f" in {op}"
        if message:
            text += f": {message}"
        super().__init__(text)
        self.status = status
        self.op = op
        self.message = message
        #: The ``termite_last_error`` object, or None before ABI 1.150 and
        #: for failures the library does not explain.
        self.details = details


class UnsupportedError(TermiteError):
    """The loaded library lacks a feature or has another ABI major version.

    Its :attr:`status` is :attr:`Status.UNSUPPORTED`. It is a
    :class:`TermiteError`, so it is also a ``RuntimeError``.
    """

    def __init__(self, message: str, op: Optional[str] = None) -> None:
        super().__init__(Status.UNSUPPORTED, op, message)


class SupportsRuntime(Protocol):
    """Anything that runs one JSON document request, such as a :class:`Session`."""

    def runtime(self, request: str) -> str:
        """Run one document request (JSON text) and return its JSON reply."""
        ...


class SessionOptions(TypedDict, total=False):
    """The options mapping of ``Session(options=...)`` (transport options version 1).

    Every key is optional; ``docs/transport-protocol.md`` describes the values.
    """

    backend: str
    viewport: Dict[str, Any]
    input: Dict[str, Any]
    scrolling_regions: bool
    accessibility: Dict[str, bool]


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


_LIBRARIES: Dict[str, Any] = {}
_LIBRARIES_LOCK = threading.Lock()


def _library_path() -> str:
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
    return path


def _load() -> Any:
    """The shared library, loaded once per path and then reused."""
    path = _library_path()
    with _LIBRARIES_LOCK:
        lib = _LIBRARIES.get(path)
        if lib is None:
            lib = _open_library(path)
            _LIBRARIES[path] = lib
        return lib


def _open_library(path: str) -> Any:
    lib: Any = ct.CDLL(path)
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
        raise UnsupportedError("Termite ABI major version must be 1")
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
    if hasattr(lib, "termite_last_error"):
        lib.termite_last_error.argtypes = [
            ct.c_uint64, ct.c_void_p, ct.c_size_t, ct.POINTER(ct.c_size_t)]
        lib.termite_last_error.restype = ct.c_int32
    if hasattr(lib, "termite_snapshot_attributed"):
        lib.termite_snapshot_attributed.argtypes = [
            ct.c_uint64, ct.c_void_p, ct.c_size_t, ct.POINTER(ct.c_size_t)]
        lib.termite_snapshot_attributed.restype = ct.c_int32
    if hasattr(lib, "termite_event_loop_features"):
        loop = {
            "event_loop_features": (ct.c_uint64, []),
            "waker": (ct.c_int32, [ct.c_uint64, ct.POINTER(ct.c_uint64)]),
            "wake": (ct.c_int32, [ct.c_uint64]),
            "post": (ct.c_int32, [ct.c_uint64, ct.c_uint64, ct.c_char_p, ct.c_size_t]),
            "wait_handle": (ct.c_int32, [ct.c_uint64, ct.POINTER(ct.c_ssize_t)]),
            "next_deadline_ms": (ct.c_int32, [ct.c_uint64, ct.POINTER(ct.c_int64)]),
        }
        for name, (result, args) in loop.items():
            fn = getattr(lib, f"termite_{name}")
            fn.restype, fn.argtypes = result, args
    return lib


def event_loop_features() -> int:
    """Return the LOOP_* bits the loaded library supports, or 0 before ABI 1.136."""
    lib = _load()
    query = getattr(lib, "termite_event_loop_features", None)
    return int(query()) if query is not None else 0


def abi_version() -> int:
    """The loaded library's packed ABI version: the major in the high 16 bits.

    Call it before opening a session to check for a feature, as with
    :func:`capabilities`.
    """
    return int(_load().termite_abi_version())


def capabilities() -> int:
    """The loaded library's capability bits (the ``CAP_*`` constants), or 0 without any."""
    query = getattr(_load(), "termite_capabilities", None)
    return int(query()) if query is not None else 0


def _last_error(lib: Any, handle: int) -> Optional[Dict[str, Any]]:
    """The detail of the last failed call on ``handle``, or of this thread's open or close for 0.

    None before ABI 1.150 or when the library has no detail.
    """
    query = getattr(lib, "termite_last_error", None)
    if query is None:
        return None
    length = ct.c_size_t()
    if query(handle, None, 0, ct.byref(length)) or not length.value:
        return None
    data = (ct.c_uint8 * length.value)()
    if query(handle, data, length, ct.byref(length)):
        return None
    try:
        details = json.loads(bytes(data).decode("utf-8"))
    except ValueError:
        return None
    return details if isinstance(details, dict) else None


def _check(status: int, op: Optional[str] = None, lib: Any = None, handle: int = 0) -> None:
    """Raise TermiteError for a failed status, with the library's detail when ``lib`` is given."""
    if status:
        details = None if lib is None else _last_error(lib, handle)
        raise TermiteError(status, op, details=details)


def _unsigned(value: int, bits: int) -> int:
    if not isinstance(value, int) or not 0 <= value < 2**bits:
        raise ValueError(f"expected an unsigned {bits}-bit integer")
    return value


def _payload(payload: Union[str, bytes, None]) -> Optional[bytes]:
    if payload is None or isinstance(payload, bytes):
        return payload
    if isinstance(payload, str):
        return payload.encode("utf-8")
    raise TypeError("payload must be str, bytes or None")


class Waker:
    """Thread-safe handle that wakes a session and posts messages to it.

    Obtain it with ``Session.waker()`` on the owner thread. ``wake`` and
    ``post`` may then run on any thread, including while the owner blocks in
    ``poll``; ctypes releases the GIL during the call. After the session
    closes they raise ``TermiteError``.
    """

    def __init__(self, lib: Any, waker_id: int) -> None:
        self._lib = lib
        self.id = waker_id

    def wake(self) -> None:
        """Interrupt a blocking poll and make the wait handle ready."""
        _check(self._lib.termite_wake(self.id))

    def post(self, tag: int, payload: Union[str, bytes, None] = None) -> None:
        """Queue a tagged message with an optional UTF-8 payload."""
        data = _payload(payload)
        _check(self._lib.termite_post(self.id, _unsigned(tag, 64), data,
                                      0 if data is None else len(data)))

    def post_json(self, tag: int, value: Any) -> None:
        """Queue a tagged message whose payload is ``value`` encoded as JSON."""
        self.post(tag, json.dumps(value))


class Session:
    """Owner-thread terminal session with explicit or context-managed close."""

    def __init__(self, *, headless: bool = False, columns: int = 0, rows: int = 0,
                 options: Optional[SessionOptions] = None) -> None:
        self._lib = _load()
        handle = ct.c_uint64()
        if options is None:
            _check(self._lib.termite_open(headless, _unsigned(columns, 16),
                                         _unsigned(rows, 16), ct.byref(handle)), lib=self._lib)
        else:
            if headless or columns or rows:
                raise ValueError("pass session options or the legacy arguments")
            if not self.capabilities & CAP_TRANSPORT_OPTIONS:
                raise UnsupportedError("Termite library lacks transport options")
            data = json.dumps({"version": 1, "options": options}).encode("utf-8")
            _check(self._lib.termite_open_with_options(data, len(data), ct.byref(handle)),
                   lib=self._lib)
        self._handle = handle.value
        self._waker: Optional[Waker] = None
        self._waker_lock = threading.Lock()

    def __enter__(self) -> "Session":
        return self

    def _check(self, status: int, op: Optional[str] = None) -> None:
        _check(status, op, self._lib, self._handle)

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
        """Close the session and give the terminal back.

        Closing twice does nothing. A call from another thread raises :class:`TermiteError` with
        :data:`STATUS_WRONG_THREAD` and leaves the session open.
        """
        if self._handle:
            status = self._lib.termite_close(self._handle)
            if status != 3:
                self._handle = 0
            # A released handle's detail is the thread's (handle 0).
            self._check(status)

    def submit(self, nodes: Sequence[Node]) -> None:
        """Replace the view with ``nodes``: the root first, then each node after its parent.

        Legacy (ABI 1.0), frozen but supported: prefer :meth:`runtime` with
        the ``submit`` operation.
        """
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
        self._check(self._lib.termite_submit(self._handle, wire, _unsigned(len(wire), 32)))

    def inject(self, kind: InputKind, columns: int = 0, rows: int = 0) -> None:
        """Handle one input as if the terminal had sent it; read the outcome with :meth:`poll`.

        Legacy (ABI 1.0), frozen but supported: prefer the
        ``inject_interaction`` operation.
        """
        self._check(self._lib.termite_inject(self._handle, kind,
                                            _unsigned(columns, 16), _unsigned(rows, 16)))

    def poll(self, timeout_ms: int = 0) -> Event:
        """Wait up to ``timeout_ms`` for the next input and handle it; nothing to handle is ``IDLE``.

        Legacy (ABI 1.0), frozen but supported: prefer the
        ``poll_interaction`` operation with ``pointer_boundaries: true``.
        """
        native = _Event()
        self._check(self._lib.termite_poll(self._handle, _unsigned(timeout_ms, 32),
                                           ct.byref(native)))
        return Event(EventKind(native.kind), native.action, native.columns, native.rows)

    def draw(self) -> None:
        """Lay out and paint the submitted tree, keeping the frame for :meth:`snapshot`."""
        self._check(self._lib.termite_draw(self._handle))

    def snapshot(self) -> bytes:
        """The last drawn frame in the ``termite_snapshot`` encoding (empty before the first draw).

        Legacy (ABI 1.0), frozen but supported: prefer the attributed
        snapshot or the ``snapshot_text`` operation.
        """
        length = ct.c_size_t()
        self._check(self._lib.termite_snapshot(self._handle, None, 0, ct.byref(length)))
        data = (ct.c_uint8 * length.value)()
        self._check(self._lib.termite_snapshot(self._handle, data, length, ct.byref(length)))
        return bytes(data)

    def snapshot_attributed(self) -> bytes:
        """The last drawn frame with text attributes (ABI 1.56; empty before the first draw).

        The bytes use the attributed snapshot format of
        ``docs/transport-protocol.md``. Raises :class:`UnsupportedError` on an
        older library.
        """
        query = getattr(self._lib, "termite_snapshot_attributed", None)
        if query is None:
            raise UnsupportedError("Termite library lacks attributed snapshots")
        length = ct.c_size_t()
        self._check(query(self._handle, None, 0, ct.byref(length)))
        data = (ct.c_uint8 * length.value)()
        self._check(query(self._handle, data, length, ct.byref(length)))
        return bytes(data)

    @property
    def capabilities(self) -> int:
        """The library's capability bits (the ``CAP_*`` constants), or 0 when it has none."""
        query = getattr(self._lib, "termite_capabilities", None)
        return int(query()) if query is not None else 0

    @property
    def abi_version(self) -> int:
        """Return the packed major and minor ABI version."""
        return int(self._lib.termite_abi_version())

    def runtime(self, request: str) -> str:
        """Execute one document request (JSON text) and return its JSON reply."""
        return self._runtime(request, None)

    def _runtime(self, request: str, op: Optional[str]) -> str:
        if not self.capabilities & CAP_DASHBOARD_DOCUMENT:
            raise UnsupportedError("Termite library lacks dashboard document support", op)
        data = request.encode("utf-8")
        self._check(self._lib.termite_runtime(self._handle, data, len(data)), op)
        length = ct.c_size_t()
        self._check(self._lib.termite_runtime_reply(self._handle, None, 0, ct.byref(length)), op)
        reply = (ct.c_uint8 * length.value)()
        self._check(
            self._lib.termite_runtime_reply(self._handle, reply, length, ct.byref(length)), op)
        return bytes(reply).decode("utf-8")

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document operation with its fields and return the decoded reply.

        ``session.call("query", selector=".error")`` is
        ``json.loads(session.runtime('{"op": "query", "selector": ".error"}'))``.
        A rejected request raises :class:`TermiteError` with :attr:`TermiteError.op` set.
        """
        return json.loads(self._runtime(json.dumps({"op": op, **fields}), op))

    def _request(self, op: str, **fields: Any) -> Any:
        return self.call(op, **fields)

    # Accessibility (ABI 1.140 and 1.146) --------------------------------------

    def announce(self, text: str, *, assertive: bool = False) -> None:
        """Queue a message for screen readers; ``assertive`` interrupts the reader."""
        self._request("announce", text=text, politeness="assertive" if assertive else "polite")

    def accessibility_tree(self, *, root: Optional[int] = None,
                           bounds: bool = False) -> Dict[str, Any]:
        """The active screen's accessibility tree: ``focus``, ``active`` and ``nodes``.

        ``root`` limits it to one component's subtree; ``bounds=True`` adds
        each node's cell bounds (the default leaves them out, as the pilots do).
        """
        fields: Dict[str, Any] = {} if bounds else {"bounds": False}
        if root is not None:
            fields["root"] = root
        reply: Dict[str, Any] = self._request("accessibility_tree", **fields)
        return reply

    def accessibility_text(self, *, width: Optional[int] = None) -> str:
        """The linear rendering a screen reader hears, wrapped at ``width`` if given."""
        fields = {} if width is None else {"width": width}
        return str(self._request("accessibility_text", **fields)["text"])

    def accessibility_events(self) -> Dict[str, Any]:
        """Tree changes (``events``) and ``announcements`` since the previous call.

        The first call starts the comparison and returns what is queued.
        """
        reply: Dict[str, Any] = self._request("accessibility_events")
        return reply

    @property
    def reduced_motion(self) -> bool:
        """Whether transitions, animated scrolling and blinking are off (ABI 1.139)."""
        return bool(self._request("reduced_motion")["enabled"])

    @reduced_motion.setter
    def reduced_motion(self, enabled: bool) -> None:
        self._request("reduced_motion", enabled=bool(enabled))

    @property
    def screen_reader(self) -> bool:
        """Whether the session writes a screen-reader transcript (ABI 1.146).

        Open a live session with ``options={..., "accessibility":
        {"screen_reader": True}}``; a headless session can also switch it
        by assignment.
        """
        return bool(self._request("screen_reader")["enabled"])

    @screen_reader.setter
    def screen_reader(self, enabled: bool) -> None:
        self._request("screen_reader", enabled=bool(enabled))

    def screen_reader_transcript(self) -> List[Dict[str, str]]:
        """The transcript lines since the previous call, as ``{"kind", "text"}`` dicts."""
        return list(self._request("screen_reader_transcript")["lines"])

    def waker(self) -> Waker:
        """Enable cross-thread wakeups and return the session's thread-safe waker.

        Call it on the owner thread before starting the threads that use it.
        Once enabled, a blocking ``poll`` returns early (idle) when another
        thread wakes the session, posts a message or a worker finishes.
        """
        with self._waker_lock:
            if self._waker is None:
                waker = getattr(self._lib, "termite_waker", None)
                if waker is None:
                    raise UnsupportedError("Termite library lacks cross-thread wakeups")
                output = ct.c_uint64()
                self._check(waker(self._handle, ct.byref(output)))
                self._waker = Waker(self._lib, output.value)
            return self._waker

    def wake(self) -> None:
        """Wake the session; thread-safe once ``waker()`` ran on the owner."""
        self.waker().wake()

    def post(self, tag: int, payload: Union[str, bytes, None] = None) -> None:
        """Post a message; thread-safe once ``waker()`` ran on the owner."""
        self.waker().post(tag, payload)

    def poll_posted(self) -> Optional[Posted]:
        """Read the oldest posted message on the owner thread, or None."""
        reply = self.call("poll_posted")
        if reply is None:
            return None
        return Posted(int(reply["tag"]), reply.get("payload"))

    def wait_handle(self) -> int:
        """Return the OS readiness handle: a file descriptor on Unix, a HANDLE on Windows.

        It becomes ready while input, posted messages, a wake, a finished
        worker or a due deadline need servicing. Then call the non-blocking
        polls until idle: ``poll_posted()`` until None, ``poll(0)`` (or the
        ``poll_interaction`` operation) until idle and the ``poll_runtime``
        operation until null. The session owns the handle; never close it.
        """
        query = getattr(self._lib, "termite_wait_handle", None)
        if query is None:
            raise UnsupportedError("Termite library lacks wait handles")
        output = ct.c_ssize_t()
        self._check(query(self._handle, ct.byref(output)))
        return int(output.value)

    def next_deadline(self) -> Optional[float]:
        """Seconds an external loop may sleep before servicing, or None.

        Zero means work is pending. Headless sessions count on their manual
        clock, so the value is how far ``advance_clock`` must move.
        """
        query = getattr(self._lib, "termite_next_deadline_ms", None)
        if query is None:
            raise UnsupportedError("Termite library lacks deadlines")
        output = ct.c_int64()
        self._check(query(self._handle, ct.byref(output)))
        return None if output.value < 0 else output.value / 1000.0

    def register_syntax_grammar(self, name: str, language: Any) -> None:
        """Register a trusted generated grammar entry point by name.

        ``language`` is the parser's C entry point, such as
        ``ctypes.CDLL(path).tree_sitter_json``, or its address. Keep the loaded
        module alive until the grammar is removed or the session closes.
        """
        register = getattr(self._lib, "termite_register_syntax_grammar", None)
        if register is None:
            raise UnsupportedError("Termite library lacks syntax grammar registration")
        register.argtypes = [ct.c_uint64, ct.c_char_p, ct.c_size_t, ct.c_void_p]
        register.restype = ct.c_int32
        address = language if isinstance(language, int) else ct.cast(language, ct.c_void_p).value
        if not address:
            raise ValueError("expected a grammar entry point")
        data = name.encode("utf-8")
        self._check(register(self._handle, data, len(data), address))


from .capture import OutputCapture, capture_output  # noqa: E402

if TYPE_CHECKING:
    #: Deprecated since 0.6: use :class:`InputKind`.
    Input = InputKind
else:
    def __getattr__(name: str) -> Any:
        if name == "Input":
            warnings.warn("termite_tui.Input is deprecated since 0.6 and will be removed in "
                          "0.7; use termite_tui.InputKind", DeprecationWarning, stacklevel=2)
            return InputKind
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "CAP_ATTRIBUTED_SNAPSHOT", "CAP_ATTRIBUTED_TEXT", "CAP_BORDER_CAPTIONS",
    "CAP_CALENDAR_EVENTS", "CAP_CALENDAR_PRESENTATION", "CAP_COMPONENT_QUERIES",
    "CAP_CONTENT_DOCUMENT", "CAP_DASHBOARD_DOCUMENT", "CAP_FIELD_VALIDATORS",
    "CAP_FOCUS_EVENTS", "CAP_FOOTER_ACTIONS", "CAP_FORCE_SCROLL", "CAP_HELP_PANELS",
    "CAP_HOST_VALIDATORS", "CAP_INPUT_TEMPLATES", "CAP_INTERACTION_DOCUMENT",
    "CAP_LINE_GAUGE", "CAP_LOG_ANIMATED_SCROLL", "CAP_LOG_DEFERRED_WRITES",
    "CAP_LOG_HIGHLIGHT_RULES", "CAP_LOG_LINE_LIMIT", "CAP_LOG_OPERATIONS",
    "CAP_LOG_RENDERABLE", "CAP_LOG_REPR_HIGHLIGHT", "CAP_LOG_TEXT_FORMAT",
    "CAP_LOG_WIDTH_OPTIONS", "CAP_LOG_WRAP", "CAP_LOG_WRITE_SCROLL", "CAP_MESSAGE_ROUTING",
    "CAP_OUTPUT_ROUTING", "CAP_PATTERN_VALIDATORS", "CAP_POINTER_BOUNDARIES",
    "CAP_POINTER_SHAPES", "CAP_REACTIVE_REFRESH", "CAP_REACTIVE_STATE", "CAP_SCREEN_MODES",
    "CAP_SCROLLBARS", "CAP_SCROLLBAR_INTERACTION", "CAP_SCROLLBAR_STYLESHEET",
    "CAP_SCROLL_REGIONS", "CAP_SESSION_SUBTITLE", "CAP_SPARKLINE_PRESENTATION",
    "CAP_STYLED_TABLE_CELLS", "CAP_TABLE_ANIMATED_REVEAL", "CAP_TABLE_CELL_GEOMETRY",
    "CAP_TABLE_CLICK_ACTIVATION", "CAP_TABLE_CURSOR_MOVEMENT", "CAP_TABLE_CURSOR_STYLE",
    "CAP_TABLE_LABELS", "CAP_TABLE_ROW_HEIGHTS", "CAP_TABLE_ROW_STYLES",
    "CAP_TABLE_SORT_AND_WIDTHS", "CAP_TAB_STRIP", "CAP_TERMINAL_SUSPENSION",
    "CAP_THEME_PALETTES", "CAP_TIMER_CONTROL", "CAP_TIMER_DIAGNOSTICS",
    "CAP_TIMER_MISSED_TICKS", "CAP_TRANSPORT_OPTIONS", "CAP_VALIDATION_EVENTS",
    "CAP_WORKER_GROUPS", "CAP_WORKER_PROGRESS", "CAP_WORKER_STATES",
    "Event", "EventKind", "InputKind", "Kind", "LOOP_NEXT_DEADLINE", "LOOP_POST",
    "LOOP_WAIT_FD", "LOOP_WAIT_HANDLE", "LOOP_WAKE", "Node", "OutputCapture", "Posted",
    "STATUS_CLOSED", "STATUS_QUEUE_FULL", "STATUS_WRONG_THREAD", "Session", "SessionOptions",
    "Status", "Style", "SupportsRuntime", "TermiteError", "UnsupportedError", "Waker",
    "abi_version", "capabilities", "capture_output", "event_loop_features",
]
