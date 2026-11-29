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


def verify_replay(stage, lua, fixture="workspace", options=None, arguments=()):
    source = Path(__file__).parent / "fixtures" / f"{fixture}.ndjson"
    steps = [json.loads(line) for line in source.read_text().splitlines()]
    workload = "".join(json.dumps(step["request"], ensure_ascii=False) + "\n" for step in steps)
    consumers = dashboard_consumers(stage, lua)
    reference = None
    for name, command in consumers.items():
        if options is not None:
            command = [*command, json.dumps(options)]
        result = subprocess.run([*command, *arguments], input=workload, cwd=stage, timeout=15,
                                capture_output=True, text=True)
        assert result.returncode == 0, (name, result.stderr)
        replies = [json.loads(line) for line in result.stdout.splitlines()]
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
        if reference is None:
            reference = replies
        else:
            assert replies == reference, (name, "replies differ from native Rust")
        print(f"{name}: all {len(steps)} {fixture} replies match")

    from termite_tui import (
        CAP_FOCUS_EVENTS, CAP_HELP_PANELS, CAP_MESSAGE_ROUTING,
        CAP_POINTER_BOUNDARIES, CAP_REACTIVE_STATE, CAP_SCREEN_MODES,
        CAP_SCROLLBARS, CAP_SCROLLBAR_INTERACTION, CAP_SCROLLBAR_STYLESHEET, CAP_SCROLL_REGIONS,
        CAP_THEME_PALETTES, CAP_BORDER_CAPTIONS, CAP_POINTER_SHAPES, CAP_FORCE_SCROLL,
        CAP_SESSION_SUBTITLE, CAP_TERMINAL_SUSPENSION, CAP_OUTPUT_ROUTING,
        CAP_TIMER_CONTROL, CAP_WORKER_GROUPS, CAP_WORKER_PROGRESS, CAP_TABLE_LABELS,
        CAP_STYLED_TABLE_CELLS, CAP_TABLE_ROW_HEIGHTS, CAP_TABLE_ROW_STYLES,
        CAP_TABLE_SORT_AND_WIDTHS, CAP_FIELD_VALIDATORS, CAP_INPUT_TEMPLATES,
        CAP_VALIDATION_EVENTS, CAP_PATTERN_VALIDATORS, CAP_HOST_VALIDATORS,
        CAP_LOG_OPERATIONS, CAP_LOG_WRAP, CAP_LOG_LINE_LIMIT, CAP_LOG_TEXT_FORMAT,
        CAP_LOG_REPR_HIGHLIGHT, CAP_LOG_HIGHLIGHT_RULES, CAP_LOG_RENDERABLE,
        CAP_LOG_WRITE_SCROLL, CAP_LOG_WIDTH_OPTIONS, CAP_LOG_DEFERRED_WRITES,
        CAP_LOG_ANIMATED_SCROLL, CAP_COMPONENT_QUERIES, CAP_TIMER_MISSED_TICKS,
        CAP_TIMER_DIAGNOSTICS, CAP_WORKER_STATES, CAP_REACTIVE_REFRESH,
        CAP_TABLE_CELL_GEOMETRY, CAP_TABLE_CURSOR_STYLE, CAP_TABLE_CURSOR_MOVEMENT,
        CAP_TABLE_CLICK_ACTIVATION, CAP_TABLE_ANIMATED_REVEAL, CAP_ATTRIBUTED_SNAPSHOT,
        CAP_ATTRIBUTED_TEXT, CAP_TAB_STRIP, CAP_CALENDAR_EVENTS, _load,
        CAP_CALENDAR_PRESENTATION, CAP_LINE_GAUGE, CAP_SPARKLINE_PRESENTATION, CAP_FOOTER_ACTIONS,
    )

    api = _load()
    capabilities = api.termite_capabilities()
    assert api.termite_abi_version() >> 16 == 1
    assert api.termite_abi_version() & 0xFFFF >= 71
    assert capabilities & 0b11 == 0b11
    assert capabilities & CAP_POINTER_BOUNDARIES
    assert capabilities & CAP_FOCUS_EVENTS
    assert capabilities & CAP_SCREEN_MODES
    assert capabilities & CAP_HELP_PANELS
    assert capabilities & CAP_MESSAGE_ROUTING
    assert capabilities & CAP_REACTIVE_STATE
    assert capabilities & CAP_SCROLL_REGIONS
    assert capabilities & CAP_SCROLLBARS
    assert capabilities & CAP_SCROLLBAR_INTERACTION
    assert capabilities & CAP_SCROLLBAR_STYLESHEET
    assert capabilities & CAP_THEME_PALETTES
    assert capabilities & CAP_BORDER_CAPTIONS
    assert capabilities & CAP_POINTER_SHAPES
    assert capabilities & CAP_FORCE_SCROLL
    assert capabilities & CAP_SESSION_SUBTITLE
    assert capabilities & CAP_TERMINAL_SUSPENSION
    assert capabilities & CAP_OUTPUT_ROUTING
    assert capabilities & CAP_TIMER_CONTROL
    assert capabilities & CAP_WORKER_GROUPS
    assert capabilities & CAP_WORKER_PROGRESS
    assert capabilities & CAP_TABLE_LABELS
    assert capabilities & CAP_STYLED_TABLE_CELLS
    assert capabilities & CAP_TABLE_ROW_HEIGHTS
    assert capabilities & CAP_TABLE_ROW_STYLES
    assert capabilities & CAP_TABLE_SORT_AND_WIDTHS
    assert capabilities & CAP_FIELD_VALIDATORS
    assert capabilities & CAP_INPUT_TEMPLATES
    assert capabilities & CAP_VALIDATION_EVENTS
    assert capabilities & CAP_PATTERN_VALIDATORS
    assert capabilities & CAP_HOST_VALIDATORS
    assert capabilities & CAP_LOG_OPERATIONS
    assert capabilities & CAP_LOG_WRAP
    assert capabilities & CAP_LOG_LINE_LIMIT
    assert capabilities & CAP_LOG_TEXT_FORMAT
    assert capabilities & CAP_LOG_REPR_HIGHLIGHT
    assert capabilities & CAP_LOG_HIGHLIGHT_RULES
    assert capabilities & CAP_LOG_RENDERABLE
    assert capabilities & CAP_LOG_WRITE_SCROLL
    assert capabilities & CAP_LOG_WIDTH_OPTIONS
    assert capabilities & CAP_LOG_DEFERRED_WRITES
    assert capabilities & CAP_LOG_ANIMATED_SCROLL
    assert capabilities & CAP_COMPONENT_QUERIES
    assert capabilities & CAP_TIMER_MISSED_TICKS
    assert capabilities & CAP_TIMER_DIAGNOSTICS
    assert capabilities & CAP_WORKER_STATES
    assert capabilities & CAP_REACTIVE_REFRESH
    assert capabilities & CAP_TABLE_CELL_GEOMETRY
    assert capabilities & CAP_TABLE_CURSOR_STYLE
    assert capabilities & CAP_TABLE_CURSOR_MOVEMENT
    assert capabilities & CAP_TABLE_CLICK_ACTIVATION
    assert capabilities & CAP_TABLE_ANIMATED_REVEAL
    assert capabilities & CAP_ATTRIBUTED_SNAPSHOT
    assert capabilities & CAP_ATTRIBUTED_TEXT
    assert capabilities & CAP_TAB_STRIP
    assert capabilities & CAP_CALENDAR_EVENTS
    assert capabilities & CAP_CALENDAR_PRESENTATION
    assert capabilities & CAP_LINE_GAUGE
    assert capabilities & CAP_SPARKLINE_PRESENTATION
    assert capabilities & CAP_FOOTER_ACTIONS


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
            os.write(master, b"\x1b[120;1:1u\x1b[120;1:2u\x1b[120;1:3u")
            report_contains(b"Character('x'), phase: Press")
            report_contains(b"Character('x'), phase: Repeat")
            report_contains(b"Character('x'), phase: Release")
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
    verify_replay(stage, sys.argv[2], "screen-modes")
    verify_replay(stage, sys.argv[2], "help-panels")
    verify_replay(stage, sys.argv[2], "messages")
    verify_replay(stage, sys.argv[2], "reactive-state")
    verify_replay(stage, sys.argv[2], "reactive-refresh")
    verify_replay(stage, sys.argv[2], "scroll-regions")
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
    verify_replay(stage, sys.argv[2], "select-dismissal")
    verify_replay(stage, sys.argv[2], "choice-viewport")
    verify_replay(stage, sys.argv[2], "calendar-events")
    verify_replay(stage, sys.argv[2], "calendar-presentation")
    verify_replay(stage, sys.argv[2], "chart-and-gauge")
    verify_replay(stage, sys.argv[2], "drawing-markers")
    verify_replay(stage, sys.argv[2], "sparkline-presentation")
    verify_replay(stage, sys.argv[2], "footer-actions")
    verify_replay(stage, sys.argv[2], "screen-titles")
    verify_replay(stage, sys.argv[2], "footer-scroll")
    verify_replay(stage, sys.argv[2], "header-expansion")
    verify_replay(stage, sys.argv[2], "footer-animation")
    verify_replay(stage, sys.argv[2], "footer-presentation")
    verify_replay(stage, sys.argv[2], "header-action")
    verify_replay(stage, sys.argv[2], "button-pointer")
    verify_replay(stage, sys.argv[2], "footer-groups")
    verify_replay(stage, sys.argv[2], "footer-palette")
    verify_replay(stage, sys.argv[2], "stylesheet-text-flow")
    verify_replay(stage, sys.argv[2], "markdown-text-flow")
    verify_replay(stage, sys.argv[2], "markdown-attributes")
    verify_replay(stage, sys.argv[2], "editor-soft-wrap")
    verify_replay(stage, sys.argv[2], "editor-pointer-selection")
    verify_replay(stage, sys.argv[2], "stylesheet-spacing")
    verify_replay(stage, sys.argv[2], "stylesheet-placement")
    verify_replay(stage, sys.argv[2], "stylesheet-display")
    verify_replay(stage, sys.argv[2], "stylesheet-layers")
    verify_replay(stage, sys.argv[2], "stylesheet-position")
    verify_replay(stage, sys.argv[2], "stylesheet-shadows")
    verify_replay(stage, sys.argv[2], "stylesheet-overflow")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-scroll")
    verify_replay(stage, sys.argv[2], "scroll-policy")
    verify_replay(stage, sys.argv[2], "stylesheet-widget-overflow")
    verify_replay(stage, sys.argv[2], "grid-and-docking")
    verify_replay(stage, sys.argv[2], "grid-slot-sizing")
    verify_replay(stage, sys.argv[2], "grid-span-sizing")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-edges")
    verify_replay(stage, sys.argv[2], "stylesheet-grid")
    verify_replay(stage, sys.argv[2], "stylesheet-box-sizing")
    verify_replay(stage, sys.argv[2], "stylesheet-flow-sizing")
    verify_replay(stage, sys.argv[2], "stylesheet-layout-switch")
    verify_replay(stage, sys.argv[2], "stylesheet-layer-layout")
    verify_replay(stage, sys.argv[2], "stylesheet-widget-alignment")
    verify_replay(stage, sys.argv[2], "stylesheet-chrome-alignment")
    verify_replay(stage, sys.argv[2], "tab-strip")
    verify_replay(stage, sys.argv[2], "stylesheet-chrome-sizing")
    verify_replay(stage, sys.argv[2], "session-subtitle")
    verify_replay(stage, sys.argv[2], "application-output")
    verify_replay(stage, sys.argv[2], "timer-control")
    verify_replay(stage, sys.argv[2], "timer-missed-ticks")
    verify_replay(stage, sys.argv[2], "timer-diagnostics")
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
    verify_replay(stage, sys.argv[2], "field-validation-events")
    verify_replay(stage, sys.argv[2], "field-patterns")
    verify_replay(stage, sys.argv[2], "host-field-validation")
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
    verify_terminal(stage, enhanced=True)
    verify_terminal(stage, enhanced=False)
    print("Live workspace: enhanced and fallback input, command palette, and mode restoration verified")
