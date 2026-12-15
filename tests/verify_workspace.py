"""Verify the same navigation workload through the six staged consumers."""

import fcntl
import json
import os
from pathlib import Path
import pty
import signal
import struct
import subprocess
import sys
import termios
import time
import xml.etree.ElementTree as ET

from verify_foundation import wait_for


def match(expected, observed, context):
    if isinstance(expected, dict):
        assert isinstance(observed, dict), (context, expected, observed)
        for key, value in expected.items():
            assert key in observed, (context, key, observed)
            match(value, observed[key], (*context, key))
    elif isinstance(expected, list):
        assert isinstance(observed, list) and len(expected) == len(observed), (context, expected, observed)
        for index, (want, got) in enumerate(zip(expected, observed)):
            match(want, got, (*context, index))
    else:
        assert expected == observed, (context, expected, observed)


def frame_cells(encoded):
    frame = bytes.fromhex(encoded)
    width, height = struct.unpack_from("<HH", frame)
    offset = 4
    cells = []
    for _ in range(width * height):
        glyph_width, foreground, background, bold, length = struct.unpack_from("<HIIBI", frame, offset)
        offset += 15
        cells.append({
            "symbol": frame[offset:offset + length].decode(),
            "width": glyph_width,
            "foreground": foreground,
            "background": background,
            "bold": bool(bold),
        })
        offset += length
    assert offset == len(frame)
    return width, cells


def dashboard_consumers(stage, lua):
    return {
        "Rust": [stage / "rust-dashboard"],
        "C": [stage / "c-dashboard"],
        "C++": [stage / "cpp-dashboard"],
        "Python": [sys.executable, stage / "dashboard.py"],
        "Go": [stage / "go-dashboard"],
        "Lua": [lua, stage / "dashboard.lua"],
    }


def strip_keys(value, keys):
    if isinstance(value, dict):
        return {key: strip_keys(item, keys) for key, item in value.items() if key not in keys}
    if isinstance(value, list):
        return [strip_keys(item, keys) for item in value]
    return value


def verify_replay(stage, lua, fixture="workspace", options=None, arguments=(), volatile=()):
    """Replay a fixture through every API and compare their replies.

    Keys in `volatile` hold wall-clock measurements, which the fixture's
    subset expectations leave out and the cross-language comparison ignores.

    A step with `"reject": true` in place of `expect` is a request every API
    must refuse: it is replayed after the accepted steps before it, and the
    consumer must answer those and then fail on it.
    """
    source = Path(__file__).parent / "fixtures" / f"{fixture}.ndjson"
    steps = [json.loads(line) for line in source.read_text(encoding="utf-8").splitlines()]
    consumers = dashboard_consumers(stage, lua)
    verify_rejections(stage, consumers, steps, options, arguments, fixture)
    steps = [step for step in steps if not step.get("reject")]
    workload = "".join(json.dumps(step["request"], ensure_ascii=False) + "\n" for step in steps)
    reference = None
    for name, command in consumers.items():
        if options is not None:
            command = [*command, json.dumps(options)]
        result = subprocess.run([*command, *arguments], input=workload, cwd=stage, timeout=15,
                                capture_output=True, encoding="utf-8")
        assert result.returncode == 0, (name, result.stderr)
        replies = [strip_keys(json.loads(line), volatile) for line in result.stdout.splitlines()]
        assert len(replies) == len(steps), (name, len(replies), len(steps))
        for index, (step, reply) in enumerate(zip(steps, replies), 1):
            match(step["expect"], reply, (name, index, step["request"]["op"]))
            if "cells" in step or "cell_styles" in step:
                width, cells = frame_cells(reply["snapshot"])
                for column, row, text in step.get("cells", []):
                    start = row * width + column
                    actual = "".join(cell["symbol"] for cell in cells[start:start + len(text)])
                    assert actual == text, (name, index, text, actual)
                for column, row, style in step.get("cell_styles", []):
                    match(style, cells[row * width + column], (name, index, column, row))
            if "svg_spans" in step:
                document = ET.fromstring(reply["svg"])
                assert document.tag == "{http://www.w3.org/2000/svg}svg"
                spans = [node.text for node in document if node.tag.endswith("}text")]
                assert spans == step["svg_spans"], (name, index, spans)
            if "svg_images" in step:
                document = ET.fromstring(reply["svg"])
                images = [node.get("href") for node in document if node.tag.endswith("}image")]
                assert images == step["svg_images"], (name, index, [image[:40] for image in images])
            if "svg_fills" in step:
                document = ET.fromstring(reply["svg"])
                fills = sorted({node.get("fill") for node in document.iter() if node.get("fill")})
                assert fills == step["svg_fills"], (name, index, fills)
        if reference is None:
            reference = replies
        else:
            assert replies == reference, (name, "replies differ from native Rust")
        print(f"{name}: all {len(steps)} {fixture} replies match")


def verify_rejections(stage, consumers, steps, options, arguments, fixture):
    """Every API refuses each `reject` step after answering the steps before it."""
    for index, step in enumerate(steps):
        if not step.get("reject"):
            continue
        accepted = [earlier["request"] for earlier in steps[:index] if not earlier.get("reject")]
        workload = "".join(json.dumps(request, ensure_ascii=False) + "\n"
                           for request in [*accepted, step["request"]])
        for name, command in consumers.items():
            if options is not None:
                command = [*command, json.dumps(options)]
            result = subprocess.run([*command, *arguments], input=workload, cwd=stage, timeout=15,
                                    capture_output=True, encoding="utf-8")
            context = (name, index + 1, step["request"])
            assert result.returncode != 0, (*context, "accepted a request it must reject")
            assert len(result.stdout.splitlines()) == len(accepted), (*context, result.stderr)
    rejected = sum(1 for step in steps if step.get("reject"))
    if rejected:
        print(f"{', '.join(consumers)}: all {rejected} {fixture} rejections refused")


SYNTAX_FIXTURES = ("editor-syntax-catalog", "editor-syntax-profiles", "editor-syntax-switching")


def syntax_available(stage, lua):
    """Every consumer reports the same optional syntax support."""
    request = json.dumps({"op": "syntax_catalog"}) + "\n"
    answers = {}
    for name, command in dashboard_consumers(stage, lua).items():
        result = subprocess.run(command, input=request, cwd=stage, timeout=15,
                                capture_output=True, text=True)
        assert result.returncode == 0, (name, result.stderr)
        reply = json.loads(result.stdout)
        if not reply["available"]:
            assert reply == {"available": False, "grammars": [], "themes": [], "profiles": []}, (
                name, reply)
        answers[name] = reply["available"]
    assert len(set(answers.values())) == 1, answers
    return next(iter(answers.values()))


def verify_syntax_replays(stage, lua):
    """Replay grammar-backed editors when the installed library has the syntax feature."""
    if not syntax_available(stage, lua):
        print("All consumers report syntax profiles unavailable in this installation")
        return
    for fixture in SYNTAX_FIXTURES:
        verify_replay(stage, lua, fixture)


def verify_python_capture():
    """Scoped Python print capture reaches stream subscribers in order."""
    import io
    import threading
    from termite_tui import Session, capture_output

    def request(session, document):
        return json.loads(session.runtime(json.dumps(document)))

    def events(session):
        received = []
        while (event := request(session, {"op": "poll_widget"})) is not None:
            assert event["outcome"]["kind"] == "output", event
            received.append((event["key"], event["outcome"]["stream"], event["outcome"]["text"]))
        return received

    scene = {"kind": "column", "key": 1, "children": [
        {"kind": "log", "key": 3, "limit": 4, "rows": 2},
        {"kind": "label", "key": 4, "text": "both"},
        {"kind": "label", "key": 5, "text": "errors"},
    ]}
    host_out, host_err = sys.stdout, sys.stderr
    with Session(headless=True, columns=12, rows=4) as session:
        request(session, {"op": "submit", "root": scene})
        request(session, {"op": "subscribe_output", "key": 4, "streams": ["stdout", "stderr"]})
        request(session, {"op": "subscribe_output", "key": 5, "streams": ["stderr"]})
        with capture_output(session) as capture:
            print("a", "b")
            sys.stderr.write("warn")
            worker = threading.Thread(target=print, args=("thread",))
            worker.start()
            worker.join()
            try:
                sys.stdout.fileno()
                raise AssertionError("captured stdout exposed a descriptor")
            except io.UnsupportedOperation:
                pass
        assert sys.stdout is host_out and sys.stderr is host_err
        assert capture.session is session
        assert events(session) == [
            (4, "stdout", "a"), (4, "stdout", " "), (4, "stdout", "b"), (4, "stdout", "\n"),
            (4, "stderr", "warn"), (5, "stderr", "warn"),
            (4, "stdout", "thread"), (4, "stdout", "\n"),
        ], "Python capture order"
        with capture_output(session, stderr=False):
            sys.stdout.write("é" * 9000)
        assert events(session) == [(4, "stdout", "é" * 8192), (4, "stdout", "é" * 808)]

        request(session, {"op": "unsubscribe_output", "key": 4})
        echo = io.StringIO()
        sys.stderr = echo
        try:
            try:
                with capture_output(session, stdout=False, tee=True):
                    assert sys.stdout is host_out and sys.stderr is not echo
                    print("tee", file=sys.stderr)
                    raise KeyError("scope")
            except KeyError:
                pass
            assert sys.stdout is host_out and sys.stderr is echo
        finally:
            sys.stderr = host_err
        assert echo.getvalue() == "tee\n", echo.getvalue()
        assert events(session) == [(5, "stderr", "tee"), (5, "stderr", "\n")]

        with capture_output(session, stdout=False) as closing:
            session.close()
            try:
                sys.stderr.write("closed")
                raise AssertionError("closed session accepted captured output")
            except BrokenPipeError:
                pass
        assert sys.stderr is host_err and closing.session is session
    print("Python: scoped output capture matches stream subscribers")


def verify_terminal(stage, enhanced):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 48, 0, 0))
        process = subprocess.Popen([stage / "rust-workspace", "--trace-input"], cwd=stage,
                                   stdin=slave, stdout=slave, stderr=subprocess.PIPE,
                                   start_new_session=True)
        terminal = bytearray()
        trace = bytearray()
        deadline = time.monotonic() + 12

        def draw_contains(marker):
            wait_for(master, terminal, marker, deadline)

        def report_contains(marker):
            wait_for(process.stderr.fileno(), trace, marker, deadline)

        draw_contains(b"\x1b[?u")
        if enhanced:
            os.write(master, b"\x1b[?7u")
        os.write(master, b"\x1b[?1;2c")
        report_contains(b"key_phases: true" if enhanced else b"key_phases: false")
        draw_contains(b"Termite Workspace")
        for mode in (1000, 1004, 1006, 2004):
            assert f"\x1b[?{mode}h".encode() in terminal

        if enhanced:
            # Flags 1, 2 and 8 plus 16 (report associated text).
            assert b"\x1b[>27u" in terminal, bytes(terminal)
            os.write(master, b"\x1b[120;1:1u\x1b[120;1:2u\x1b[120;1:3u")
            report_contains(b"Character('x'), phase: Press")
            report_contains(b"Character('x'), phase: Repeat")
            report_contains(b"Character('x'), phase: Release")
            # Kitty flag 16: associated text replaces the base-layout key
            # (AltGr+q types "@"), and multi-scalar text arrives as one input.
            os.write(master, b"\x1b[113;1;64u")
            report_contains(b"Character('@'), phase: Press")
            os.write(master, b"\x1b[128075;1;128075:127997u")
            report_contains('Text { text: "\U0001f44b\U0001f3fd" }'.encode())
            os.write(master, b"\x1b[103;5:1u")
            report_contains(b"outcome: Action(13)")
            os.write(master, b"\x1b[<32;2;1M\x1b[<67;2;1M\x1b[<64;2;1M")
            report_contains(b"pointer: Drag(Left)")
            report_contains(b"Wheel { x: 1, y: 0 }")
            report_contains(b"Wheel { x: 0, y: -1 }")
            os.write(master, "\x1b[200~alpha\nβ\x1b[201~".encode())
            report_contains('Paste { text: "alpha\\nβ" }, target: Some(2)'.encode())
            assert trace.count(b"target: Some(3), outcome: Targeted(3)") == 3, trace.decode()

            os.write(master, b"\x1b[O\x1b[I")
            report_contains(b"TerminalFocus { focused: false }")
            report_contains(b"TerminalFocus { focused: true }")
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 10, 40, 0, 0))
            os.kill(process.pid, signal.SIGWINCH)
            report_contains(b"Resize { columns: 40, rows: 10 }")

            trace.clear()
            os.write(master, b"\x1b[<0;1;1M\x1b[<0;1;1m")
            report_contains(b"target: Some(9), outcome: Action(10)")
            report_contains(b'Resumed { screen: "commands" }')
            draw_contains(b"Open secondary")
            os.write(master, b"notif\t\r")
            report_contains(b'ModalResult { screen: "commands", result: Some("Show notification") }')
            report_contains(b'Resumed { screen: "workspace" }')
            draw_contains(b"Selected")

            trace.clear()
            os.write(master, b"\x1b[<0;19;5M\x1b[<0;19;5m")
            report_contains(b"target: Some(8), outcome: Action(10)")
            report_contains(b'Resumed { screen: "commands" }')
            os.write(master, b"\x1b[27;1:1u")
            report_contains(b'Resumed { screen: "workspace" }')
        else:
            os.write(master, b"\t")
            report_contains(b"key: Tab, phase: Press")

        os.write(master, b"\x1b[27;1:1u" if enhanced else b"\x1b")
        draw_contains(b"\x1b[?1049l")
        assert process.wait(timeout=5) == 0
        for mode in (1000, 1004, 1006, 2004):
            assert f"\x1b[?{mode}l".encode() in terminal
        assert (b"\x1b[<1u" in terminal or b"\x1b[<u" in terminal) == enhanced
        assert termios.tcgetattr(slave) == before
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


if __name__ == "__main__":
    stage = Path(sys.argv[1]).resolve()
    from termite_tui import Session

    with Session(headless=True, columns=1, rows=1) as session:
        assert session.abi_version >> 16 == 1 and session.abi_version & 0xFFFF >= 71
    subprocess.run([sys.argv[2], "-e", 'local abi = require("termite").abi_version(); '
                    'assert(abi >> 16 == 1 and abi & 0xffff >= 71)'],
                   cwd=stage, timeout=15, check=True)
    verify_replay(stage, sys.argv[2])
    verify_replay(stage, sys.argv[2], "focus")
    verify_replay(stage, sys.argv[2], "focusable-containers")
    verify_replay(stage, sys.argv[2], "split-panes")
    verify_replay(stage, sys.argv[2], "screen-modes")
    verify_replay(stage, sys.argv[2], "screen-maximize")
    verify_replay(stage, sys.argv[2], "deferred-mount")
    verify_replay(stage, sys.argv[2], "screen-maximize-escape")
    verify_replay(stage, sys.argv[2], "notifications")
    verify_replay(stage, sys.argv[2], "color-policy")
    verify_replay(stage, sys.argv[2], "help-panels")
    verify_replay(stage, sys.argv[2], "binding-tables")
    verify_replay(stage, sys.argv[2], "binding-table-scroll")
    verify_replay(stage, sys.argv[2], "binding-table-measure")
    verify_replay(stage, sys.argv[2], "binding-footer-availability")
    verify_replay(stage, sys.argv[2], "messages")
    verify_replay(stage, sys.argv[2], "reactive-state")
    verify_replay(stage, sys.argv[2], "reactive-refresh")
    verify_replay(stage, sys.argv[2], "scroll-regions")
    verify_replay(stage, sys.argv[2], "aligned-reveal")
    verify_replay(stage, sys.argv[2], "scroll-motion")
    verify_replay(stage, sys.argv[2], "scrollbars")
    verify_replay(stage, sys.argv[2], "scrollbar-styles")
    verify_replay(stage, sys.argv[2], "stylesheet-nesting")
    verify_replay(stage, sys.argv[2], "stylesheet-states")
    verify_replay(stage, sys.argv[2], "stylesheet-siblings")
    verify_replay(stage, sys.argv[2], "stylesheet-variables")
    verify_replay(stage, sys.argv[2], "theme-palettes")
    verify_replay(stage, sys.argv[2], "theme-derivatives")
    verify_replay(stage, sys.argv[2], "theme-paint-tokens")
    verify_replay(stage, sys.argv[2], "stylesheet-text-attributes")
    verify_replay(stage, sys.argv[2], "stylesheet-text-inheritance")
    verify_replay(stage, sys.argv[2], "inline-text-attributes")
    verify_replay(stage, sys.argv[2], "stylesheet-colors")
    verify_replay(stage, sys.argv[2], "stylesheet-alpha")
    verify_replay(stage, sys.argv[2], "stylesheet-surfaces")
    verify_replay(stage, sys.argv[2], "stylesheet-decorations")
    verify_replay(stage, sys.argv[2], "stylesheet-borders")
    verify_replay(stage, sys.argv[2], "stylesheet-edge-shorthands")
    verify_replay(stage, sys.argv[2], "stylesheet-edge-colors")
    verify_replay(stage, sys.argv[2], "stylesheet-collapsed-borders")
    verify_replay(stage, sys.argv[2], "border-captions")
    verify_replay(stage, sys.argv[2], "stylesheet-keylines")
    verify_replay(stage, sys.argv[2], "stylesheet-opacity")
    verify_replay(stage, sys.argv[2], "stylesheet-links")
    verify_replay(stage, sys.argv[2], "standalone-link")
    verify_replay(stage, sys.argv[2], "stylesheet-pointer")
    verify_replay(stage, sys.argv[2], "pointer-defaults")
    verify_replay(stage, sys.argv[2], "list-viewport")
    verify_replay(stage, sys.argv[2], "structured-list-items")
    verify_replay(stage, sys.argv[2], "select-dismissal")
    verify_replay(stage, sys.argv[2], "choice-viewport")
    verify_replay(stage, sys.argv[2], "select-floating")
    verify_replay(stage, sys.argv[2], "select-search")
    verify_replay(stage, sys.argv[2], "select-values")
    verify_replay(stage, sys.argv[2], "choice-paging")
    verify_replay(stage, sys.argv[2], "tree-navigation")
    verify_replay(stage, sys.argv[2], "tree-sibling-expansion")
    verify_replay(stage, sys.argv[2], "tree-initial-expansion")
    verify_replay(stage, sys.argv[2], "toggle-position")
    verify_replay(stage, sys.argv[2], "radio-modes")
    verify_replay(stage, sys.argv[2], "calendar-events")
    verify_replay(stage, sys.argv[2], "calendar-presentation")
    verify_replay(stage, sys.argv[2], "chart-and-gauge")
    verify_replay(stage, sys.argv[2], "drawing-markers")
    verify_replay(stage, sys.argv[2], "subcell-markers")
    verify_replay(stage, sys.argv[2], "inline-images")
    verify_replay(stage, sys.argv[2], "chart-presentation")
    verify_replay(stage, sys.argv[2], "chart-presentation-ticks")
    verify_replay(stage, sys.argv[2], "chart-presentation-legend")
    verify_replay(stage, sys.argv[2], "chart-presentation-geometry")
    verify_replay(stage, sys.argv[2], "bar-charts-and-heatmaps")
    verify_replay(stage, sys.argv[2], "live-series")
    verify_replay(stage, sys.argv[2], "chart-interaction")
    verify_replay(stage, sys.argv[2], "chart-axes-annotations")
    verify_replay(stage, sys.argv[2], "chart-candlestick-box-plot")
    verify_replay(stage, sys.argv[2], "pie-chart")
    verify_replay(stage, sys.argv[2], "custom-widgets")
    verify_replay(stage, sys.argv[2], "accessibility")
    verify_replay(stage, sys.argv[2], "screen-reader")
    verify_replay(stage, sys.argv[2], "component-notifications")
    verify_replay(stage, sys.argv[2], "system-commands")
    verify_replay(stage, sys.argv[2], "sparkline-presentation")
    verify_replay(stage, sys.argv[2], "sparkline-buckets")
    verify_replay(stage, sys.argv[2], "big-text")
    verify_replay(stage, sys.argv[2], "progress-presentation")
    verify_replay(stage, sys.argv[2], "footer-actions")
    verify_replay(stage, sys.argv[2], "keymaps")
    verify_replay(stage, sys.argv[2], "screen-titles")
    verify_replay(stage, sys.argv[2], "footer-scroll")
    verify_replay(stage, sys.argv[2], "header-expansion")
    verify_replay(stage, sys.argv[2], "footer-animation")
    verify_replay(stage, sys.argv[2], "footer-presentation")
    verify_replay(stage, sys.argv[2], "header-action")
    verify_replay(stage, sys.argv[2], "header-clock")
    verify_replay(stage, sys.argv[2], "button-pointer")
    verify_replay(stage, sys.argv[2], "footer-groups")
    verify_replay(stage, sys.argv[2], "footer-palette")
    verify_replay(stage, sys.argv[2], "inline-header-styles")
    verify_replay(stage, sys.argv[2], "inline-footer-styles")
    verify_replay(stage, sys.argv[2], "stylesheet-text-flow")
    verify_replay(stage, sys.argv[2], "paragraph-wrap-trim")
    verify_replay(stage, sys.argv[2], "stylesheet-line-padding")
    verify_replay(stage, sys.argv[2], "stylesheet-transitions")
    verify_replay(stage, sys.argv[2], "rendered-tabs")
    verify_replay(stage, sys.argv[2], "markdown-text-flow")
    verify_replay(stage, sys.argv[2], "markdown-attributes")
    verify_replay(stage, sys.argv[2], "markdown-stream")
    verify_replay(stage, sys.argv[2], "editor-soft-wrap")
    verify_replay(stage, sys.argv[2], "editor-tabs")
    verify_syntax_replays(stage, sys.argv[2])
    verify_replay(stage, sys.argv[2], "editor-pointer-selection")
    verify_replay(stage, sys.argv[2], "editor-cursor-decorations")
    verify_replay(stage, sys.argv[2], "cross-widget-selection")
    verify_replay(stage, sys.argv[2], "screen-text-selection")
    verify_replay(stage, sys.argv[2], "rule-orientation")
    verify_replay(stage, sys.argv[2], "digits-formatted")
    verify_replay(stage, sys.argv[2], "stylesheet-spacing")
    verify_replay(stage, sys.argv[2], "stylesheet-placement")
    verify_replay(stage, sys.argv[2], "stylesheet-display")
    verify_replay(stage, sys.argv[2], "stylesheet-layers")
    verify_replay(stage, sys.argv[2], "stylesheet-position")
    verify_replay(stage, sys.argv[2], "stylesheet-constraints")
    verify_replay(stage, sys.argv[2], "stylesheet-screen-overlays")
    verify_replay(stage, sys.argv[2], "stylesheet-shadows")
    verify_replay(stage, sys.argv[2], "stylesheet-overflow")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-scroll")
    verify_replay(stage, sys.argv[2], "scroll-policy")
    verify_replay(stage, sys.argv[2], "scroll-anchor")
    verify_replay(stage, sys.argv[2], "stylesheet-widget-overflow")
    verify_replay(stage, sys.argv[2], "grid-and-docking")
    verify_replay(stage, sys.argv[2], "grid-slot-sizing")
    verify_replay(stage, sys.argv[2], "grid-span-sizing")
    verify_replay(stage, sys.argv[2], "item-grid")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-edges")
    verify_replay(stage, sys.argv[2], "stylesheet-grid")
    verify_replay(stage, sys.argv[2], "stylesheet-box-sizing")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-sizing")
    verify_replay(stage, sys.argv[2], "stylesheet-stream")
    verify_replay(stage, sys.argv[2], "stylesheet-layout-switch")
    verify_replay(stage, sys.argv[2], "stylesheet-layer-layout")
    verify_replay(stage, sys.argv[2], "stylesheet-widget-alignment")
    verify_replay(stage, sys.argv[2], "stylesheet-chrome-alignment")
    verify_replay(stage, sys.argv[2], "tab-strip")
    verify_replay(stage, sys.argv[2], "tab-track")
    verify_replay(stage, sys.argv[2], "loading-covers")
    verify_replay(stage, sys.argv[2], "collapsible-symbols")
    verify_replay(stage, sys.argv[2], "styled-labels")
    verify_replay(stage, sys.argv[2], "styled-choices")
    verify_replay(stage, sys.argv[2], "switcher-empty")
    verify_replay(stage, sys.argv[2], "stylesheet-chrome-sizing")
    verify_replay(stage, sys.argv[2], "session-subtitle")
    verify_replay(stage, sys.argv[2], "application-output")
    verify_replay(stage, sys.argv[2], "output-subscriptions")
    verify_python_capture()
    verify_replay(stage, sys.argv[2], "timer-control")
    verify_replay(stage, sys.argv[2], "timer-missed-ticks")
    verify_replay(stage, sys.argv[2], "timer-diagnostics")
    verify_replay(stage, sys.argv[2], "timer-continue")
    verify_replay(stage, sys.argv[2], "worker-groups")
    verify_replay(stage, sys.argv[2], "worker-progress")
    verify_replay(stage, sys.argv[2], "worker-states")
    verify_replay(stage, sys.argv[2], "data-table")
    verify_replay(stage, sys.argv[2], "data-table-cursor-navigation")
    verify_replay(stage, sys.argv[2], "data-table-cell-geometry")
    verify_replay(stage, sys.argv[2], "data-table-hover")
    verify_replay(stage, sys.argv[2], "data-table-cursor-style")
    verify_replay(stage, sys.argv[2], "data-table-cursor-movement")
    verify_replay(stage, sys.argv[2], "data-table-click-activation")
    verify_replay(stage, sys.argv[2], "data-table-animated-reveal")
    verify_replay(stage, sys.argv[2], "data-table-labels")
    verify_replay(stage, sys.argv[2], "data-table-styles")
    verify_replay(stage, sys.argv[2], "data-table-text-attributes")
    verify_replay(stage, sys.argv[2], "data-table-heights")
    verify_replay(stage, sys.argv[2], "data-table-header-and-stripes")
    verify_replay(stage, sys.argv[2], "data-table-sort")
    verify_replay(stage, sys.argv[2], "field-validation")
    verify_replay(stage, sys.argv[2], "input-template")
    verify_replay(stage, sys.argv[2], "template-placeholders")
    verify_replay(stage, sys.argv[2], "input-template-groups")
    verify_replay(stage, sys.argv[2], "field-validation-events")
    verify_replay(stage, sys.argv[2], "field-patterns")
    verify_replay(stage, sys.argv[2], "host-field-validation")
    verify_replay(stage, sys.argv[2], "field-completion")
    verify_replay(stage, sys.argv[2], "field-completion-lifecycle")
    verify_replay(stage, sys.argv[2], "field-restrictions")
    verify_replay(stage, sys.argv[2], "field-suggestion-menu")
    verify_replay(stage, sys.argv[2], "input-composition")
    verify_replay(stage, sys.argv[2], "input-preedit")
    verify_replay(stage, sys.argv[2], "log-operations")
    verify_replay(stage, sys.argv[2], "log-wrap")
    verify_replay(stage, sys.argv[2], "log-line-limit")
    verify_replay(stage, sys.argv[2], "log-text-format")
    verify_replay(stage, sys.argv[2], "log-attributes")
    verify_replay(stage, sys.argv[2], "log-repr-highlight")
    verify_replay(stage, sys.argv[2], "log-highlight-rules")
    verify_replay(stage, sys.argv[2], "log-renderable")
    verify_replay(stage, sys.argv[2], "log-write-scroll")
    verify_replay(stage, sys.argv[2], "log-width-options")
    verify_replay(stage, sys.argv[2], "log-deferred-writes")
    verify_replay(stage, sys.argv[2], "log-animated-scroll")
    verify_replay(stage, sys.argv[2], "component-queries")
    verify_replay(stage, sys.argv[2], "click-chains")
    verify_replay(stage, sys.argv[2], "tooltip-lifecycle")
    verify_replay(stage, sys.argv[2], "tooltip-placement")
    verify_replay(stage, sys.argv[2], "clipboard-bell")
    verify_replay(stage, sys.argv[2], "feature-capabilities")
    verify_replay(stage, sys.argv[2], "choice-mode-names")
    verify_replay(stage, sys.argv[2], "unknown-fields")
    verify_replay(stage, sys.argv[2], "text-corpus")
    verify_replay(stage, sys.argv[2], "text-editing")
    verify_replay(stage, sys.argv[2], "bidi-text")
    verify_replay(stage, sys.argv[2], "line-breaks")
    verify_replay(stage, sys.argv[2], "command-fuzzy")
    verify_replay(stage, sys.argv[2], "stylesheet-breakpoints")
    verify_replay(stage, sys.argv[2], "widget-part-styles")
    verify_replay(stage, sys.argv[2], "static-markdown-parts")
    verify_replay(stage, sys.argv[2], "lexical-syntax-theme")
    verify_replay(stage, sys.argv[2], "themeable-cursors")
    verify_replay(stage, sys.argv[2], "snapshot-text")
    verify_replay(stage, sys.argv[2], "event-loop")
    verify_replay(stage, sys.argv[2], "theme-fallback-tokens")
    verify_replay(stage, sys.argv[2], "contrast-themes")
    verify_replay(stage, sys.argv[2], "devtools", volatile={"render_us"})
    verify_terminal(stage, enhanced=True)
    verify_terminal(stage, enhanced=False)
    print("Live workspace: enhanced and fallback input, command palette, and mode restoration verified")
