"""Snapshot assertions and a scripted input driver for headless sessions.

Works with any test runner, including plain ``assert`` scripts and pytest,
and needs nothing beyond the standard library::

    from termite_tui.testing import Pilot, assert_snapshot

    def test_greeting():
        with Pilot(columns=20, rows=3) as pilot:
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
"""

from __future__ import annotations

import inspect
import json
import os
import re
from pathlib import Path
from typing import Any, Callable, Dict, Iterator, List, Optional, Tuple, Union

from . import Session

#: Sends one document request (``op`` plus fields) and returns the decoded reply.
Runtime = Callable[..., Any]

UPDATE_ENV = "TERMITE_UPDATE_SNAPSHOTS"

NEVER = "never"
NEW = "new"
ALWAYS = "always"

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


def update_mode(update: Optional[str] = None, ci: Optional[str] = None) -> str:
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
    if not hasattr(session, "runtime"):
        raise TypeError("expected a termite_tui Session or Pilot")

    def call(op: str, **fields: Any) -> Any:
        return json.loads(session.runtime(json.dumps({"op": op, **fields})))

    return call


def snapshot_text(source: Any) -> str:
    """Return the current frame of a Session or Pilot as snapshot text."""
    reply = _runtime(source)("snapshot_text")
    if reply.get("version") != 1:
        raise RuntimeError(f"unsupported snapshot version {reply.get('version')!r}")
    return str(reply["text"])


def compare_snapshots(source: Any, expected: str, actual: str,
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


def check_snapshot(source: Any, name: str, *, directory: Any = None, svg: bool = False,
                   update: Optional[str] = None, _depth: int = 1) -> str:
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


def assert_snapshot(source: Any, name: str, *, directory: Any = None, svg: bool = False,
                    update: Optional[str] = None) -> None:
    """Assert that the current frame matches the stored snapshot ``name``.

    ``source`` is a :class:`termite_tui.Session` or a :class:`Pilot`.
    """
    check_snapshot(source, name, directory=directory, svg=svg, update=update, _depth=2)


def compose_input(phase: str, text: str = "", caret: Optional[int] = None) -> Dict[str, Any]:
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


class Pilot:
    """Drive a headless session the way a person at a terminal would.

    Every input is injected and immediately routed with one
    ``poll_interaction``; the routed reply is returned so tests can feed
    actions to their own update logic. ``call`` sends any other document
    request.
    """

    def __init__(self, *, columns: int = 80, rows: int = 24, session: Any = None) -> None:
        self._owned = session is None
        self.session = session if session is not None else Session(
            headless=True, columns=columns, rows=rows)
        self._call = _runtime(self.session)

    def __enter__(self) -> "Pilot":
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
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

    def press(self, key: Any, *, shift: bool = False, control: bool = False,
              alt: bool = False) -> Optional[Dict[str, Any]]:
        """Press one key: a name such as ``"enter"`` or ``"f2"``, or a character."""
        modifiers = {name: True for name, on in
                     (("shift", shift), ("control", control), ("alt", alt)) if on}
        return self.send({"kind": "key", "key": _key_symbol(key), "phase": "press",
                          "modifiers": modifiers})

    def type(self, text: str) -> List[Dict[str, Any]]:
        """Press each character of ``text`` as its own key."""
        return [routed for routed in (self.press(ch) for ch in text) if routed is not None]

    def paste(self, text: str) -> Optional[Dict[str, Any]]:
        return self.send({"kind": "paste", "text": text})

    def text(self, text: str) -> Optional[Dict[str, Any]]:
        """Send committed text that no single key carries (an emoji, an input-method commit)."""
        return self.send({"kind": "text", "text": text})

    def compose(self, phase: str, text: str = "", caret: Optional[int] = None,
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
        return self.click_at(*self.click_point(key))

    def click(self, selector: str) -> List[Dict[str, Any]]:
        """Click the first node, in tree order, that matches a stylesheet selector."""
        keys = self.call("query", selector=selector)["keys"]
        if not keys:
            raise LookupError(f"no node matches {selector!r}")
        return self.click_key(int(keys[0]))

    def resize(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        return self.send({"kind": "resize", "columns": columns, "rows": rows})

    def advance(self, millis: int) -> None:
        """Advance the virtual clock by ``millis`` milliseconds."""
        self.call("advance_clock", millis=millis)

    def snapshot_text(self) -> str:
        return snapshot_text(self)

    def screen_text(self) -> str:
        """The current frame's symbols, one line per row, without styles."""
        lines = snapshot_text(self).split("\n")
        rows = int(lines[0].rsplit("x", 1)[1])
        return "\n".join(line[1:-1] for line in lines[2:2 + rows])

    def assert_snapshot(self, name: str, *, directory: Any = None, svg: bool = False,
                        update: Optional[str] = None) -> None:
        check_snapshot(self, name, directory=directory, svg=svg, update=update, _depth=2)
