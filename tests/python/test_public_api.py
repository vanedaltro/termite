"""The public Python surface: ``__all__``, deprecations, errors and the 0.6 additions.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_public_api.py
"""

from __future__ import annotations

import importlib
import os
import subprocess
import sys
import inspect
import re
import types
import warnings
from pathlib import Path
from typing import Any, Callable, Iterator, List, Set, get_args

import termite_tui
from termite_tui import (
    InputKind, Session, SessionOptions, Status, TermiteError, UnsupportedError,
)
from termite_tui.app import App, AppPilot, ComposeResult, Pilot, Severity
from termite_tui.app._reactive import reactive
from termite_tui.testing import ComposePhase, SessionPilot, UpdateMode
from termite_tui.widgets import (
    ButtonVariant, DataTable, InputType, Label, Log, Orientation, VerticalScroll,
)

ROOT = Path(__file__).resolve().parents[2]

# The modules whose ``__all__`` is the frozen surface (docs/stability.md).
PUBLIC_MODULES = ["termite_tui", "termite_tui.app", "termite_tui.widgets", "termite_tui.testing",
                  "termite_tui.authoring", "termite_tui.capture"]


def public_names(module: types.ModuleType) -> Set[str]:
    """Names a star import or ``dir()`` shows that belong to the module itself.

    Imported modules, ``typing`` helpers and names imported from outside the
    module are not part of its surface; anything defined in the module (or in
    its private submodules) or a plain constant is.
    """
    own: Set[str] = set()
    for name in dir(module):
        if name.startswith("_") or name == "TYPE_CHECKING":
            continue
        value = getattr(module, name)
        if isinstance(value, types.ModuleType):
            continue
        origin = getattr(value, "__module__", None)
        if not isinstance(origin, str) or origin == module.__name__ \
                or origin.startswith(module.__name__ + "._"):
            own.add(name)
    return own


def test_every_public_module_lists_its_surface_in_all() -> None:
    for name in PUBLIC_MODULES:
        module = importlib.import_module(name)
        listed = getattr(module, "__all__", None)
        assert listed is not None, f"{name} has no __all__"
        assert len(set(listed)) == len(listed), f"{name}.__all__ repeats a name"
        missing = [item for item in listed if not hasattr(module, item)]
        assert not missing, f"{name}.__all__ names what the module lacks: {missing}"
        unlisted = public_names(module) - set(listed)
        assert not unlisted, f"{name} has public names outside __all__: {sorted(unlisted)}"


def test_the_constants_are_exported() -> None:
    for prefix in ("CAP_", "LOOP_", "STATUS_"):
        names = [name for name in vars(termite_tui) if name.startswith(prefix)]
        assert names and set(names) <= set(termite_tui.__all__), prefix


def test_the_version_matches_the_package() -> None:
    text = (ROOT / "bindings/python/pyproject.toml").read_text(encoding="utf-8")
    match = re.search(r'^version = "([^"]+)"', text, re.M)
    assert match is not None
    assert termite_tui.__version__ == match.group(1), termite_tui.__version__


def deprecated(access: Callable[[], Any], text: str) -> Any:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        value = access()
    messages = [str(warning.message) for warning in caught
                if issubclass(warning.category, DeprecationWarning)]
    assert any(text in message for message in messages), messages
    assert all(warning.filename == __file__ for warning in caught), \
        [warning.filename for warning in caught]
    return value


def test_deprecated_names_warn_and_still_work() -> None:
    assert deprecated(lambda: termite_tui.Input, "InputKind") is InputKind
    import termite_tui.app as app_module
    import termite_tui.widgets as widgets_module
    import termite_tui.testing as testing_module
    for name in ("EventDriver", "HeadlessDriver", "ManualDriver", "TerminalDriver",
                 "RuntimeSession", "rewrite_type_selectors"):
        value = deprecated(lambda: getattr(app_module, name), f"termite_tui.app.{name}")
        assert value.__name__ == name
    scroll_view = deprecated(lambda: widgets_module.ScrollView, "VerticalScroll")
    assert issubclass(scroll_view, VerticalScroll)
    legacy = deprecated(lambda: testing_module.Pilot, "SessionPilot")
    assert issubclass(legacy, SessionPilot) and legacy.__name__ == "Pilot"
    try:
        getattr(termite_tui, "NoSuchName")
    except AttributeError:
        pass
    else:
        raise AssertionError("an unknown name must raise AttributeError")


CLOCK = {"kind": "header", "key": 1, "options": {}, "clock": {"format": "%H:%M:%S"}}


def test_the_session_pilot_takes_seconds_and_textual_key_names() -> None:
    with SessionPilot(columns=30, rows=2) as pilot:
        pilot.call("submit", root=CLOCK)
        pilot.advance(61)
        assert "00:01:01" in pilot.screen_text(), pilot.screen_text()
        pilot.advance(0.5)
        pilot.advance(0.5)
        assert "00:01:02" in pilot.screen_text(), pilot.screen_text()
        deprecated(lambda: pilot.advance(millis=1000), "advance(millis=")
        assert "00:01:03" in pilot.screen_text(), pilot.screen_text()
    form = {"kind": "column", "key": 1, "children": [
        {"kind": "editor", "mode": "field", "key": 2},
        {"kind": "button", "key": 3, "text": "Go", "action": 7}]}
    with SessionPilot(columns=20, rows=4) as pilot:
        pilot.call("submit", root=form)
        pilot.call("focus", key=2)
        routed = pilot.press("shift+tab")
        assert routed is not None and routed["target"] == 2
        assert pilot.call("draw")["focus"] == 3
        routed = deprecated(lambda: pilot.press("tab", shift=True), "ctrl+a")
        assert pilot.call("draw")["focus"] == 2, routed
        pilot.press("A", "d", "a")
        assert pilot.screen_text().startswith("Ada"), pilot.screen_text()
        pilot.resize_terminal(16, 3)
        assert pilot.call("inspect")["columns"] == 16


def test_the_deprecated_pilot_keeps_milliseconds() -> None:
    import termite_tui.testing as testing_module
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", DeprecationWarning)
        legacy = testing_module.Pilot
    with legacy(columns=30, rows=2) as pilot:
        pilot.call("submit", root=CLOCK)
        pilot.advance(61_000)
        assert "00:01:01" in pilot.screen_text(), pilot.screen_text()


def test_status_codes_and_errors_name_the_failure() -> None:
    assert [status.value for status in Status] == list(range(12))
    assert Status.WRONG_THREAD == termite_tui.STATUS_WRONG_THREAD
    error = TermiteError(3)
    header = (ROOT / "crates/termite-ffi/include/termite.h").read_text(encoding="utf-8")
    block = header[header.index("Status codes:"):]
    block = block[:block.index("};")]
    declared = {name: int(value) for name, value in re.findall(r"TERMITE_(\w+) = (\d+)", block)}
    assert declared == {status.name: status.value for status in Status}, declared
    assert str(error) == "Termite error 3 (wrong thread)" and error.op is None
    assert str(TermiteError(99, "submit")) == "Termite error 99 (unknown status) in submit"
    unsupported = UnsupportedError("no deadlines")
    assert isinstance(unsupported, TermiteError) and isinstance(unsupported, RuntimeError)
    assert unsupported.status == Status.UNSUPPORTED and unsupported.message == "no deadlines"
    with Session(headless=True, columns=10, rows=2) as session:
        try:
            session.call("scroll_log", key=404)
        except TermiteError as failure:
            assert failure.op == "scroll_log" and failure.status == Status.INVALID_ARGUMENT
            assert str(failure).startswith("Termite error 1 (invalid argument) in scroll_log")
        else:
            raise AssertionError("a log operation on a missing key must fail")


def test_errors_carry_the_library_detail() -> None:
    # ABI 1.150: termite_last_error explains the failure.
    assert termite_tui.abi_version() & 0xFFFF >= 150
    with Session(headless=True, columns=10, rows=2) as session:
        try:
            session.runtime('{"op": "submit", "root": {"kind": "lable", "key": 1}}')
        except TermiteError as failure:
            assert failure.status == Status.INVALID_ARGUMENT
            assert failure.details is not None, "the library sent no detail"
            assert failure.details["kind"] == "invalid_request", failure.details
            assert failure.op == "submit" and failure.details["op"] == "submit"
            assert failure.message and "lable" in failure.message, failure.message
            assert str(failure).startswith("Termite error 1 (invalid argument) in submit: ")
        else:
            raise AssertionError("an unknown node kind must fail")
        try:
            session.call("focus", key=404)
        except TermiteError as failure:
            assert failure.details is not None and failure.details["kind"] == "invalid_focus"
            assert failure.op == "focus" and failure.message
        else:
            raise AssertionError("focusing a missing key must fail")
        session.draw()
    try:
        Session(options={"backend": "telepathy"})
    except TermiteError as failure:
        assert failure.details is not None and failure.details["kind"] == "invalid_request"
        assert failure.op == "termite_open_with_options"
        assert failure.message and "telepathy" in failure.message, failure.message
    else:
        raise AssertionError("an unknown backend must fail")
    # A detail for another status is not this failure's.
    stale = TermiteError(2, details={"status": 1, "kind": "x", "op": "y", "message": "z"})
    assert stale.details is None and stale.message is None and stale.op is None


def test_discovery_works_before_a_session_opens() -> None:
    assert termite_tui._load() is termite_tui._load(), "the library is loaded once"
    version = termite_tui.abi_version()
    assert version >> 16 == 1
    with Session(headless=True, columns=10, rows=2) as session:
        assert session.abi_version == version
        assert session.capabilities == termite_tui.capabilities()
    assert termite_tui.capabilities() & termite_tui.CAP_ATTRIBUTED_SNAPSHOT


def test_session_call_and_attributed_snapshots() -> None:
    with Session(headless=True, columns=6, rows=1) as session:
        assert session.snapshot_attributed() == b""
        session.call("submit", root={"kind": "label", "key": 1, "text": "Hi"})
        session.draw()
        frame = session.snapshot_attributed()
        assert frame and frame != session.snapshot()
        assert "bounds" not in session.accessibility_tree()["nodes"][0]
        options: SessionOptions = {"backend": "memory",
                                   "viewport": {"kind": "headless", "columns": 4, "rows": 1}}
    with Session(options=options) as other:
        assert other.call("inspect")["columns"] == 4


def test_literal_aliases_list_their_values() -> None:
    assert get_args(Severity) == ("information", "warning", "error")
    assert get_args(ButtonVariant) == ("default", "primary", "success", "warning", "error")
    assert get_args(InputType) == ("text", "integer", "number")
    assert get_args(Orientation) == ("horizontal", "vertical")
    assert get_args(UpdateMode) == ("never", "new", "always")
    assert get_args(ComposePhase) == ("start", "update", "commit", "cancel")


def methods(cls: type) -> Set[str]:
    return {name for name, _ in inspect.getmembers(cls) if not name.startswith("_")}


def test_the_sync_pilot_has_the_async_pilot_methods() -> None:
    missing = methods(Pilot) - methods(AppPilot)
    assert not missing, f"AppPilot lacks {sorted(missing)}"


class Scrolling(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        table: DataTable[Any] = DataTable(id="table", height=4)
        table.add_columns("name", "n")
        for index in range(10):
            table.add_row(f"r{9 - index}", 9 - index, key=f"k{index}")
        yield table
        with VerticalScroll(id="region"):
            for index in range(20):
                yield Label(f"line {index}", id=f"line{index}")
        yield Log(id="log", rows=3)


def test_widgets_scroll_through_public_methods() -> None:
    app = Scrolling()
    region = VerticalScroll()
    assert region.runtime_key is None
    with app.headless(size=(30, 12)) as pilot:
        region = app.query_one("#region", VerticalScroll)
        assert region.runtime_key is not None and region.scroll_offset == (0, 0)
        region.scroll_end()
        pilot.pause()
        assert region.scroll_offset == (0, 15)
        region.scroll_home()
        region.scroll_to(y=3)
        region.scroll_relative(y=2)
        pilot.pause()
        assert region.scroll_offset == (0, 5)
        app.query_one("#line15").scroll_visible()
        pilot.pause()
        assert region.scroll_offset == (0, 11)

        log = app.query_one("#log", Log)
        log.write_lines(str(index) for index in range(10))
        pilot.pause()
        assert log.line_count == 10 and log.scroll_offset == (0, 7)
        log.scroll_home()
        log.scroll_relative(y=2)
        pilot.pause()
        assert log.scroll_offset == (0, 2)
        log.scroll_end()
        pilot.pause()
        assert log.scroll_offset == (0, 7)
        try:
            log.line_count = 3  # type: ignore[misc]
        except AttributeError:
            pass
        else:
            raise AssertionError("Log.line_count must be read-only")


def test_data_tables_move_the_cursor_and_sort() -> None:
    app = Scrolling()
    with app.headless(size=(30, 12)) as pilot:
        table: DataTable[Any] = app.query_one("#table", DataTable)
        key = table.runtime_key
        assert key is not None
        table.move_cursor(row=5)
        pilot.pause()
        assert pilot.call("widget_state", key=key)["selection"]["row"] == 8
        table.sort("n")
        assert table.rows[:3] == ["k9", "k8", "k7"] and table.get_row("k9") == ["r0", 0]
        table.sort("name", key=lambda name: name[::-1], reverse=True)
        assert table.rows[0] == "k0"
        try:
            table.move_cursor(row=10)
        except IndexError:
            pass
        else:
            raise AssertionError("a row index past the end must fail")


def test_the_reactive_helper_is_private() -> None:
    assert hasattr(reactive, "_stored") and not hasattr(reactive, "stored")


def test_the_ctypes_structures_match_the_frozen_c_layouts() -> None:
    # ABI 1 freezes TermiteStyle, TermiteNode and TermiteEvent; termite.h,
    # crates/termite-ffi/src/wire.rs and tests/c/abi_layout.c pin the same numbers.
    import ctypes

    from termite_tui import _Event, _Node, _Style

    pointer = ctypes.sizeof(ctypes.c_void_p)
    assert ctypes.sizeof(_Style) == 12
    assert [getattr(_Style, name).offset for name in ("foreground", "background", "bold")] == [0, 4, 8]
    assert ctypes.sizeof(_Event) == 16
    assert [getattr(_Event, name).offset for name in ("action", "kind", "columns", "rows")] == [0, 8, 12, 14]
    offsets = [getattr(_Node, name).offset
               for name in ("key", "action", "text", "length", "parent", "kind", "flags", "style")]
    assert offsets == [0, 8, 16, 16 + pointer, 20 + pointer, 24 + pointer, 28 + pointer, 32 + pointer], offsets
    align = ctypes.alignment(_Node)
    assert ctypes.sizeof(_Node) == -(-(44 + pointer) // align) * align
    if pointer == 8:
        assert ctypes.sizeof(_Node) == 56



def test_old_python_versions_get_a_future_warning_on_import() -> None:
    """0.7 drops Python 3.9 and 3.10; 0.6 warns about them when imported."""
    environment = os.environ.copy()
    package_root = str(Path(termite_tui.__file__).resolve().parent.parent)
    environment["PYTHONPATH"] = os.pathsep.join(
        filter(None, [package_root, environment.get("PYTHONPATH")]))
    result = subprocess.run(
        [sys.executable, "-W", "error::FutureWarning", "-c", "import termite_tui"],
        capture_output=True, text=True, env=environment,
    )
    if sys.version_info < (3, 11):
        assert result.returncode != 0, "expected a FutureWarning on Python < 3.11"
        assert "Python 3.11 or later" in result.stderr
    else:
        assert result.returncode == 0, result.stderr


def tests() -> Iterator[Callable[[], None]]:
    for name, test in sorted(globals().items()):
        if name.startswith("test_") and callable(test):
            yield test


def main() -> None:
    ran: List[str] = []
    for test in tests():
        test()
        print(f"ok {test.__name__}")
        ran.append(test.__name__)
    print(f"{len(ran)} Python public API tests passed")


if __name__ == "__main__":
    main()

