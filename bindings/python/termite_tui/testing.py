"""Snapshot assertions and a scripted input driver for headless sessions.

Works with any test runner, including plain ``assert`` scripts and pytest,
and needs nothing beyond the standard library::

    from termite_tui.testing import SessionPilot, assert_snapshot

    def test_greeting():
        with SessionPilot(columns=20, rows=3) as pilot:
            pilot.call("submit", root={"kind": "label", "key": 1, "text": "Hello"})
            assert_snapshot(pilot, "greeting")

The snapshot text comes from the shared runtime's ``snapshot_text`` request,
so a scene produces byte-identical snapshot files from Rust and from every
binding. Snapshots are stored as ``NAME.snap`` in a ``snapshots`` directory
next to the calling test file unless ``directory`` is given. On a mismatch,
the current frame is written to ``NAME.snap.new`` and a side-by-side HTML
report to ``NAME.diff.html``, and :class:`SnapshotMismatch` (an
``AssertionError``) carries the readable cell diff.

Set ``TERMITE_UPDATE_SNAPSHOTS=1`` to accept the current frames. ``new``
records only missing snapshots and ``0`` compares only. When the variable is
unset, missing snapshots are recorded unless ``CI`` is set.

The public names are those in ``__all__``.

.. deprecated:: 0.6
   ``Pilot``: use :class:`SessionPilot`, whose ``advance`` takes seconds.
"""

from __future__ import annotations

import inspect
import json
import os
import re
import unicodedata
import warnings
from pathlib import Path
from typing import (
    TYPE_CHECKING, Any, Callable, Dict, List, Literal, Optional, Protocol, Tuple, Union,
)

from . import Session, SupportsRuntime

#: Sends one document request (``op`` plus fields) and returns the decoded reply.
Runtime = Callable[..., Any]

#: How snapshot checks treat stored files: ``"never"`` compares only, ``"new"``
#: records missing snapshots and ``"always"`` accepts the current frames.
UpdateMode = Literal["never", "new", "always"]

#: A composition step of :func:`compose_input`.
ComposePhase = Literal["start", "update", "commit", "cancel"]

UPDATE_ENV = "TERMITE_UPDATE_SNAPSHOTS"

NEVER: UpdateMode = "never"
NEW: UpdateMode = "new"
ALWAYS: UpdateMode = "always"


class HasSession(Protocol):
    """Anything whose ``session`` runs document requests, such as every pilot."""

    @property
    def session(self) -> SupportsRuntime:
        """The session the requests go to."""
        ...


#: What the snapshot helpers read from: a :class:`termite_tui.Session` (or any
#: :class:`termite_tui.SupportsRuntime`), or a pilot whose ``session`` is one.
SnapshotSource = Union[SupportsRuntime, HasSession]

_NAME = re.compile(r"[A-Za-z0-9_\-][A-Za-z0-9_.\-]*\Z")


class SnapshotMismatch(AssertionError):
    """A stored snapshot differs from the current frame."""

    def __init__(self, message: str, *, name: str, path: Path, new_path: Path,
                 report_path: Optional[Path] = None, differing_cells: int = 0,
                 diff: str = "") -> None:
        super().__init__(message)
        self.name = name
        self.path = path
        self.new_path = new_path
        self.report_path = report_path
        self.differing_cells = differing_cells
        self.diff = diff


class SnapshotMissing(SnapshotMismatch):
    """No snapshot is stored and the update mode does not allow writing one."""


def update_mode(update: Optional[str] = None, ci: Optional[str] = None) -> UpdateMode:
    """Resolve the update mode from ``TERMITE_UPDATE_SNAPSHOTS`` and ``CI`` values.

    Without arguments, both are read from the environment. Matches the Rust
    ``UpdateMode::from_values``.
    """
    if update is None and ci is None:
        update, ci = os.environ.get(UPDATE_ENV), os.environ.get("CI")
    value = (update or "").strip().lower()
    if value in ("1", "true", "yes", "always"):
        return ALWAYS
    if value == "new":
        return NEW
    if value in ("0", "false", "no", "never"):
        return NEVER
    if (ci or "").strip().lower() in ("", "0", "false"):
        return NEW
    return NEVER


def _runtime(source: Any) -> Runtime:
    """Return a function that sends one document request to the source's session."""
    session = getattr(source, "session", source)
    if isinstance(session, Session):
        return session.call
    if not hasattr(session, "runtime"):
        raise TypeError("expected a termite_tui Session or pilot")

    def call(op: str, **fields: Any) -> Any:
        return json.loads(session.runtime(json.dumps({"op": op, **fields})))

    return call


def snapshot_text(source: SnapshotSource) -> str:
    """Return the current frame of a Session or Pilot as snapshot text."""
    reply = _runtime(source)("snapshot_text")
    if reply.get("version") != 1:
        raise RuntimeError(f"unsupported snapshot version {reply.get('version')!r}")
    return str(reply["text"])


def compare_snapshots(source: SnapshotSource, expected: str, actual: str,
                      name: str = "snapshot") -> Dict[str, Any]:
    """Compare two snapshot texts with the shared runtime.

    Returns a dict with ``equal``, ``differing_cells``, ``diff`` and the HTML
    ``report``.
    """
    reply: Dict[str, Any] = _runtime(source)("snapshot_diff", expected=expected, actual=actual,
                                             name=name)
    return reply


def _caller_directory(depth: int) -> Path:
    frame = inspect.stack()[depth + 1]
    return Path(frame.filename).resolve().parent / "snapshots"


def _remove(path: Path) -> None:
    try:
        path.unlink()
    except FileNotFoundError:
        pass


def _write(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def check_snapshot(source: SnapshotSource, name: str, *, directory: Any = None,
                   svg: bool = False, update: Optional[UpdateMode] = None,
                   _depth: int = 1) -> str:
    """Compare the current frame with the snapshot ``name``.

    Returns ``"matched"``, ``"created"`` or ``"updated"``, or raises
    :class:`SnapshotMismatch`. ``update`` is ``"never"``, ``"new"`` or
    ``"always"``; by default it comes from the environment.
    """
    if not isinstance(name, str) or not _NAME.match(name):
        raise ValueError(
            f"snapshot name {name!r} must be non-empty ASCII letters, digits, '-', '_' or '.'")
    folder = Path(directory) if directory is not None else _caller_directory(_depth)
    mode = update or update_mode()
    if mode not in (NEVER, NEW, ALWAYS):
        raise ValueError(f"unknown update mode {mode!r}")
    call = _runtime(source)
    actual_text = snapshot_text(source)
    artifacts = [(f"{name}.snap", actual_text)]
    if svg:
        artifacts.append((f"{name}.svg", call("snapshot_svg")["svg"]))
    outcome = "matched"
    failure: Optional[SnapshotMismatch] = None
    for file, actual in artifacts:
        path, new_path = folder / file, folder / f"{file}.new"
        data = actual.encode("utf-8")
        stored = path.read_bytes() if path.exists() else None
        if stored == data:
            _remove(new_path)
        elif stored is None and mode != NEVER:
            _write(path, data)
            _remove(new_path)
            outcome = "created"
        elif stored is not None and mode == ALWAYS:
            _write(path, data)
            _remove(new_path)
            if outcome == "matched":
                outcome = "updated"
        elif stored is None:
            _write(new_path, data)
            if failure is None:
                failure = SnapshotMissing(
                    f"snapshot `{name}` is missing: {path}\nactual frame: {new_path}\n"
                    f"run with {UPDATE_ENV}=1 to record it",
                    name=name, path=path, new_path=new_path)
        else:
            _write(new_path, data)
            if file.endswith(".snap"):
                comparison = call("snapshot_diff", expected=stored.decode("utf-8", "replace"),
                                  actual=actual, name=name)
                cells, diff = comparison["differing_cells"], comparison["diff"]
            else:
                cells, diff = 0, "the SVG rendering differs\n"
            if failure is None or isinstance(failure, SnapshotMissing):
                report = folder / f"{name}.diff.html"
                failure = SnapshotMismatch(
                    f"snapshot `{name}` does not match {path}\n{diff}"
                    f"actual frame: {new_path}\nside-by-side report: {report}\n"
                    f"run with {UPDATE_ENV}=1 to accept the new frame",
                    name=name, path=path, new_path=new_path, report_path=report,
                    differing_cells=cells, diff=diff)
    report = folder / f"{name}.diff.html"
    if failure is None:
        _remove(report)
        return outcome
    if failure.report_path is not None:
        snap = folder / f"{name}.snap"
        expected = snap.read_bytes().decode("utf-8", "replace") if snap.exists() else ""
        reply = call("snapshot_diff", expected=expected, actual=actual_text, name=name)
        _write(report, reply["report"].encode("utf-8"))
    else:
        _remove(report)
    raise failure


def assert_snapshot(source: SnapshotSource, name: str, *, directory: Any = None,
                    svg: bool = False, update: Optional[UpdateMode] = None) -> None:
    """Assert that the current frame matches the stored snapshot ``name``.

    ``source`` is a :class:`termite_tui.Session` or a pilot.
    """
    check_snapshot(source, name, directory=directory, svg=svg, update=update, _depth=2)


def accessibility_tree(source: SnapshotSource, *, root: Optional[int] = None,
                       bounds: bool = False) -> Dict[str, Any]:
    """The accessibility tree of a Session or Pilot, without cell bounds by default."""
    fields: Dict[str, Any] = {} if bounds else {"bounds": False}
    if root is not None:
        fields["root"] = root
    reply: Dict[str, Any] = _runtime(source)("accessibility_tree", **fields)
    return reply


def accessibility_text(source: SnapshotSource, *, width: Optional[int] = None) -> str:
    """The linear rendering a screen reader hears, for a Session or Pilot."""
    fields = {} if width is None else {"width": width}
    return str(_runtime(source)("accessibility_text", **fields)["text"])


def _tree_json(tree: Any) -> str:
    return json.dumps(tree, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def check_accessibility_snapshot(source: SnapshotSource, name: str, *,
                                 directory: Any = None, tree: bool = True,
                                 update: Optional[UpdateMode] = None, _depth: int = 1) -> str:
    """Compare what assistive technology sees with the stored snapshot ``name``.

    The linear screen-reader text is stored as ``NAME.a11y.txt`` and, with
    ``tree=True``, the accessibility tree without cell bounds as
    ``NAME.a11y.json``. Trees are compared as JSON values, so a tree stored
    by another binding matches. Returns ``"matched"``, ``"created"`` or
    ``"updated"``, or raises :class:`SnapshotMismatch` with a line diff; the
    update mode works as for :func:`check_snapshot`.
    """
    import difflib

    if not isinstance(name, str) or not _NAME.match(name):
        raise ValueError(
            f"snapshot name {name!r} must be non-empty ASCII letters, digits, '-', '_' or '.'")
    folder = Path(directory) if directory is not None else _caller_directory(_depth)
    mode = update or update_mode()
    if mode not in (NEVER, NEW, ALWAYS):
        raise ValueError(f"unknown update mode {mode!r}")
    artifacts = [(f"{name}.a11y.txt", accessibility_text(source), False)]
    if tree:
        artifacts.append((f"{name}.a11y.json", _tree_json(accessibility_tree(source)), True))
    outcome = "matched"
    failure: Optional[SnapshotMismatch] = None
    for file, actual, is_json in artifacts:
        path, new_path = folder / file, folder / f"{file}.new"
        stored = path.read_text(encoding="utf-8") if path.exists() else None
        if stored is not None and (json.loads(stored) == json.loads(actual) if is_json
                                   else stored == actual):
            _remove(new_path)
        elif stored is None and mode != NEVER:
            _write(path, actual.encode("utf-8"))
            _remove(new_path)
            outcome = "created"
        elif stored is not None and mode == ALWAYS:
            _write(path, actual.encode("utf-8"))
            _remove(new_path)
            if outcome == "matched":
                outcome = "updated"
        elif failure is None:
            _write(new_path, actual.encode("utf-8"))
            if stored is None:
                failure = SnapshotMissing(
                    f"accessibility snapshot `{file}` is missing: {path}\n"
                    f"actual: {new_path}\nrun with {UPDATE_ENV}=1 to record it",
                    name=name, path=path, new_path=new_path)
            else:
                expected = _tree_json(json.loads(stored)) if is_json else stored
                diff = "".join(difflib.unified_diff(
                    expected.splitlines(True), actual.splitlines(True), str(path), "actual"))
                failure = SnapshotMismatch(
                    f"accessibility snapshot `{file}` does not match {path}\n{diff}"
                    f"actual: {new_path}\nrun with {UPDATE_ENV}=1 to accept it",
                    name=name, path=path, new_path=new_path, diff=diff)
        else:
            _write(new_path, actual.encode("utf-8"))
    if failure is not None:
        raise failure
    return outcome


def assert_accessibility_snapshot(source: SnapshotSource, name: str, *,
                                  directory: Any = None, tree: bool = True,
                                  update: Optional[UpdateMode] = None) -> None:
    """Assert that the screen-reader text (and tree) match the stored snapshot ``name``.

    ``source`` is a :class:`termite_tui.Session` or a pilot; see
    :func:`check_accessibility_snapshot`.
    """
    check_accessibility_snapshot(source, name, directory=directory, tree=tree, update=update,
                                 _depth=2)


_VIRAMAS = frozenset("्্્୍్്")
_HANGUL_PAIRS = frozenset({
    ("L", "L"), ("L", "V"), ("L", "LV"), ("L", "LVT"), ("LV", "V"), ("LV", "T"),
    ("V", "V"), ("V", "T"), ("LVT", "T"), ("T", "T"),
})


def _pictographic(code: int) -> bool:
    return (0x1F000 <= code <= 0x1FAFF or 0x2600 <= code <= 0x27BF or 0x2300 <= code <= 0x23FF
            or 0x2B00 <= code <= 0x2BFF or 0x2190 <= code <= 0x21FF
            or code in (0xA9, 0xAE, 0x203C, 0x2049, 0x2122, 0x2139, 0x3030, 0x303D, 0x3297,
                        0x3299))


def _joins(character: str) -> bool:
    """Whether a character never starts a cluster (UAX #29 Extend, ZWJ, SpacingMark)."""
    code = ord(character)
    return (unicodedata.category(character) in ("Mn", "Me", "Mc")
            # ZWNJ, ZWJ, Thai and Lao SARA AM, halfwidth (semi-)voiced marks
            or code in (0x200C, 0x200D, 0x0E33, 0x0EB3, 0xFF9E, 0xFF9F)
            or 0xFE00 <= code <= 0xFE0F
            or 0x1F3FB <= code <= 0x1F3FF or 0xE0020 <= code <= 0xE007F
            or 0xE0100 <= code <= 0xE01EF)


def _hangul(character: str) -> str:
    code = ord(character)
    if 0x1100 <= code <= 0x115F or 0xA960 <= code <= 0xA97F:
        return "L"
    if 0x1160 <= code <= 0x11A7 or 0xD7B0 <= code <= 0xD7C6:
        return "V"
    if 0x11A8 <= code <= 0x11FF or 0xD7CB <= code <= 0xD7FB:
        return "T"
    if 0xAC00 <= code <= 0xD7A3:
        return "LV" if (code - 0xAC00) % 28 == 0 else "LVT"
    return ""


def _continues(cluster: str, character: str) -> bool:
    """Whether ``character`` extends ``cluster`` (a close UAX #29 approximation)."""
    last = cluster[-1]
    if last == "\r":
        return character == "\n"
    if unicodedata.category(last) == "Cc" or unicodedata.category(character) == "Cc":
        return False
    if _joins(character):
        return True
    if (_hangul(last), _hangul(character)) in _HANGUL_PAIRS:
        return True
    code = ord(character)
    if 0x1F1E6 <= code <= 0x1F1FF:
        return len(cluster) == 1 and 0x1F1E6 <= ord(last) <= 0x1F1FF
    if last == "‍" and _pictographic(code):
        return any(_pictographic(ord(earlier)) for earlier in cluster[:-1])
    base = cluster.rstrip("‍")
    if base and base[-1] in _VIRAMAS and unicodedata.category(character) == "Lo":
        return ord(character) >> 7 == ord(base[-1]) >> 7
    return False


def clusters(text: str) -> List[str]:
    """Split ``text`` into grapheme clusters, as the runtime's editors see them.

    A close approximation of UAX #29 extended grapheme clusters from the
    standard library alone: combining marks, joiners, variation selectors,
    emoji modifiers and ZWJ sequences, flags, Hangul jamo, Indic conjuncts
    and CR LF. Where it differs, the editor still merges what it receives
    into the same value.
    """
    result: List[str] = []
    for character in text:
        if result and _continues(result[-1], character):
            result[-1] += character
        else:
            result.append(character)
    return result


def _typed_inputs(text: str) -> List[Dict[str, Any]]:
    """The inputs that type ``text``: keys for single characters, ``text`` for clusters."""
    inputs: List[Dict[str, Any]] = []
    for cluster in clusters(text):
        if len(cluster) > 1 and not any(unicodedata.category(c) == "Cc" for c in cluster):
            inputs.append({"kind": "text", "text": cluster})
        else:
            inputs.extend({"kind": "key", "key": {"character": character}, "phase": "press",
                           "modifiers": {}} for character in cluster)
    return inputs


def compose_input(phase: ComposePhase, text: str = "",
                  caret: Optional[int] = None) -> Dict[str, Any]:
    """The protocol input for one composition step; ``caret`` is a character index."""
    if phase not in ("start", "update", "commit", "cancel"):
        raise ValueError("phase must be 'start', 'update', 'commit' or 'cancel'")
    interaction: Dict[str, Any] = {"kind": "compose", "phase": phase, "text": text}
    if caret is not None:
        if not 0 <= caret <= len(text):
            raise ValueError("caret must be a character index into text")
        interaction["caret"] = len(text[:caret].encode("utf-8"))
    return interaction


def _key_symbol(key: Any) -> Any:
    """Map a key name or single character to the protocol's key symbol."""
    if isinstance(key, str) and len(key) == 1:
        return {"character": key}
    if isinstance(key, str) and re.fullmatch(r"f([1-9][0-9]?)", key):
        return {"function": int(key[1:])}
    return key


def _key_input(key: Any, flags: Dict[str, bool]) -> Dict[str, Any]:
    """The key press for a Textual-style key name, with the deprecated flag modifiers."""
    from .app._binding import parse_key

    modifiers: Dict[str, bool] = {}
    try:
        shortcut = parse_key(key) if isinstance(key, str) else None
    except ValueError:
        shortcut = None
    if shortcut is None:
        # A protocol key symbol, such as "back_tab" or {"function": 2}.
        symbol = _key_symbol(key)
    else:
        symbol = shortcut["key"]
        modifiers.update(shortcut.get("modifiers", {}))
    modifiers.update(flags)
    return {"kind": "key", "key": symbol, "phase": "press", "modifiers": modifiers}


class SessionPilot:
    """Drive a headless session the way a person at a terminal would.

    Every input is injected and immediately routed with one
    ``poll_interaction``; the routed reply is returned so tests can feed
    actions to their own update logic. ``call`` sends any other document
    request. The application pilots (:meth:`termite_tui.app.App.run_test`
    and :meth:`termite_tui.app.App.headless`) wrap it.
    """

    def __init__(self, *, columns: int = 80, rows: int = 24, session: Any = None) -> None:
        self._owned = session is None
        self.session = session if session is not None else Session(
            headless=True, columns=columns, rows=rows)
        self._call = _runtime(self.session)

    def __enter__(self) -> "SessionPilot":
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
        """Close the session if the pilot opened it; a session passed in stays open."""
        if self._owned:
            self.session.close()

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request and decode its reply."""
        return self._call(op, **fields)

    def send(self, interaction: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        """Inject one normalized input and route it."""
        if not self.call("inject_interaction", input=interaction)["accepted"]:
            return None
        routed: Optional[Dict[str, Any]] = self.call("poll_interaction", timeout_ms=0)
        return routed

    def press(self, *keys: Any, shift: Optional[bool] = None, control: Optional[bool] = None,
              alt: Optional[bool] = None) -> Optional[Dict[str, Any]]:
        """Press keys given as Textual-style names: ``"q"``, ``"enter"``, ``"f2"``, ``"ctrl+p"``.

        Returns the routed reply of the last key. A name the key syntax does
        not know is sent as a protocol key symbol (such as ``"back_tab"``).

        .. deprecated:: 0.6
           The ``shift``, ``control`` and ``alt`` keywords: write
           ``"shift+tab"`` or ``"ctrl+a"`` instead.
        """
        if not keys:
            raise TypeError("press() needs at least one key")
        flags = {name: True for name, on in
                 (("shift", shift), ("control", control), ("alt", alt)) if on}
        if shift is not None or control is not None or alt is not None:
            warnings.warn("the shift, control and alt keywords of press() are deprecated since "
                          "0.6 and will be removed in 0.7; write the modifiers in the key name, "
                          "such as 'ctrl+a'", DeprecationWarning, stacklevel=2)
        routed: Optional[Dict[str, Any]] = None
        for key in keys:
            routed = self.send(_key_input(key, flags))
        return routed

    def type(self, text: str) -> List[Dict[str, Any]]:
        """Type ``text`` one grapheme cluster at a time.

        A one-character cluster is pressed as its key. A cluster of several
        characters (an emoji sequence, a letter with combining marks) is sent
        as one ``text`` input, so it is never split into keys; clusters with
        control characters (CR LF) are still pressed one key per character.
        """
        routed: List[Dict[str, Any]] = []
        for interaction in _typed_inputs(text):
            reply = self.send(interaction)
            if reply is not None:
                routed.append(reply)
        return routed

    def paste(self, text: str) -> Optional[Dict[str, Any]]:
        """Paste ``text`` as one bracketed paste."""
        return self.send({"kind": "paste", "text": text})

    def text(self, text: str) -> Optional[Dict[str, Any]]:
        """Send committed text that no single key carries (an emoji, an input-method commit)."""
        return self.send({"kind": "text", "text": text})

    def compose(self, phase: ComposePhase, text: str = "", caret: Optional[int] = None,
                ) -> Optional[Dict[str, Any]]:
        """Send one input-method composition step, as a browser or GUI host would.

        ``phase`` is ``"start"``, ``"update"`` (``text`` is the preedit),
        ``"commit"`` (``text`` is inserted as one edit) or ``"cancel"``.
        ``caret`` is a character index into ``text`` (the end when omitted);
        it is sent as the protocol's UTF-8 byte offset. The focused ``Input``
        or ``TextArea`` shows the preedit without changing its value until
        the commit. Needs ABI 1.141 (feature ``input_composition``).
        """
        return self.send(compose_input(phase, text, caret))

    def click_at(self, column: int, row: int) -> List[Dict[str, Any]]:
        """Press and release the left button on a cell."""
        routed = []
        for pointer in ({"down": "left"}, {"up": "left"}):
            reply = self.send({"kind": "pointer", "column": column, "row": row,
                               "pointer": pointer})
            if reply is not None:
                routed.append(reply)
        return routed

    def click_point(self, key: int) -> Tuple[int, int]:
        """The middle of a node's visible area, as ``(column, row)``."""
        inspected = self.call("inspect")
        for entry in inspected["geometry"]:
            if entry["key"] != key:
                continue
            bx, by, bw, bh = entry["bounds"]
            cx, cy, cw, ch = entry["clip"]
            left, top = max(bx, cx), max(by, cy)
            right, bottom = min(bx + bw, cx + cw), min(by + bh, cy + ch)
            if right > left and bottom > top:
                column, row = left + (right - left - 1) // 2, top + (bottom - top - 1) // 2
                if 0 <= column < inspected["columns"] and 0 <= row < inspected["rows"]:
                    return column, row
        raise LookupError(f"node {key} is not visible")

    def click_key(self, key: int) -> List[Dict[str, Any]]:
        """Click the middle of the visible area of the node with key ``key``."""
        return self.click_at(*self.click_point(key))

    def click(self, selector: str) -> List[Dict[str, Any]]:
        """Click the first node, in tree order, that matches a stylesheet selector."""
        keys = self.call("query", selector=selector)["keys"]
        if not keys:
            raise LookupError(f"no node matches {selector!r}")
        return self.click_key(int(keys[0]))

    def resize(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        """Resize the headless terminal to ``columns`` by ``rows``."""
        return self.send({"kind": "resize", "columns": columns, "rows": rows})

    def resize_terminal(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        """Textual's name for :meth:`resize`."""
        return self.resize(columns, rows)

    def advance(self, seconds: Optional[float] = None, *,
                millis: Optional[int] = None) -> None:
        """Advance the session clock by ``seconds`` and let the timers that fell due run.

        .. deprecated:: 0.6
           The ``millis`` keyword: pass seconds instead.
        """
        if millis is not None:
            if seconds is not None:
                raise TypeError("pass seconds or millis, not both")
            warnings.warn("advance(millis=...) is deprecated since 0.6 and will be removed in "
                          "0.7; pass seconds, as in advance(0.5)", DeprecationWarning,
                          stacklevel=2)
            self.call("advance_clock", millis=millis)
            return
        if seconds is None:
            raise TypeError("advance() needs the seconds to move the clock by")
        self.call("advance_clock", millis=int(round(seconds * 1000)))

    def snapshot_text(self) -> str:
        """The current frame as snapshot text, with styles (see :func:`snapshot_text`)."""
        return snapshot_text(self)

    def screen_text(self) -> str:
        """The current frame's symbols, one line per row, without styles."""
        lines = snapshot_text(self).split("\n")
        rows = int(lines[0].rsplit("x", 1)[1])
        return "\n".join(line[1:-1] for line in lines[2:2 + rows])

    def assert_snapshot(self, name: str, *, directory: Any = None, svg: bool = False,
                        update: Optional[UpdateMode] = None) -> None:
        """Assert that the current frame matches the stored snapshot ``name`` (see :func:`assert_snapshot`).
        """
        check_snapshot(self, name, directory=directory, svg=svg, update=update, _depth=2)

    # Accessibility ------------------------------------------------------------

    def accessibility_tree(self, *, root: Optional[int] = None,
                           bounds: bool = False) -> Dict[str, Any]:
        """The accessibility tree, without cell bounds unless ``bounds=True``."""
        return accessibility_tree(self, root=root, bounds=bounds)

    def accessibility_text(self, *, width: Optional[int] = None) -> str:
        """The linear rendering a screen reader hears."""
        return accessibility_text(self, width=width)

    def accessibility_events(self) -> Dict[str, Any]:
        """Tree changes and announcements since the previous call (the first starts them)."""
        reply: Dict[str, Any] = self.call("accessibility_events")
        return reply

    def accessible(self, key: int) -> Dict[str, Any]:
        """The accessibility node of one component."""
        nodes = accessibility_tree(self, root=key)["nodes"]
        if not nodes:
            raise LookupError(f"node {key} is not in the accessibility tree")
        node: Dict[str, Any] = nodes[0]
        return node

    def screen_reader_transcript(self) -> List[Dict[str, str]]:
        """The screen-reader lines written since the previous call (screen-reader mode)."""
        return list(self.call("screen_reader_transcript")["lines"])

    def assert_accessibility_snapshot(self, name: str, *, directory: Any = None,
                                      tree: bool = True,
                                      update: Optional[UpdateMode] = None) -> None:
        """Compare the screen-reader text and tree with ``NAME.a11y.txt`` and ``.a11y.json``."""
        check_accessibility_snapshot(self, name, directory=directory, tree=tree, update=update,
                                     _depth=2)


class _LegacyPilot(SessionPilot):
    """The 0.5 session pilot; :meth:`advance` takes milliseconds.

    .. deprecated:: 0.6
       Use :class:`SessionPilot`, whose ``advance`` takes seconds.
    """

    def advance(self, millis: Optional[float] = None, *,  # type: ignore[override]
                seconds: Optional[float] = None) -> None:
        """Advance the clock by ``millis`` milliseconds (or by ``seconds``)."""
        if seconds is not None:
            super().advance(seconds)
        elif millis is None:
            raise TypeError("advance() needs the milliseconds to move the clock by")
        else:
            self.call("advance_clock", millis=int(millis))


_LegacyPilot.__name__ = _LegacyPilot.__qualname__ = "Pilot"

if TYPE_CHECKING:
    #: Deprecated since 0.6: use :class:`SessionPilot` (whose ``advance`` takes seconds).
    Pilot = _LegacyPilot
else:
    def __getattr__(name: str) -> Any:
        if name == "Pilot":
            warnings.warn("termite_tui.testing.Pilot is deprecated since 0.6 and will be removed "
                          "in 0.7; use SessionPilot, whose advance() takes seconds",
                          DeprecationWarning, stacklevel=2)
            return _LegacyPilot
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "ALWAYS", "ComposePhase", "HasSession", "NEVER", "NEW", "Runtime", "SessionPilot", "SnapshotMismatch",
    "SnapshotMissing", "SnapshotSource", "UPDATE_ENV", "UpdateMode", "accessibility_text",
    "accessibility_tree", "assert_accessibility_snapshot", "assert_snapshot",
    "check_accessibility_snapshot", "check_snapshot", "clusters", "compare_snapshots",
    "compose_input", "snapshot_text", "update_mode",
]
