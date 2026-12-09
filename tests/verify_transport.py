"""Verify options through the staged bindings and exercise live viewports in a PTY."""

import datetime
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import termios
import time

from verify_foundation import wait_for
from verify_workspace import dashboard_consumers, verify_replay


def verify_link_output(request, wait, output, backend):
    target = {"link": "https://example.invalid/termite"}
    root = {"kind": "rich_text", "key": 1, "spans": [
        {"text": "A", "target": target, "attributes": {"italic": True, "underline": "single"}},
        {"text": "界", "target": target, "style": {"foreground": 2, "bold": True}, "attributes": {
            "reverse": True, "dim": True, "overline": True,
            "underline": "double", "underline_color": 2,
        }},
    ]}
    request({"op": "submit", "root": root}, b'"lifecycle"')
    open_link = b"\x1b]8;;https://example.invalid/termite\x1b\\"
    close_link = b"\x1b]8;;\x1b\\"

    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert open_link not in output
    paint = output.split("界".encode(), 1)[0]
    assert any(color in paint for color in (b"\x1b[96m", b"\x1b[38;5;14m")), paint
    request({"op": "set_hyperlinks", "enabled": True}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    first, second = [match.start() for match in re.finditer(re.escape(open_link), output)]
    first_style = output[:first].rsplit(b"\x1b[0m", 1)[-1]
    second_style = output[first:second].rsplit(b"\x1b[0m", 1)[-1]
    assert b"\x1b[3m" in first_style and b"\x1b[4m" in first_style
    assert b"\x1b[7m" in second_style and b"\x1b[3m" not in second_style
    assert b"\x1b[1m" in second_style
    assert b"\x1b[38;5;14m" in second_style
    if backend == "termwiz":
        assert b"\x1b[21m" in second_style, second_style
        assert all(sequence not in second_style for sequence in
                   (b"\x1b[2m", b"\x1b[4:2m", b"\x1b[53m", b"\x1b[58;")), second_style
    else:
        assert all(sequence in second_style for sequence in
                   (b"\x1b[2m", b"\x1b[4:2m", b"\x1b[53m", b"\x1b[58;5;14m")), second_style
    assert output[first:].startswith(open_link + b"A" + close_link)
    assert output[second:].startswith(open_link + "界".encode() + close_link)

    request({"op": "show_overlay", "id": 90, "overlay": "tooltip",
             "bounds": {"x": 1, "y": 0, "width": 2, "height": 1},
             "text": "OK", "style": {}}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    painted = output.split(b'"snapshot"', 1)[0]
    assert painted.count(open_link) == 1 and open_link + b"A" + close_link in painted
    assert "界".encode() not in painted and b"O" in painted and b"K" in painted
    request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":"K"')
    wait(b'}\n')
    assert b'"link":"https://example.invalid/termite"' in output
    request({"op": "dismiss_overlay", "id": 90}, b'"removed":true')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')

    request({"op": "set_hyperlinks", "enabled": False}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert open_link not in output
    assert b"\x1b[3m" in output and b"\x1b[7m" in output
    if backend == "termwiz":
        assert b"\x1b[21m" in output and b"\x1b[58;" not in output and b"\x1b[53m" not in output


def verify_text_effects(request, wait, output, backend):
    root = {"kind": "rich_text", "key": 1, "spans": [
        {"text": "MASK", "style": {"bold": True}, "attributes": {
            "dim": True, "overline": True, "underline": "double", "underline_color": 2,
            "blink": "slow", "hidden": True,
        }},
        {"text": "FAST", "attributes": {"blink": "rapid"}},
        {"text": "TEXT"},
    ]}
    request({"op": "submit", "root": root}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')

    first, rest = bytes(output).split(b"MASK", 1)
    second, rest = rest.split(b"FAST", 1)
    third, _ = rest.split(b"TEXT", 1)

    def effects(run):
        return {part or b"0" for sequence in re.findall(rb"\x1b\[([0-9;:]*)m", run)
                if not sequence.startswith((b"38;", b"48;", b"58;"))
                for part in sequence.split(b";")}

    active = effects(first)
    assert {b"1", b"5", b"8"} <= active, (backend, first)
    if backend == "termwiz":
        assert b"21" in active and b"2" not in active and b"53" not in active, (backend, first)
        assert b"\x1b[58;" not in first, first
    else:
        assert {b"2", b"4:2", b"53"} <= active, (backend, first)
        assert b"\x1b[58;5;14m" in first, first
    assert {b"0", b"6"} <= effects(second), (backend, second)
    cleared = effects(third)
    assert b"0" in cleared and not cleared.intersection(
        {b"1", b"2", b"5", b"6", b"8", b"21", b"4:2", b"53"}
    ), (backend, third)
    request({"op": "inspect_cell", "column": 0, "row": 0, "attributes": True}, b'"underline_color":2')
    assert b'"hidden":true' in output and b'"dim":true' in output, (backend, output)

    # Reduced motion keeps SGR slow and rapid blink out of the terminal, in
    # every backend and viewport, while the text and the frame's attribute stay.
    request({"op": "reduced_motion", "enabled": True}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    still = bytes(output)
    assert b"MASK" in still and b"FAST" in still, (backend, still)
    assert not effects(still).intersection({b"5", b"6"}), (backend, still)
    # Other attributes, such as MASK's bold and hidden, are still written.
    assert {b"1", b"8"} <= effects(still), (backend, still)
    request({"op": "inspect_cell", "column": 4, "row": 0, "attributes": True}, b'"blink":"rapid"')
    request({"op": "reduced_motion", "enabled": False}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert {b"5", b"6"} <= effects(bytes(output)), (backend, bytes(output))


def verify_live_tooltip(master, send, request, wait, output):
    """Show an automatic tooltip from a real pointer report and clear it on terminal blur."""
    request({"op": "submit", "root": {"kind": "column", "key": 2, "children": [
        {"kind": "label", "key": 5, "text": "Hover", "tooltip": "Live hint"},
    ]}}, b'"lifecycle"')
    request({"op": "tooltip_options", "delay_ms": 150}, b'"delay_ms":150')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # Requests and terminal reports share the PTY, so report only while the poll waits.
    send({"op": "poll_interaction", "timeout_ms": 3000})
    time.sleep(0.2)
    os.write(master, b"\x1b[<35;2;1M")
    wait(b'"target":5')
    request({"op": "tooltip"}, b'"source":5')
    time.sleep(0.3)
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert b"Live" in output and b"hint" in output, output
    request({"op": "tooltip"}, b'"visible":true')
    wait(b'}\n')
    assert b'"bounds":{"height":1,"width":11,"x":1,"y":1}' in output, output
    request({"op": "inspect_cell", "column": 2, "row": 1}, b'"symbol":"L"')
    wait(b'}\n')
    assert b'"owner":2' in output, output
    send({"op": "poll_interaction", "timeout_ms": 3000})
    time.sleep(0.2)
    os.write(master, b"\x1b[O")
    wait(b'"terminal_focus"')
    request({"op": "tooltip"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 2, "row": 1}, b'"symbol":" "')


def verify_live_command_fuzzy(master, send, request, wait, output):
    """Keys typed in a real terminal drive an opt-in fuzzy query whose offsets mark cells."""
    def reply(payload, marker, end=b'}\n'):
        request(payload, marker)
        wait(end)
        line = output.decode(errors="replace").strip().splitlines()[-1]
        return json.loads(re.split(r"\x1b\[[0-9;?]*[A-Za-z]", line)[-1])

    field = {"kind": "editor", "key": 81, "mode": "field"}
    request({"op": "submit", "root": {"kind": "column", "key": 80, "children": [field]}},
            b'"lifecycle"')
    request({"op": "focus", "key": 81}, b"null")
    for key in (b"q", b"t"):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, key)
        wait(b'"target":81')
        wait(b'}\n')
    text = reply({"op": "widget_state", "key": 81}, b'"value"')["value"]
    assert text == "qt", text
    request({"op": "set_command_providers", "providers": ["app", "system"]}, b"null")
    query = reply({"op": "begin_command_query", "text": text, "mode": "fuzzy"}, b'"ticket"')
    assert query["mode"] == "fuzzy", query

    def entry(id, label, action):
        return {"id": id, "label": label, "description": "", "available": True, "action": action}

    for provider, entries in [
        ("system", [entry("start", "Quick start", 3), entry("theme", "Theme", 4)]),
        ("app", [entry("shot", "Screenshot", 5), entry("quit", "Quit", 1),
                 entry("quiet", "Toggle quiet mode", 2)]),
    ]:
        request({"op": "publish_commands", "ticket": query["ticket"], "provider": provider,
                 "entries": entries}, b'{"accepted":true}')
    matches = reply({"op": "command_matches"}, b'"offsets"', end=b']\n')
    assert [(row["entry"]["label"], row["offsets"]) for row in matches] == [
        ("Quit", [0, 3]), ("Toggle quiet mode", [7, 11]), ("Quick start", [0, 7]),
    ], matches
    # Paint each ranked label with its matched characters in bold.
    rows = [{"kind": "rich_text", "key": 90 + index, "spans": [
        {"text": character, "style": {"bold": offset in row["offsets"]}}
        for offset, character in enumerate(row["entry"]["label"])
    ]} for index, row in enumerate(matches)]
    request({"op": "submit", "root": {"kind": "column", "key": 80, "children": [field, *rows]}},
            b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    for column, row, symbol, bold in [(0, 1, "Q", True), (1, 1, "u", False), (3, 1, "t", True),
                                      (7, 2, "q", True), (11, 2, "t", True), (0, 2, "T", False),
                                      (0, 3, "Q", True), (7, 3, "t", True)]:
        cell = reply({"op": "inspect_cell", "column": column, "row": row}, b'"symbol"')
        assert (cell["symbol"], cell["bold"]) == (symbol, bold), (column, row, cell)
    request({"op": "invoke_command", "provider": "app", "id": "quit"}, b'{"action":1,"kind":"action"}')
    request({"op": "command_matches"}, b"[]")


def verify_live_breakpoints(slave, process, request, wait):
    """Real terminal resizes switch the screen's breakpoint classes and restyle the next frame."""
    request({"op": "stylesheet", "css": "#side { width: 6; } .-narrow #side { display: none; }"},
            b"null")
    request({"op": "submit", "root": {"kind": "row", "key": 70, "children": [
        {"kind": "label", "key": 71, "id": "side", "text": "Side"},
        {"kind": "label", "key": 72, "text": "Main"},
    ]}}, b'"lifecycle"')
    request({"op": "set_breakpoints", "horizontal": [[0, "-narrow"], [24, "-wide"]],
             "vertical": [[0, "-short"], [8, "-tall"]]}, b'{"classes":["-wide","-tall"]}')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The terminal writes only changed cells, so inspect the committed frame.
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"S"')
    wait(b'}\n')

    def resize(columns, classes, symbol):
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, columns, 0, 0))
        os.kill(process.pid, signal.SIGWINCH)
        request({"op": "poll_interaction", "timeout_ms": 1500}, b'"resized"')
        wait(b'}\n')
        request({"op": "breakpoint_classes"}, classes)
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        request({"op": "inspect_cell", "column": 0, "row": 0}, symbol)
        wait(b'}\n')

    resize(20, b'{"classes":["-narrow","-tall"]}', b'"symbol":"M"')
    resize(26, b'{"classes":["-wide","-tall"]}', b'"symbol":"S"')
    request({"op": "set_breakpoints"}, b'{"classes":[]}')
    request({"op": "stylesheet", "css": ""}, b"null")


def verify_live_component_notifications(master, slave, process, send, request, wait):
    """Real terminal resizes and pointer drags reach subscribed components as notifications."""
    request({"op": "stylesheet", "css": "#half { width: 50%; }"}, b"null")
    request({"op": "submit", "root": {"kind": "column", "key": 70, "children": [
        {"kind": "label", "key": 71, "id": "half", "text": "Half"},
        {"kind": "editor", "key": 72, "mode": "field", "value": "hello world"},
    ]}}, b'"lifecycle"')
    request({"op": "component_notifications", "key": 71, "enabled": True}, b"null")
    request({"op": "component_notifications", "key": 72, "enabled": True}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    for marker in [b'"key":71},"kind":"show"}',
                   b'"key":71},"kind":"resize","size":{"columns":13,"rows":1},'
                   b'"virtual_size":{"columns":13,"rows":1}}',
                   b'"key":72},"kind":"show"}',
                   b'"key":72},"kind":"resize","size":{"columns":26,"rows":1}']:
        request({"op": "poll_component_notification"}, marker)
    request({"op": "poll_component_notification"}, b"null")

    def resize(columns, half):
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, columns, 0, 0))
        os.kill(process.pid, signal.SIGWINCH)
        request({"op": "poll_interaction", "timeout_ms": 1500}, b'"resized"')
        wait(b'}\n')
        request({"op": "poll_component_notification"},
                f'"key":71}},"kind":"resize","size":{{"columns":{half},"rows":1}}'.encode())
        request({"op": "poll_component_notification"},
                f'"key":72}},"kind":"resize","size":{{"columns":{columns},"rows":1}}'.encode())
        request({"op": "poll_component_notification"}, b"null")

    resize(20, 10)
    resize(26, 13)
    # A live press on the field captures the pointer for its drag, and the release ends it.
    for report in (b"\x1b[<0;3;2M", b"\x1b[<32;6;2M"):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, report)
        wait(b'"target":72')
        wait(b'}\n')
    request({"op": "poll_component_notification"}, b'"key":72},"kind":"capture"}')
    request({"op": "poll_component_notification"}, b"null")
    send({"op": "poll_interaction", "timeout_ms": 1500})
    time.sleep(0.05)
    os.write(master, b"\x1b[<0;6;2m")
    wait(b'"target":72')
    wait(b'}\n')
    request({"op": "poll_component_notification"}, b'"key":72},"kind":"release"}')
    request({"op": "poll_component_notification"}, b"null")
    request({"op": "stylesheet", "css": ""}, b"null")


def verify_live_system_commands(master, send, request, wait, output):
    """A real Ctrl+C shows the quit hint, and the Keys command docks the help panel."""
    # An earlier check registers an application provider named "system", which
    # the built-in provider reserves while it is enabled.
    request({"op": "set_command_providers", "providers": []}, b"null")
    request({"op": "submit", "root": {"kind": "column", "key": 80, "children": [
        {"kind": "button", "key": 81, "text": "Edit", "action": 81, "help": "Edit guide"},
    ]}}, b'"lifecycle"')
    request({"op": "bind_key", "scope": "screen", "binding": {
        "shortcut": {"key": {"character": "q"}, "modifiers": {"control": True}},
        "action": 90, "label": "Quit"}}, b"null")
    request({"op": "set_system_commands", "provider": True, "quit_action": 90}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The raw terminal delivers Ctrl+C as a key, so the session stays open.
    send({"op": "poll_interaction", "timeout_ms": 1500})
    time.sleep(0.05)
    os.write(master, b"\x03")
    wait(b'"outcome":{"kind":"updated"},"target":81')
    request({"op": "notifications"}, b'"title":"Do you want to quit?"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 15, "row": 4}, b'"symbol":"C"')
    wait(b'}\n')
    assert b'"bold":true' in output, output
    request({"op": "clear_notifications"}, b'{"cleared":1}')
    request({"op": "begin_command_query", "text": "keys"}, b'"ticket"')
    request({"op": "invoke_command", "provider": "system", "id": "keys"}, b'"help_panel":true')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 7}, "\u258f".encode())
    request({"op": "inspect_cell", "column": 2, "row": 1}, b'"symbol":"C"')
    request({"op": "set_help_panel", "shown": False}, b"null")
    request({"op": "set_system_commands"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 7}, b'"symbol":" "')


def verify_terminal_effects(request, wait, output, snapshot_bytes):
    """Clipboard export and bell write their exact commands without repainting the frame."""
    import base64

    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    before = snapshot_bytes()
    request({"op": "transport_capabilities"}, b'"clipboard_export":false')
    assert b'"bell":true' in output, output
    text = "Grüße 界\n\x07"
    request({"op": "copy_to_clipboard", "text": text}, b'"reason":"disabled"')
    assert b"\x1b]52;" not in output, output
    request({"op": "set_clipboard_export", "enabled": True}, b"null")
    request({"op": "transport_capabilities"}, b'"clipboard_export":true')
    request({"op": "copy_to_clipboard", "text": text}, b'{"effect":"emitted"}')
    command = b"\x1b]52;c;" + base64.b64encode(text.encode()) + b"\x1b\\"
    assert output.count(b"\x1b]52;") == 1 and output.startswith(command), output
    request({"op": "clipboard"}, json.dumps(text, ensure_ascii=False).encode())
    request({"op": "bell"}, b'{"effect":"emitted"}')
    assert output.startswith(b"\x07") and output.count(b"\x07") == 1, output
    request({"op": "copy_to_clipboard", "text": ""}, b'{"effect":"emitted"}')
    assert output.startswith(b"\x1b]52;c;\x1b\\") and output.count(b"\x1b]52;") == 1, output
    request({"op": "clipboard"}, b'""')
    request({"op": "set_clipboard_export", "enabled": False}, b"null")
    request({"op": "copy_to_clipboard", "text": "local"}, b'"reason":"disabled"')
    assert b"\x1b]52;" not in output, output
    request({"op": "clipboard"}, b'"local"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert snapshot_bytes() == before
    request({"op": "set_clipboard_export", "enabled": True}, b"null")


def verify_live_scroll_motion(master, send, request, wait, output):
    """Route a real pointer press against a timed scroll's sampled offset."""
    rows = [{"kind": "label", "key": 100 + row, "text": f"M{row:02}"} for row in range(30)]
    request({"op": "submit", "root": {"kind": "scroll", "key": 60, "columns": 26, "rows": 30,
                                      "content": {"kind": "column", "key": 61, "children": rows}}},
            b'"lifecycle"')
    # Two rows over four seconds keep the intermediate offset for two seconds.
    request({"op": "scroll_to", "key": 60, "y": 2,
             "motion": {"timing": {"millis": 4000}, "action": 62}}, b"null")
    time.sleep(1.2)
    request({"op": "scroll_state", "key": 60}, b'"y":1')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":"1"')
    send({"op": "poll_interaction", "timeout_ms": 1500})
    time.sleep(0.05)
    os.write(master, b"\x1b[<0;2;2M")
    wait(b'"target":102')
    wait(b'}\n')
    send({"op": "poll_interaction", "timeout_ms": 1500})
    time.sleep(0.05)
    os.write(master, b"\x1b[<0;2;2m")
    wait(b'"target":102')
    wait(b'}\n')
    request({"op": "poll_runtime"}, b"null")
    request({"op": "reduced_motion", "enabled": True}, b"null")
    request({"op": "scroll_state", "key": 60}, b'"y":2')
    request({"op": "poll_runtime"}, b'"kind":"scroll_complete"')
    wait(b'}\n')
    assert b'"action":62' in output and b'"owner":60' in output, output
    request({"op": "poll_runtime"}, b"null")
    request({"op": "reduced_motion", "enabled": False}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":"2"')


def verify_live_loading(master, send, request, wait, output):
    """A loading cover animates while a poll waits idle and blocks real input to its subtree."""
    fixture = Path(__file__).parent / "fixtures" / "loading-covers.ndjson"
    scene = next(step["request"] for step in map(json.loads, fixture.read_text().splitlines())
                 if step["request"]["op"] == "submit")
    request({"op": "reduced_motion", "enabled": False}, b"null")
    request({"op": "stylesheet", "css": "#box { height: 4; }"}, b"null")
    request(scene, b'"lifecycle"')
    request({"op": "focus", "key": 4}, b"null")
    request({"op": "set_loading", "key": 2, "loading": True}, b'{"changed":true}')
    request({"op": "draw"}, b'"focus":9')
    wait(b'}\n')
    # A 26-column box centers the dots in columns 8-16 of its second row.
    request({"op": "inspect_cell", "column": 8, "row": 1}, '"symbol":"●"'.encode())
    request({"op": "inspect_cell", "column": 25, "row": 0}, b'"owner":null')
    # No input arrives, yet the dots repaint on the realtime clock.
    send({"op": "poll_interaction", "timeout_ms": 700})
    wait(b"null")
    assert "●".encode() in output, bytes(output)
    # A real click on the cover reaches nothing; Tab and Enter stay outside.
    for sequence, marker in [(b"\x1b[<0;2;1M", b'"target":null'), (b"\x1b[<0;2;1m", b'"target":null'),
                             (b"\t", b'"target":9'), (b"\r", b'"action":2')]:
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(marker)
        wait(b'}\n')
    # Reduced motion commits a static label and idle polls stop repainting.
    request({"op": "reduced_motion", "enabled": True}, b"null")
    request({"op": "draw"}, b'"focus":9')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 8, "row": 1}, b'"symbol":"L"')
    send({"op": "poll_interaction", "timeout_ms": 600})
    wait(b"null")
    assert "●".encode() not in output and b"Loading" not in output, bytes(output)
    request({"op": "reduced_motion", "enabled": False}, b"null")
    # Clearing the cover reveals the retained content.
    request({"op": "set_loading", "key": 2, "loading": False}, b'{"changed":true}')
    request({"op": "draw"}, b'"focus":9')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"I"')
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"owner":4')


def verify_live_structured_list(master, send, request, wait, output):
    """Drive a list with multi-row items from real key, click and wheel reports."""
    def call(payload, marker):
        # Read the whole reply so its tail cannot satisfy a later wait.
        request(payload, marker)
        wait(b"\n")

    call({"op": "submit", "root": {"kind": "column", "key": 70, "children": [
        {"kind": "choice", "key": 71, "control": "list", "rows": 4, "items": [
            {"key": 1, "children": [{"kind": "label", "key": 72, "text": "Alpha"},
                                    {"kind": "label", "key": 73, "text": "Detail"}]},
            {"key": 2, "disabled": True, "label": "Off"},
            {"key": 3, "children": [{"kind": "label", "key": 74, "text": "Gamma"},
                                    {"kind": "button", "key": 75, "text": "Go", "action": 76}]},
            {"key": 4, "label": "Delta"},
        ]},
        {"kind": "label", "key": 77, "text": "Below"},
    ]}}, b'"lifecycle"')
    # Earlier live checks may leave widget outcomes queued; drain them first.
    for _ in range(32):
        call({"op": "poll_widget"}, b"\n")
        if b"null" in output:
            break
    call({"op": "draw"}, b'"snapshot"')
    assert b'"focus":71' in output, output

    def report(sequence, marker):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(marker)
        wait(b"\n")

    # Down skips the disabled item and reveals the two-row cursor item.
    report(b"\x1b[B", b'"target":71')
    call({"op": "poll_widget"}, b'"kind":"cursor"')
    assert b'"item":3' in output, output
    call({"op": "draw"}, b'"snapshot"')
    call({"op": "inspect_cell", "column": 0, "row": 2}, b'"symbol":"G"')
    assert b'"background":260' in output, output
    report(b"\r", b'"target":71')
    call({"op": "poll_widget"}, b'"kind":"activated"')
    assert b'"item":3' in output, output
    # The descendant button handles its own click without activating its item.
    report(b"\x1b[<0;1;4M", b'"target":75')
    report(b"\x1b[<0;1;4m", b'"action":76')
    call({"op": "poll_widget"}, b"null")
    # A click on the detail row of the first item activates that item.
    report(b"\x1b[<0;2;1M", b'"target":73')
    # Activation reveals the whole item, so the release lands on its first row.
    report(b"\x1b[<0;2;1m", b'"target":72')
    call({"op": "poll_widget"}, b'"kind":"activated"')
    assert b'"item":1' in output, output
    call({"op": "draw"}, b'"snapshot"')
    assert b'"focus":71' in output, output
    # The wheel pans to the end of the measured extent; the second report
    # lands on the descendant button, which leaves the wheel to the list.
    for offset, sequence, target in ((1, b"\x1b[<65;2;2M", b'"target":73'),
                                     (2, b"\x1b[<65;2;4M", b'"target":75')):
        report(sequence, target)
        call({"op": "poll_widget"}, b'"kind":"scrolled"')
        assert f'"y":{offset}'.encode() in output, output
    call({"op": "draw"}, b'"snapshot"')
    call({"op": "inspect_cell", "column": 0, "row": 3}, b'"symbol":"D"')
    call({"op": "inspect_cell", "column": 0, "row": 4}, b'"symbol":"B"')

    # A disabled item disables its descendants, and focusing a descendant
    # scrolls the list to show it.
    call({"op": "submit", "root": {"kind": "column", "key": 80, "children": [
        {"kind": "choice", "key": 81, "control": "list", "rows": 3, "items": [
            {"key": 1, "label": "One"},
            {"key": 2, "disabled": True, "children": [
                {"kind": "label", "key": 82, "text": "Off"},
                {"kind": "button", "key": 83, "text": "Dead", "action": 84}]},
            {"key": 3, "children": [
                {"kind": "label", "key": 85, "text": "Three"},
                {"kind": "button", "key": 86, "text": "Go", "action": 87}]},
        ]},
        {"kind": "label", "key": 88, "text": "Below"},
    ]}}, b'"lifecycle"')
    call({"op": "draw"}, b'"snapshot"')
    assert b'"focus":81' in output, output
    report(b"\x1b[<0;2;3M", b'"target":81')
    report(b"\x1b[<0;2;3m", b'"target":81')
    call({"op": "poll_widget"}, b"null")
    report(b"\t", b'"target":81')
    call({"op": "draw"}, b'"snapshot"')
    assert b'"focus":86' in output, output
    call({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"D"')
    call({"op": "inspect_cell", "column": 0, "row": 2}, b'"symbol":"G"')
    report(b"\r", b'"action":87')


def color_policy_scene():
    fixture = Path(__file__).parent / "fixtures" / "color-policy.ndjson"
    requests = [step["request"] for step in map(json.loads, fixture.read_text().splitlines())]
    return (next(item for item in requests if item["op"] == "submit"),
            next(item for item in requests if item["op"] == "stylesheet"))


def verify_color_policy_environment(command, stage):
    """Sample an opt-in NO_COLOR value in a live Crossterm terminal."""
    scene, stylesheet = color_policy_scene()
    gray = f'"foreground":{0x011b1b1b},'.encode()
    for value in ("", "1"):
        master, slave = pty.openpty()
        process = None
        try:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 26, 0, 0))
            options = {"version": 1, "options": {"backend": "crossterm",
                                                 "viewport": {"kind": "fullscreen"}}}
            environment = os.environ.copy()
            environment["NO_COLOR"] = value
            process = subprocess.Popen(
                [*command, json.dumps(options)], cwd=stage, stdin=slave, stdout=slave,
                stderr=subprocess.PIPE, start_new_session=True, env=environment,
            )
            output = bytearray()
            deadline = time.monotonic() + 8

            def request(payload, marker):
                output.clear()
                os.write(master, json.dumps(payload).encode() + b"\n")
                wait_for(master, output, marker, deadline)

            wait_for(master, output, b"\x1b[?25l", deadline)
            request(scene, b'"lifecycle"')
            request(stylesheet, b"null")
            # The session ignores the environment until a policy update asks for a sample.
            request({"op": "query", "selector": ":nocolor"}, b'{"keys":[]}')
            request({"op": "draw"}, b'"focus":3')
            wait_for(master, output, b'}\n', deadline)
            request({"op": "color_policy", "palette": "rgb", "no_color": "environment"},
                    b'"no_color_preference":true')
            request({"op": "query", "selector": "#hue:nocolor"}, b'{"keys":[3]}')
            request({"op": "draw"}, b'"focus":4')
            wait_for(master, output, b'}\n', deadline)
            # Crossterm itself drops SGR colors for a nonempty NO_COLOR. The logical
            # frame still carries the projected grayscale in both cases.
            painted = b"\x1b[38;2;27;27;27m" in output and b"\x1b[48;2;182;182;182m" in output
            assert painted == (value == ""), (value, bytes(output))
            assert (b"\x1b[38;2;" in output) == (value == ""), (value, bytes(output))
            request({"op": "inspect_cell", "column": 0, "row": 0}, gray)
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"G"')
            request({"op": "color_policy", "no_color": False}, b'"nocolor":false')
            request({"op": "draw"}, b'"focus":4')
            wait_for(master, output, b'}\n', deadline)
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"foreground":257,')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"H"')
            request({"op": "suspend_terminal"}, b'{"changed":true}')
            os.write(master, b"\x04")
            assert process.wait(timeout=4) == 0, process.stderr.read()
        finally:
            if process is not None:
                if process.poll() is None:
                    process.kill()
                    process.wait()
                process.stderr.close()
            os.close(master)
            os.close(slave)


def verify_live_syntax(request, send, wait, output, master):
    """A grammar-backed editor repaints live edits, undo and query replacement."""
    request({"op": "syntax_catalog"}, b'"available"')
    wait(b'}\n')
    if b'"available":false' in output:
        return
    request({"op": "define_syntax_theme", "name": "live",
             "styles": {"string": {"foreground": 258, "italic": True}}}, b"null")
    request({"op": "define_syntax_profile", "name": "live", "grammar": "json", "theme": "live",
             "query": "(string) @string"}, b"null")
    request({"op": "submit", "root": {"kind": "editor", "mode": "document", "key": 60,
                                      "value": '["ab"]', "rows": 1,
                                      "options": {"syntax_profile": "live"}}}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    sgr = [code.split(b";") for code in re.findall(rb"\x1b\[([0-9;]*)m", output)]
    assert any(b"3" in codes for codes in sgr), output
    request({"op": "inspect_cell", "column": 2, "row": 0, "attributes": True},
            b'"italic":true')
    assert b'"foreground":258' in output and b'"symbol":"a"' in output, output
    wait(b'}\n')

    def key(sequence):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(b'"target":60')
        wait(b'}\n')

    # Home, two steps right, then a wide character inside the string.
    for sequence in (b"\x1b[H", b"\x1b[C", b"\x1b[C", "界".encode()):
        key(sequence)
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 2, "row": 0, "attributes": True},
            b'"italic":true')
    assert '"symbol":"界"'.encode() in output and b'"width":2' in output, output
    assert b'"foreground":258' in output, output
    wait(b'}\n')
    key(b"\x1a")
    request({"op": "widget_state", "key": 60}, b'"value":"[\\"ab\\"]"')
    wait(b'}\n')
    request({"op": "define_syntax_profile", "name": "live", "grammar": "json", "theme": "live",
             "query": "(array) @string"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 0, "attributes": True},
            b'"italic":true')
    assert b'"symbol":"["' in output and b'"foreground":258' in output, output
    wait(b'}\n')
    request({"op": "widget_state", "key": 60}, b'"cursor":2')
    wait(b'}\n')
    # Drain the editor's queued edit and selection events.
    for _ in range(32):
        send({"op": "poll_widget"})
        wait(b"\n")
        if output.startswith(b"null"):
            break
    else:
        raise AssertionError("editor events were not drained")


def verify_live_header_clock(request, send, wait, output):
    """A live header clock shows host local time and repaints while a poll waits idle."""
    request({"op": "submit", "root": {"kind": "header", "key": 60, "clock": {"format": "%H:%M:%S"}}},
            b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "wall_time"}, b'"zone"')
    wait(b'}\n')
    sampled = time.time()
    reply = re.search(rb'\{"time":"([^"]+)","zone":"([^"]*)"\}', output)
    assert reply, output
    wall = datetime.datetime.fromisoformat(reply.group(1).decode())
    local = time.localtime(sampled)
    assert abs(wall.timestamp() - sampled) < 3, (wall, sampled)
    assert wall.utcoffset().total_seconds() == local.tm_gmtoff, (wall, local)
    assert reply.group(2).decode() == local.tm_zone, (reply.group(2), local.tm_zone)
    # A 26-column header reserves columns 16-25 and centers the time in 17-24.
    symbols = []
    for column in range(17, 25):
        request({"op": "inspect_cell", "column": column, "row": 0}, b'"symbol"')
        wait(b'}\n')
        symbols.append(re.search(rb'"symbol":"([^"]*)"', output).group(1).decode())
    assert re.fullmatch(r"\d\d:\d\d:\d\d", "".join(symbols)), symbols
    request({"op": "inspect_cell", "column": 20, "row": 0}, b'"owner":60')
    # No input arrives, yet each passing second rewrites changed clock cells.
    send({"op": "poll_interaction", "timeout_ms": 1500})
    wait(b"null")
    columns = {int(column) for column in re.findall(rb"\x1b\[1;(\d+)H", output)}
    assert columns & set(range(18, 26)), bytes(output)


def verify_live_progress_bar(request, send, wait, output):
    """A live progress bar paints gradient cells and counts its ETA down while idle."""
    request({"op": "submit", "root": {"kind": "progress_bar", "key": 61, "progress": 6, "total": 8,
                                      "gradient": [33488896, 16777471],
                                      "track": {"style": {"foreground": 259}}}}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # 26 columns leave a 12-cell track: nine gradient cells, then the track style.
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"foreground":19792080')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 8, "row": 0}, b'"foreground":31916055')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 9, "row": 0}, b'"foreground":259')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 16, "row": 0}, b'"symbol":"%"')
    wait(b'}\n')
    request({"op": "submit", "root": {"kind": "progress_bar", "key": 61, "progress": 0, "total": 100}},
            b'"lifecycle"')
    time.sleep(1.2)
    request({"op": "submit", "root": {"kind": "progress_bar", "key": 61, "progress": 10, "total": 100}},
            b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    symbols = []
    for column in range(18, 26):
        request({"op": "inspect_cell", "column": column, "row": 0}, b'"symbol"')
        wait(b'}\n')
        symbols.append(re.search(rb'"symbol":"([^"]*)"', output).group(1).decode())
    assert re.fullmatch(r"00:00:\d\d", "".join(symbols)), symbols
    # No input arrives, yet the counting-down ETA rewrites its changed cells.
    send({"op": "poll_interaction", "timeout_ms": 1500})
    wait(b"null")
    columns = {int(column) for column in re.findall(rb"\x1b\[1;(\d+)H", output)}
    assert columns & set(range(19, 27)), bytes(output)


def verify_live_keymaps(request, send, wait, output, master):
    """A keymap moves an identified binding from F1 to F2 for terminal key reports and the footer."""
    request({"op": "submit", "root": {"kind": "column", "key": 71, "children": [
        {"kind": "button", "key": 72, "text": "Ring", "action": 72},
        {"kind": "footer", "key": 73},
    ]}}, b'"lifecycle"')
    request({"op": "focus", "key": 72}, b"null")
    request({"op": "bind_key", "scope": {"component": 72}, "binding": {
        "shortcut": {"key": {"function": 1}}, "label": "Ring", "action": 74, "id": "ring"}}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 1, "row": 1}, b'"symbol":"1"')
    wait(b'}\n')

    def press(sequence, marker):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(marker)
        wait(b'}\n')

    press(b"\x1bOP", b'"action":74')
    request({"op": "set_keymap", "keymap": {"ring": [{"key": {"function": 2}}]}}, b'"shadowed":[]')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The terminal writes only changed cells, so inspect the committed hint.
    request({"op": "inspect_cell", "column": 1, "row": 1}, b'"symbol":"2"')
    wait(b'}\n')
    press(b"\x1bOP", b'"kind":"updated"')
    press(b"\x1bOQ", b'"action":74')
    request({"op": "set_keymap", "keymap": {}}, b'"shadowed":[]')
    press(b"\x1bOP", b'"action":74')


def verify_live_field_restrictions(request, send, wait, output, master):
    """Real keys and bracketed paste are rejected by field restrictions, with an opt-in bell."""
    request({"op": "submit", "root": {"kind": "column", "key": 91, "children": [
        {"kind": "editor", "key": 92, "mode": "field", "value": "", "rows": 1,
         "options": {"restrict": {"type": "integer", "bell": True}}},
        {"kind": "editor", "key": 93, "mode": "field", "value": "", "rows": 1,
         "options": {"restrict": {"max_length": 2}}},
    ]}}, b'"lifecycle"')
    request({"op": "focus", "key": 92}, b"null")

    def press(sequence, marker):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(marker)
        wait(b'}\n')

    press(b"1", b'"kind":"updated"')
    assert b"\x07" not in output, output
    request({"op": "poll_widget"}, b'"event":"changed"')
    press(b"a", b'"kind":"updated"')
    assert output.count(b"\x07") == 1, output
    request({"op": "poll_widget"}, b'"event":"restricted"')
    press(b"\x1b[200~2a\x1b[201~", b'"kind":"updated"')
    assert output.count(b"\x07") == 1, output
    request({"op": "poll_widget"}, b'"event":"restricted"')
    press(b"\x1b[200~-0\x1b[201~", b'"kind":"updated"')
    assert output.count(b"\x07") == 1, output
    request({"op": "poll_widget"}, b'"event":"restricted"')
    press(b"2", b'"kind":"updated"')
    assert b"\x07" not in output, output
    request({"op": "poll_widget"}, b'"event":"changed"')
    request({"op": "widget_state", "key": 92}, b'"value":"12"')
    assert b'"cursor":2' in output, output
    request({"op": "focus", "key": 93}, b"null")
    for character in b"abc":
        press(bytes([character]), b'"kind":"updated"')
    assert b"\x07" not in output, output
    request({"op": "poll_widget"}, b'"event":"changed"')
    request({"op": "poll_widget"}, b'"event":"changed"')
    request({"op": "poll_widget"}, b'"event":"restricted"')
    request({"op": "poll_widget"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The terminal writes only changed cells, so inspect the committed values.
    request({"op": "inspect_cell", "column": 1, "row": 0}, b'"symbol":"2"')
    request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":" "')
    request({"op": "inspect_cell", "column": 1, "row": 1}, b'"symbol":"b"')
    request({"op": "inspect_cell", "column": 2, "row": 1}, b'"symbol":" "')


def verify_bidi_environment(command, stage):
    """`TERMITE_BIDI` reorders in a live terminal behind BDSM explicit mode."""
    hebrew = "\u05e9\u05dc\u05d5\u05dd"
    cases = (
        # value, Konsole, reorders
        ("on", False, True),
        ("off", False, False),
        ("auto", True, False),
        ("auto", False, True),
    )
    for value, konsole, reorders in cases:
        master, slave = pty.openpty()
        process = None
        try:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 4, 12, 0, 0))
            options = {"version": 1, "options": {"backend": "crossterm",
                                                 "viewport": {"kind": "fullscreen"}}}
            environment = os.environ.copy()
            environment["TERMITE_BIDI"] = value
            environment.pop("KONSOLE_VERSION", None)
            if konsole:
                environment["KONSOLE_VERSION"] = "240802"
            process = subprocess.Popen(
                [*command, json.dumps(options)], cwd=stage, stdin=slave, stdout=slave,
                stderr=subprocess.PIPE, start_new_session=True, env=environment,
            )
            output = bytearray()
            deadline = time.monotonic() + 8

            def request(payload, marker):
                output.clear()
                os.write(master, json.dumps(payload).encode() + b"\n")
                wait_for(master, output, marker, deadline)

            wait_for(master, output, b"\x1b[?25l", deadline)
            # Keep the startup bytes: explicit mode is requested when the
            # session applies the environment, before the first request.
            os.write(master, json.dumps({"op": "bidi"}).encode() + b"\n")
            wait_for(master, output, b'"reorders":' + (b"true" if reorders else b"false"),
                     deadline)
            assert (b"\x1b[8l" in output) == reorders, (value, konsole, bytes(output))
            request({"op": "submit", "root": {"kind": "label", "key": 1, "text": hebrew}},
                    b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            wait_for(master, output, b"}\n", deadline)
            # The first cell holds the last letter when reordered (right aligned).
            first = "\u05dd" if reorders else "\u05e9"
            column = 8 if reorders else 0
            request({"op": "inspect_cell", "column": column, "row": 0},
                    b'"symbol":"' + first.encode() + b'"')
            # Suspension writes implicit mode back (the restoration on close
            # shares it); resuming asks for explicit mode again.
            request({"op": "suspend_terminal"}, b'{"changed":true}')
            assert (b"\x1b[8h" in output) == reorders, (value, konsole, bytes(output))
            request({"op": "resume_terminal"}, b'{"changed":true}')
            assert (b"\x1b[8l" in output) == reorders, (value, konsole, bytes(output))
            request({"op": "set_bidi", "mode": "off"}, b'"reorders":false')
            assert (b"\x1b[8h" in output) == reorders, (value, konsole, bytes(output))
            request({"op": "suspend_terminal"}, b'{"changed":true}')
            assert b"\x1b[8" not in output, (value, konsole, bytes(output))
            os.write(master, b"\x04")
            assert process.wait(timeout=4) == 0, process.stderr.read()
        finally:
            if process is not None:
                if process.poll() is None:
                    process.kill()
                    process.wait()
                process.stderr.close()
            os.close(master)
            os.close(slave)


def verify_live_terminal_caret(request, wait, output):
    """With `terminal_caret` follow, a draw parks the hidden cursor on the focused caret."""
    request({"op": "submit", "root": {"kind": "column", "key": 96, "children": [
        {"kind": "editor", "key": 97, "mode": "field", "value": "abc", "rows": 1},
        {"kind": "editor", "key": 98, "mode": "field", "value": "z", "rows": 1},
    ]}}, b'"lifecycle"')
    request({"op": "focus", "key": 97}, b"null")
    cursor_move = re.compile(rb"\x1b\[\d+;\d+H")

    def settled_draw():
        # The second draw of an unchanged frame writes no cells, so its
        # terminal bytes hold only the cursor placement.
        for _ in range(2):
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
        return bytes(output[:output.index(b'{"')])

    assert not cursor_move.search(settled_draw()), output
    request({"op": "set_terminal_caret", "mode": "follow"}, b"null")
    request({"op": "terminal_caret"}, b'{"mode":"follow"}')
    terminal = settled_draw()
    assert terminal == b"\x1b[1;4H", terminal
    request({"op": "focus", "key": 98}, b"null")
    terminal = settled_draw()
    assert terminal == b"\x1b[2;2H", terminal
    assert b"\x1b[?25h" not in output, output
    request({"op": "set_terminal_caret", "mode": "off"}, b"null")
    assert not cursor_move.search(settled_draw()), output


def verify_live_deferred_mount(request, wait, output):
    """A live frame leaves deferred and staged nodes out, then the next frames add them."""
    request({"op": "submit", "root": {"kind": "column", "key": 70, "children": [
        {"kind": "label", "key": 71, "text": "Now"},
        {"kind": "label", "key": 72, "text": "Later", "mount": "deferred"},
        {"kind": "column", "key": 73, "mount": "staged", "stage_interval_ms": 50, "children": [
            {"kind": "label", "key": 74, "text": "s1"},
            {"kind": "label", "key": 75, "text": "s2"}]}]}}, b'"lifecycle"')
    request({"op": "poll_deferred_mounts"}, b'"pending":[72,74,75]')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert b"Now" in output and b"Later" not in output, bytes(output)
    request({"op": "poll_deferred_mounts"}, b'"pending":[75]')
    assert b'"key":72' in output and b'"key":74' in output, bytes(output)
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    assert b"Later" in output and b"s1" in output and b"s2" not in output, bytes(output)
    request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"L"')
    wait(b'}\n')
    # Once the live clock reaches the stage interval, a frame steps the stage.
    # Draw until the poll reports nothing pending; the frame that steps the
    # stage may already paint s2, so collect the terminal bytes of every frame.
    painted = bytearray()
    mounted = False
    pending_deadline = time.monotonic() + 10
    while True:
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        painted += output[:output.index(b'{"')]
        request({"op": "poll_deferred_mounts"}, b'"pending":[')
        wait(b'}\n')
        mounted = mounted or b'"key":75' in output
        if b'"pending":[]' in output:
            break
        assert time.monotonic() < pending_deadline, bytes(output)
        time.sleep(0.02)  # allow-sleep: pause between polls of the staged mount
    assert mounted, bytes(output)
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    painted += output[:output.index(b'{"')]
    assert b"s2" in painted, bytes(painted)
    request({"op": "inspect_cell", "column": 1, "row": 3}, b'"symbol":"2"')
    wait(b'}\n')


def verify_live_item_grid(request, wait, output, slave, process):
    """A live item grid derives its columns from the terminal width and follows a resize."""
    request({"op": "submit", "root": {"kind": "column", "key": 80, "children": [
        {"kind": "column", "key": 81, "item_grid": {"min_column_width": 10}, "children": [
            {"kind": "label", "key": 82, "text": "I0"},
            {"kind": "rich_text", "key": 83, "spans": [{"text": "Two\nlines"}]},
            {"kind": "label", "key": 84, "text": "I2"},
            {"kind": "label", "key": 85, "text": "I3"},
            {"kind": "label", "key": 86, "text": "I4"}]},
        {"kind": "label", "key": 87, "text": "After"}]}}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # 26 columns hold two columns of 13; the two-line item stretches its row.
    request({"op": "inspect_cell", "column": 13, "row": 0}, b'"owner":83')
    request({"op": "inspect_cell", "column": 13, "row": 1}, b'"symbol":"l"')
    request({"op": "inspect_cell", "column": 0, "row": 1}, b'"owner":82')
    request({"op": "inspect_cell", "column": 13, "row": 2}, b'"owner":85')
    request({"op": "inspect_cell", "column": 0, "row": 4}, b'"symbol":"A"')
    wait(b'}\n')
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 31, 0, 0))
    os.kill(process.pid, signal.SIGWINCH)
    request({"op": "poll_interaction", "timeout_ms": 1500}, b'"resized"')
    wait(b'}\n')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # 31 columns hold three columns of at least 10, so two rows remain.
    request({"op": "inspect_cell", "column": 10, "row": 0}, b'"owner":83')
    request({"op": "inspect_cell", "column": 30, "row": 1}, b'"owner":84')
    request({"op": "inspect_cell", "column": 0, "row": 2}, b'"symbol":"I"')
    request({"op": "inspect_cell", "column": 0, "row": 3}, b'"symbol":"A"')
    wait(b'}\n')
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 26, 0, 0))
    os.kill(process.pid, signal.SIGWINCH)
    request({"op": "poll_interaction", "timeout_ms": 1500}, b'"resized"')
    wait(b'}\n')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 4}, b'"symbol":"A"')
    wait(b'}\n')


def verify_live_widget_parts(master, send, request, wait, output):
    """Move a document caret with real key reports and follow the line and bracket parts."""
    request({"op": "stylesheet", "css":
             "#doc { cursor-line-background: #008000; bracket-match-color: #0000ff; }"}, b"null")
    request({"op": "submit", "root": {"kind": "editor", "id": "doc", "key": 60,
                                      "mode": "document", "rows": 3, "value": "f(a)\nb"}},
            b'"lifecycle"')
    request({"op": "focus", "key": 60}, b"null")
    for sequence in (b"\x1b[A", b"\x1b[H", b"\x1b[C"):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(b'"target":60')
        wait(b'}\n')
    request({"op": "widget_state", "key": 60}, b'"cursor":1')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The matching bracket and the filled cursor line are committed cells.
    request({"op": "inspect_cell", "column": 3, "row": 0}, b'"symbol":")"')
    wait(b'}\n')
    assert b'"foreground":16777471' in output and b'"background":16809984' in output, output
    request({"op": "inspect_cell", "column": 20, "row": 0}, b'"symbol":" "')
    wait(b'}\n')
    assert b'"background":16809984' in output, output
    send({"op": "poll_interaction", "timeout_ms": 1500})
    time.sleep(0.05)
    os.write(master, b"\x1b[B")
    wait(b'"target":60')
    wait(b'}\n')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 3, "row": 0}, b'"symbol":")"')
    wait(b'}\n')
    assert b'"foreground":1,' in output and b'"background":0,' in output, output
    request({"op": "inspect_cell", "column": 20, "row": 1}, b'"symbol":" "')
    wait(b'}\n')
    assert b'"background":16809984' in output, output
    # Tree guides and a separator row follow real key reports in the same frame.
    request({"op": "stylesheet", "css":
             "#files { tree-guide-color: #ff0000; } #opts { option-separator-color: #0000ff; }"},
            b"null")
    request({"op": "submit", "root": {"kind": "column", "key": 61, "children": [
        {"kind": "tree", "id": "files", "key": 62, "rows": 3, "entries": [
            {"key": 71, "label": "root", "children": {"branch": [
                {"key": 72, "label": "a"}, {"key": 73, "label": "b"}]}}]},
        {"kind": "choice", "id": "opts", "key": 63, "control": "multi_select", "rows": 3,
         "items": [{"key": 81, "label": "A"}, {"key": 82, "separator": True},
                   {"key": 83, "label": "B"}]}]}}, b'"lifecycle"')
    for key, sequence in ((62, b"\x1b[C"), (63, b"\x1b[B")):
        request({"op": "focus", "key": key}, b"null")
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(b'"target":%d' % key)
        wait(b'}\n')
    request({"op": "widget_state", "key": 63}, b'"cursor":83')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    for column, row, symbol, foreground in ((0, 1, "\u251c", 33488896), (0, 2, "\u2514", 33488896),
                                            (0, 4, "\u2500", 16777471), (25, 4, "\u2500", 16777471)):
        request({"op": "inspect_cell", "column": column, "row": row},
                b'"symbol":"' + symbol.encode() + b'"')
        wait(b'}\n')
        assert b'"foreground":%d' % foreground in output, output
    request({"op": "stylesheet", "css": ""}, b"null")


def verify_live_split_panes(master, send, request, wait, output):
    """Drag a split divider with real SGR press, motion and release reports."""
    request({"op": "submit", "root": {"kind": "split", "key": 160, "panes": [
        {"node": {"kind": "label", "key": 161, "text": "Left"}, "size": {"cells": 9}},
        {"node": {"kind": "label", "key": 162, "text": "Right"}}]}}, b'"lifecycle"')
    # Drain widget events left by earlier checks.
    for _ in range(64):
        request({"op": "poll_widget"}, b"\n")
        if output.startswith(b"null"):
            break
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 9, "row": 0}, '"symbol":"│"'.encode())
    wait(b'}\n')
    assert b'"owner":160' in output, output
    # Hover, press, drag with the left button held, and release; reports are 1-based.
    hover, motion = b"\x1b[<35;10;2M", b"\x1b[<32;13;4M"
    for report in (hover, b"\x1b[<0;10;2M", motion, b"\x1b[<32;15;6M", b"\x1b[<0;15;6m"):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, report)
        wait(b'"target":160')
        wait(b'}\n')
        if report == hover:
            request({"op": "pointer_shape"}, b'"shape":"ew-resize"')
        if report == motion:
            request({"op": "widget_state", "key": 160}, b'"dragging":0')
            wait(b'}\n')
            assert b'"sizes":[12,13]' in output, output
    request({"op": "widget_state", "key": 160}, b'"sizes":[14,11]')
    wait(b'}\n')
    assert b'"dragging":null' in output, output
    request({"op": "poll_widget"}, b'"kind":"split_resized"')
    wait(b'}\n')
    assert b'"sizes":[14,11]' in output and b'"key":160' in output, output
    request({"op": "poll_widget"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # Only changed cells are rewritten, so read the committed cells back.
    request({"op": "inspect_cell", "column": 14, "row": 0}, '"symbol":"│"'.encode())
    request({"op": "inspect_cell", "column": 9, "row": 0}, b'"symbol":" "')
    request({"op": "inspect_cell", "column": 15, "row": 0}, b'"symbol":"R"')


def verify_live_chart_interaction(master, send, request, wait, output):
    """Hover, wheel-zoom and drag-pan an interactive chart with real SGR reports."""
    presentation = {
        "rows": 7, "legend": None,
        "x": {"min": 0, "max": 8, "ticks": ["0", "8"]},
        "y": {"min": 0, "max": 4, "ticks": ["0", "4"]},
        "datasets": [
            {"name": "a", "kind": "line", "points": [
                {"x": 0, "y": 0}, {"x": 2, "y": 2}, {"x": 4, "y": 4}, {"x": 6, "y": 2},
                {"x": 8, "y": 0}]},
            {"name": "b", "kind": "scatter", "points": [
                {"x": 1, "y": 3}, {"x": 5, "y": 1}, {"x": 7, "y": 3}]},
        ],
    }
    request({"op": "submit", "root": {"kind": "column", "key": 170, "children": [
        {"kind": "chart", "key": 171, "presentation": presentation, "interactive": True},
        {"kind": "button", "key": 172, "text": "Other", "action": 9}]}}, b'"lifecycle"')
    request({"op": "focus", "key": 172}, b"null")
    # Drain widget events left by earlier checks.
    for _ in range(64):
        request({"op": "poll_widget"}, b"\n")
        if output.startswith(b"null"):
            break

    def report(sequence, marker):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, sequence)
        wait(marker)
        wait(b'}\n')

    # Earlier checks may have resized the terminal, so read the chart width.
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    bounds = re.search(rb'"bounds":\[0,0,(\d+),7\],"clip":\[[^\]]*\],"key":171', output)
    assert bounds, output
    width = int(bounds.group(1))
    # The plot starts after a two-cell gutter, so X 4 of 0..8 sits at this
    # screen column; SGR reports are 1-based.
    column = 2 + int((4 / 8) * (width - 3) + 0.5)
    hover = f"\x1b[<35;{column + 1};3M".encode()
    report(hover, b'"target":171')
    request({"op": "poll_widget"}, b'"kind":"chart_cursor"')
    wait(b'}\n')
    assert b'"cursor":{"index":2,"series":0,"x":4.0,"y":4.0}' in output, output
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # Only changed cells are rewritten, so read the committed cells back.
    request({"op": "inspect_cell", "column": column, "row": 0}, '"symbol":"◆"'.encode())
    request({"op": "inspect_cell", "column": column, "row": 4}, '"symbol":"┊"'.encode())
    # Wheel up over the plot zooms the X axis around the pointer.
    report(f"\x1b[<64;{column + 1};3M".encode(), b'"target":171')
    request({"op": "poll_widget"}, b'"kind":"chart_view"')
    wait(b'}\n')
    assert b'"zoomed":true' in output, output
    # Press, drag right over the button row with the left button held, and
    # release: ten columns pan past the authored start, where the view stops.
    for sequence in (b"\x1b[<0;4;3M", b"\x1b[<32;14;8M", b"\x1b[<0;14;8m"):
        report(sequence, b'"target":171')
    request({"op": "widget_state", "key": 171}, b'"dragging":false')
    wait(b'}\n')
    assert b'"view":{"x_max":6.0,"x_min":0.0,"y_max":4.0,"y_min":0.0}' in output, output
    # The press moved the cursor first; the release reports the view once.
    request({"op": "poll_widget"}, b'"kind":"chart_cursor"')
    wait(b'}\n')
    request({"op": "poll_widget"}, b'"kind":"chart_view"')
    wait(b'}\n')
    assert b'"x_max":6.0' in output, output
    request({"op": "poll_widget"}, b"null")
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": width - 1, "row": 6}, b'"symbol":"6"')


def verify_live_editor_decorations(master, send, request, wait, output):
    """A live editor paints its cursor line and brackets and blinks its caret while idle."""
    request({"op": "reduced_motion", "enabled": False}, b"null")
    request({"op": "submit", "root": {"kind": "editor", "mode": "document", "key": 90, "rows": 4,
                                      "value": "fn main {\n  a(b)\n}", "options": {
                                          "cursor_line": {"background": 492},
                                          "matching_bracket": {"background": 259, "bold": True},
                                          "caret_blink": True}}}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # A real pointer press places the caret on the opening brace at (8, 0).
    for suffix in (b"M", b"m"):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        time.sleep(0.05)
        os.write(master, b"\x1b[<0;9;1" + suffix)
        wait(b'"target":90')
        wait(b'}\n')
    request({"op": "widget_state", "key": 90}, b'"cursor":8')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    # The cursor line reaches the right edge; the partner brace has the bracket style.
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"background":492')
    request({"op": "inspect_cell", "column": 25, "row": 0}, b'"background":492')
    request({"op": "inspect_cell", "column": 25, "row": 0}, b'"owner":90')
    request({"op": "inspect_cell", "column": 0, "row": 2}, b'"background":259')
    request({"op": "inspect_cell", "column": 0, "row": 1}, b'"background":0')
    # With no input, the idle poll repaints the caret cell as it blinks, and
    # the committed caret cell shows both phases over two intervals.
    send({"op": "poll_interaction", "timeout_ms": 700})
    wait(b"null")
    assert b"\x1b[1;9H" in output, bytes(output)
    phases = set()
    deadline = time.monotonic() + 1.2
    while len(phases) < 2 and time.monotonic() < deadline:
        request({"op": "inspect_cell", "column": 8, "row": 0}, b'"background"')
        wait(b'}\n')
        phases.add(int(re.search(rb'"background":(\d+)', output).group(1)))
        time.sleep(0.1)
    assert phases == {259, 260}, phases
    # Reduced motion keeps the caret steady.
    request({"op": "reduced_motion", "enabled": True}, b"null")
    for _ in range(3):
        request({"op": "inspect_cell", "column": 8, "row": 0}, b'"background":260')
        wait(b'}\n')
        time.sleep(0.25)
    request({"op": "reduced_motion", "enabled": False}, b"null")
    # Drain the click and the selection event the caret placement recorded.
    request({"op": "poll_click"}, b'"key":90')
    wait(b'}\n')
    request({"op": "poll_click"}, b"null")
    request({"op": "poll_widget"}, b'"event":"selection"')
    wait(b'}\n')
    request({"op": "poll_widget"}, b"null")


def verify_live_styled_labels(master, send, request, wait, output):
    """Click inline targets in styled control labels through real terminal reports."""
    request({"op": "submit", "root": {"kind": "column", "key": 2, "children": [
        {"kind": "button", "key": 6, "text": "Go", "action": 7,
         "styled_label": {"markup": "[action=71]界[/] go"}},
        {"kind": "tree", "key": 8, "rows": 1, "entries": [
            {"key": 21, "label": "root",
             "styled_label": [{"text": "界", "target": {"action": 72}}, {"text": " r"}],
             "children": {"branch": [{"key": 22, "label": "leaf"}]}},
        ]},
    ]}}, b'"lifecycle"')
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 0, "row": 0}, b'"text_target":{"key":6')
    wait(b'}\n')
    assert '"symbol":"界"'.encode() in output, output

    def click(report, down, up):
        # Requests and terminal reports share the PTY, so report only while the poll waits.
        send({"op": "poll_interaction", "timeout_ms": 3000})
        time.sleep(0.2)
        os.write(master, report + b"M" + report + b"m")
        wait(b'"down":"left"')
        wait(b'}\n')
        assert down in output, output
        request({"op": "poll_interaction", "timeout_ms": 3000}, b'"up":"left"')
        wait(b'}\n')
        assert up in output, output

    # A button reports the text activation and keeps its release action.
    click(b"\x1b[<0;2;1", b'"key":6,"kind":"targeted"', b'"action":7')
    request({"op": "poll_widget"}, b'"text_activated"')
    wait(b'}\n')
    assert b'"target":{"action":71}' in output, output
    # An unfocused tree takes focus on press and moves its cursor after the activation.
    click(b"\x1b[<0;4;2", b'"key":8,"kind":"targeted"', b'"key":8,"kind":"targeted"')
    request({"op": "poll_widget"}, b'"text_activated"')
    wait(b'}\n')
    assert b'"target":{"action":72}' in output, output
    request({"op": "poll_widget"}, b'"kind":"cursor"')
    wait(b'}\n')
    assert b'"item":21' in output, output
    request({"op": "poll_widget"}, b"null")
    request({"op": "widget_state", "key": 8}, b'"cursor":21')
    request({"op": "inspect", "selector": "#none"}, b'"focus":8')


def verify_style_transitions(request, wait, output):
    """Class-triggered stylesheet motion on the realtime clock of a live terminal."""
    navy, red = 16777216 + 0x000080, 16777216 + 0xFF0000

    def background():
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        request({"op": "inspect_cell", "column": 0, "row": 0}, b'"background"')
        wait(b'}\n')
        return int(re.search(rb'"background":(\d+)', output).group(1))

    def scene(classes):
        return {"op": "submit", "root": {"kind": "column", "key": 60, "children": [
            {"kind": "label", "key": 61, "id": "fade", "classes": classes, "text": "Fade"}]}}

    request(scene([]), b'"lifecycle"')
    request({"op": "stylesheet", "css": "#fade { background: #000080; "
             "transition: background 30s linear 20s; }\n#fade.on { background: #ff0000; }"},
            b"null")
    assert background() == navy
    request(scene(["on"]), b'"lifecycle"')
    # The long delay holds the displayed value; reduced motion applies the target.
    assert background() == navy
    request({"op": "reduced_motion", "enabled": True}, b"null")
    assert background() == red
    request({"op": "reduced_motion", "enabled": False}, b"null")
    request({"op": "stylesheet", "css": "#fade { background: #000080; "
             "transition: background 3s linear; }\n#fade.on { background: #ff0000; }"},
            b"null")
    assert background() == red
    request(scene([]), b'"lifecycle"')
    # The reverse starts from the displayed red on the realtime clock and
    # passes through intermediate colors to navy. Sample until it arrives
    # instead of sleeping for fixed times: a loaded runner can stall for
    # hundreds of milliseconds, so only the generous deadline is fixed.
    samples = [background()]
    assert (samples[0] >> 16) & 0xFF >= 0x80, samples
    deadline = time.monotonic() + 30
    while samples[-1] != navy:
        assert time.monotonic() < deadline, samples
        time.sleep(0.05)
        samples.append(background())
    assert any(0 < (sample >> 16) & 0xFF < 0xFF for sample in samples), samples
    request({"op": "stylesheet", "css": ""}, b"null")


def verify_live_scroll_anchor(request, send, wait, output, master):
    """An anchored region follows live appends, releases on a wheel report and resumes at the end."""
    def feed(count):
        return {"op": "submit", "root": {"kind": "column", "key": 80, "id": "anchored", "children": [
            {"kind": "label", "key": 800 + n, "text": f"E{n:02}"} for n in range(1, count + 1)]}}

    def wheel(report):
        send({"op": "poll_interaction", "timeout_ms": 1500})
        # Let the document reader hand the terminal to the mouse poll.
        time.sleep(0.05)
        os.write(master, report)
        wait(b'"target":')
        wait(b'}\n')

    def bottom_row(n):
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        request({"op": "inspect_cell", "column": 2, "row": 7}, f'"symbol":"{n % 10}"'.encode())
        wait(b'}\n')

    request({"op": "stylesheet", "css":
             "#anchored { layout: stream; overflow-y: auto; scrollbar-visibility: hidden; }"}, b"null")
    request(feed(12), b'"lifecycle"')
    wait(b'}\n')
    request({"op": "anchor_scroll", "key": 80}, b"null")
    request({"op": "scroll_state", "key": 80}, b'"anchor":"following"')
    wait(b'}\n')
    assert b'"y":4' in output, bytes(output)
    request(feed(13), b'"lifecycle"')
    wait(b'}\n')
    bottom_row(13)
    wheel(b"\x1b[<64;2;2M")
    request({"op": "scroll_state", "key": 80}, b'"anchor":"released"')
    wait(b'}\n')
    released = int(re.search(rb'"y":(\d+)', output).group(1))
    assert released < 5, bytes(output)
    request(feed(14), b'"lifecycle"')
    wait(b'}\n')
    request({"op": "scroll_state", "key": 80}, f'"y":{released}'.encode())
    wait(b'}\n')
    assert b'"anchor":"released"' in output, bytes(output)
    request({"op": "draw"}, b'"snapshot"')
    wait(b'}\n')
    request({"op": "inspect_cell", "column": 2, "row": 0}, f'"symbol":"{(released + 1) % 10}"'.encode())
    wait(b'}\n')
    for _ in range(6):
        wheel(b"\x1b[<65;2;2M")
    request({"op": "scroll_state", "key": 80}, b'"anchor":"following"')
    wait(b'}\n')
    assert b'"y":6' in output, bytes(output)
    request(feed(15), b'"lifecycle"')
    wait(b'}\n')
    bottom_row(15)
    # Unmount the feed here so later checks read short lifecycle replies.
    request({"op": "submit", "root": {"kind": "label", "key": 81, "text": "Done"}}, b'"lifecycle"')
    wait(b'}\n')


def verify_suspension(command, stage, viewport, dimensions, backend="crossterm"):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    kind = viewport["kind"]
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 10, 24, 0, 0))
        options = {"version": 1, "options": {
            "backend": backend, "viewport": viewport,
            "input": {"mouse": True, "paste": True, "focus": True},
        }}
        environment = os.environ.copy()
        environment.pop("NO_COLOR", None)
        process = subprocess.Popen(
            [*command, json.dumps(options)], cwd=stage, stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True, env=environment,
        )
        output = bytearray()
        deadline = [time.monotonic() + 20]

        def wait(marker):
            wait_for(master, output, marker, deadline[0])

        def with_own_deadline(seconds, check, *args):
            # A chained live check gets its own bound, so a slow one neither
            # eats into nor stretches the bound the other checks share.
            remaining = deadline[0] - time.monotonic()
            deadline[0] = time.monotonic() + seconds
            check(*args)
            deadline[0] = time.monotonic() + remaining

        def send(payload):
            # Every request gets at least five seconds to answer, so a slow
            # hosted runner cannot exhaust the session budget part way.
            deadline[0] = max(deadline[0], time.monotonic() + 5)
            output.clear()
            os.write(master, json.dumps(payload).encode() + b"\n")

        def request(payload, marker):
            send(payload)
            wait(marker)

        # Darwin can set PENDIN (kernel-owned: input waits to be retyped) when
        # a terminal switches back to canonical processing; it is not a mode
        # the session sets or restores.
        pending = getattr(termios, "PENDIN", 0)

        def terminal_modes():
            current = termios.tcgetattr(slave)
            current[3] &= ~pending
            return current

        expected = list(before)
        expected[3] &= ~pending

        def check_terminal_modes(phase, *, raw):
            def modes_match(current):
                if raw:
                    normal_flags = termios.ECHO | termios.ICANON | termios.ISIG
                    return current != expected and not (current[3] & normal_flags)
                return current == expected

            # Wait for the condition rather than sampling once: the modes are
            # applied by the session, which can finish just after its reply.
            limit = time.monotonic() + 5
            current = terminal_modes()
            while not modes_match(current) and time.monotonic() < limit:
                select.select([], [], [], 0.02)
                current = terminal_modes()
            matches = modes_match(current)
            assert matches, (
                f"{command!s} {backend}/{kind} {phase}: "
                f"initial termios {before!r}, observed {current!r}"
            )

        if kind == "inline":
            wait(b"\x1b[6n")
            os.write(master, b"\x1b[3;1R")
        wait(b"\x1b[?25l")
        check_terminal_modes("startup", raw=True)

        request({"op": "submit", "root": {"kind": "header", "key": 1, "id": "body"}},
                b'"lifecycle"')
        request({"op": "draw"}, b'"snapshot"')
        assert b"Termite" in output

        def snapshot_bytes():
            return re.search(rb'"snapshot":"([0-9a-f]+)"', output).group(1)

        wait(b'}\n')
        plain = snapshot_bytes()
        inline_keys = b'{"keys":[1]}' if kind == "inline" else b'{"keys":[]}'
        request({"op": "stylesheet", "css": "#body:inline { text-style: italic; }"}, b"null")
        request({"op": "query", "selector": "#body:inline"}, inline_keys)
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        assert snapshot_bytes() == plain
        italic = b'"italic":true' if kind == "inline" else b'"italic":false'
        request({"op": "inspect_cell", "column": 0, "row": 0, "attributes": True}, italic)
        wait(b'}\n')
        request({"op": "stylesheet", "css": ""}, b"null")
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')

        request({"op": "stylesheet", "css": "#body { text-style: italic; }"}, b"null")
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        assert snapshot_bytes() == plain
        assert b"Termite" in output
        assert any(b"3" in sgr.split(b";") for sgr in re.findall(rb"\x1b\[([0-9;]*)m", output)), (backend, output)

        request({"op": "stylesheet", "css": "#body { text-style: none; }"}, b"null")
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        assert snapshot_bytes() == plain
        assert b"Termite" in output
        assert all(b"3" not in sgr.split(b";") for sgr in re.findall(rb"\x1b\[([0-9;]*)m", output)), (backend, output)

        verify_link_output(request, wait, output, backend)
        verify_text_effects(request, wait, output, backend)
        request({"op": "submit", "root": {"kind": "header", "key": 1, "id": "body"}},
                b'"lifecycle"')
        request({"op": "draw"}, b'"snapshot"')
        wait(b'}\n')
        verify_terminal_effects(request, wait, output, snapshot_bytes)

        request({"op": "suspend_terminal"}, b'{"changed":true}')
        check_terminal_modes("suspension", raw=False)
        assert all(mode in output for mode in (b"\x1b[?1000l", b"\x1b[?1004l", b"\x1b[?2004l"))
        assert (b"\x1b[?1049l" in output) == (kind == "fullscreen")
        request({"op": "query", "selector": "#body:inline"}, inline_keys)
        request({"op": "suspend_terminal"}, b'{"changed":false}')
        request({"op": "terminal_suspended"}, b'{"suspended":true}')
        # A suspended session keeps the copy local and writes no terminal effects.
        request({"op": "copy_to_clipboard", "text": "held"}, b'"reason":"suspended"')
        request({"op": "bell"}, b'"reason":"suspended"')
        assert b"\x1b]52;" not in output and b"\x07" not in output, output
        request({"op": "transport_capabilities"}, b'"clipboard_export":false')
        assert b'"bell":false' in output, output
        request({"op": "clipboard"}, b'"held"')
        request({"op": "poll_interaction", "timeout_ms": 0}, b"null")
        request({"op": "set_title", "title": "Resumed"}, b"null")
        request({"op": "draw"}, b'"snapshot"')
        assert b"Resumed" not in output

        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 26, 0, 0))
        send({"op": "resume_terminal"})
        if kind == "inline":
            wait(b"\x1b[6n")
            os.write(master, b"\x1b[4;1R")
        wait(b'{"changed":true}')
        check_terminal_modes("resume", raw=True)
        assert b"Resumed" in output
        assert all(mode in output for mode in (b"\x1b[?1000h", b"\x1b[?1004h", b"\x1b[?2004h"))
        assert (b"\x1b[?1049h" in output) == (kind == "fullscreen")
        request({"op": "resume_terminal"}, b'{"changed":false}')
        request({"op": "terminal_suspended"}, b'{"suspended":false}')
        request({"op": "bell"}, b'{"effect":"emitted"}')
        assert output.startswith(b"\x07"), output
        request({"op": "transport_capabilities"}, f'"backend":"{backend}"'.encode())
        width, height = dimensions
        request({"op": "inspect", "selector": "#body"}, f'"bounds":[0,0,{width},{height}]'.encode())
        if kind == "fullscreen" and backend == "crossterm":
            request({"op": "submit", "root": {"kind": "label", "key": 49, "text": "Tab\tStop"}},
                    b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            assert b"Tab     Stop" in output
            wait(b'}\n')
            verify_live_header_clock(request, send, wait, output)
            verify_live_progress_bar(request, send, wait, output)
            verify_live_keymaps(request, send, wait, output, master)
            verify_live_deferred_mount(request, wait, output)
            verify_live_item_grid(request, wait, output, slave, process)
            verify_live_editor_decorations(master, send, request, wait, output)
            verify_live_scroll_anchor(request, send, wait, output, master)
            verify_live_syntax(request, send, wait, output, master)
            verify_live_field_restrictions(request, send, wait, output, master)
            verify_live_terminal_caret(request, wait, output)
            request({"op": "stylesheet", "css":
                     "#clip { width: 4; height: auto; }"
                     "#raised { overlay: screen; position: absolute; width: 6; height: 1; offset: 7 1; }"}, b"null")
            request({"op": "submit", "root": {"kind": "column", "key": 50, "children": [
                {"kind": "column", "key": 51, "id": "clip", "children": [
                    {"kind": "button", "key": 52, "id": "raised", "text": "Raised", "action": 53},
                ]},
            ]}}, b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            assert b"Raised" in output
            wait(b'}\n')
            for report, marker in [(b"\x1b[<0;9;2M", b'"target":52'),
                                   (b"\x1b[<0;9;2m", b'"action":53')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                # Let the document reader hand the terminal to the mouse poll.
                time.sleep(0.05)
                os.write(master, report)
                wait(marker)
                wait(b'}\n')
            # Live clicks on the raised button form one chain; a canceled press clears it.
            request({"op": "poll_click"}, b'"count":1')
            assert b'"key":52' in output and b'"button":"left"' in output, output
            request({"op": "set_click_interval", "interval_ms": 5000}, b"null")
            for report, marker in [(b"\x1b[<0;9;2M", b'"target":52'), (b"\x1b[<0;9;2m", b'"action":53'),
                                   (b"\x1b[<0;9;2M", b'"target":52'), (b"\x1b[<0;9;2m", b'"action":53'),
                                   (b"\x1b[<0;9;2M", b'"target":52'), (b"\x1b[<0;1;1m", b'"target":'),
                                   (b"\x1b[<0;9;2M", b'"target":52'), (b"\x1b[<0;9;2m", b'"action":53')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(marker)
                wait(b'}\n')
            for count in (2, 3, 1):
                request({"op": "poll_click"}, f'"count":{count}'.encode())
                assert b'"key":52' in output and b'"button":"left"' in output, output
            request({"op": "poll_click"}, b"null")
            request({"op": "stylesheet", "css": ""}, b"null")
            paging = Path(__file__).parent / "fixtures" / "choice-paging.ndjson"
            choice = next(step["request"] for step in map(json.loads, paging.read_text().splitlines())
                          if step["request"]["op"] == "submit")
            choice["root"]["rows"] = 3
            request(choice, b'"lifecycle"')
            for sequence, item in [(b"\x1b[6~", 6), (b"\x1b[H", 2)]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(b'"target":1')
                wait(b'}\n')
                request({"op": "poll_widget"}, f'"item":{item}'.encode())
            tree_navigation = Path(__file__).parent / "fixtures" / "tree-navigation.ndjson"
            tree = next(step["request"] for step in map(json.loads, tree_navigation.read_text().splitlines())
                        if step["request"]["op"] == "submit")
            request(tree, b'"lifecycle"')
            for sequence, item in [(b" ", 11), (b"\x1b[B", 12), (b"\x1b[1;2B", 15)]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(b'"target":1')
                wait(b'}\n')
                request({"op": "poll_widget"}, f'"item":{item}'.encode())
            floating = Path(__file__).parent / "fixtures" / "select-floating.ndjson"
            select = next(step["request"] for step in map(json.loads, floating.read_text().splitlines())
                          if step["request"]["op"] == "submit")
            request(select, b'"lifecycle"')
            # Open with Enter, skip the disabled row, then commit a menu row drawn over the button.
            for sequence, item in [(b"\r", 11), (b"\x1b[B", 13)]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(b'"target":1')
                wait(b'}\n')
                request({"op": "poll_widget"}, f'"item":{item}'.encode())
            request({"op": "draw"}, b'"snapshot"')
            assert "    Four".encode() in output
            request({"op": "inspect_cell", "column": 4, "row": 1}, b'"owner":1')
            # The press commits and closes the menu, so the release reaches the cell beneath.
            for report, marker in [(b"\x1b[<0;6;5M", b'"target":1'), (b"\x1b[<0;6;5m", b'"target":')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(marker)
                wait(b'}\n')
            request({"op": "poll_widget"}, b'"kind":"chosen","selected":[14]')
            # The terminal writes only changed cells, so inspect the committed preview.
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":"F"')
            request({"op": "inspect_cell", "column": 4, "row": 1}, b'"owner":9')
            values = Path(__file__).parent / "fixtures" / "select-values.ndjson"
            value_scenes = [step["request"] for step in map(json.loads, values.read_text().splitlines())
                            if step["request"]["op"] == "submit"]
            reset = {"op": "submit", "root": {"kind": "label", "key": 8, "text": "Reset"}}

            def select_key(sequence, marker):
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(b'"target":1')
                wait(b'}\n')
                request({"op": "poll_widget"}, marker)

            # A bordered menu fills rows 3-7; its border ignores clicks and a row commits.
            request(reset, b'"lifecycle"')
            request(value_scenes[0], b'"lifecycle"')
            select_key(b"\r", b'"item":12')
            for report, marker in [(b"\x1b[<0;6;4M", b"null"), (b"\x1b[<0;6;5M", b'"selected":[11]')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(b'"target":1')
                wait(b'}\n')
                request({"op": "poll_widget"}, marker)
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 3, "row": 1}, b'"symbol":"A"')
            request({"op": "inspect_cell", "column": 0, "row": 3}, b'"owner":9')
            # The clear row commits once and restores the prompt.
            clearable = next(scene for scene in value_scenes
                             if scene["root"]["children"][0].get("prompt") == "Pick one")
            request(reset, b'"lifecycle"')
            request(clearable, b'"lifecycle"')
            for sequence, marker in [(b"\r", b'"item":12'), (b"\x1b[A", b'"item":11'),
                                     (b"\x1b[A", b'"item":null'), (b"\r", b'"select_cleared"')]:
                select_key(sequence, marker)
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 2, "row": 0}, b'"symbol":"P"')
            # A live arrow key and a click on the tab track move the indicator on the
            # realtime clock; the click also scrolls the strip to reveal the last tab.
            track_fixture = Path(__file__).parent / "fixtures" / "tab-track.ndjson"
            track_scene = next(step["request"] for step in map(json.loads, track_fixture.read_text().splitlines())
                               if step["request"]["op"] == "submit")
            request(reset, b'"lifecycle"')
            request(track_scene, b'"lifecycle"')
            for sequence, pane in [(b"\x1b[C", 12), (b"\x1b[<0;24;2M", 14)]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(b'"target":10')
                wait(b'}\n')
                request({"op": "poll_widget"}, f'"pane":{pane}'.encode())
                time.sleep(0.45)
                request({"op": "draw"}, b'"focus":10')
                wait(b'}\n')
                if pane == 12:
                    request({"op": "inspect_cell", "column": 7, "row": 1}, '"foreground":2,'.encode())
                    request({"op": "inspect_cell", "column": 6, "row": 1}, '"symbol":"╸"'.encode())
            send({"op": "poll_interaction", "timeout_ms": 1500})
            time.sleep(0.05)
            os.write(master, b"\x1b[<0;24;2m")
            wait(b'"target":')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"O"')
            request({"op": "inspect_cell", "column": 20, "row": 1}, '"symbol":"╸"'.encode())
            request({"op": "inspect_cell", "column": 21, "row": 1}, '"foreground":2,'.encode())
            request({"op": "inspect_cell", "column": 25, "row": 1}, '"symbol":"╺"'.encode())
            request({"op": "inspect_cell", "column": 0, "row": 2}, b'"symbol":"F"')
            # Maximize a row with real Tab and pointer input, then restore the layout.
            maximize = Path(__file__).parent / "fixtures" / "screen-maximize.ndjson"
            scene = next(step["request"] for step in map(json.loads, maximize.read_text().splitlines())
                         if step["request"]["op"] == "submit")
            request(reset, b'"lifecycle"')
            request(scene, b'"lifecycle"')
            request({"op": "maximize", "key": 11, "container": True}, b'{"maximized":10}')
            request({"op": "draw"}, b'"focus":11')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"owner":11')
            for sequence, marker, focus in [(b"\t", b'"target":11', b'"focus":12'),
                                            (b"\t", b'"target":12', b'"focus":11'),
                                            (b"\x1b[<0;21;4M", b'"target":12', b'"focus":12'),
                                            (b"\x1b[<0;21;4m", b'"target":12', b'"focus":12')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, sequence)
                wait(marker)
                wait(b'}\n')
                request({"op": "draw"}, focus)
                wait(b'}\n')
            request({"op": "restore_maximized"}, b'{"restored":10}')
            request({"op": "draw"}, b'"focus":12')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"owner":13')
            send({"op": "poll_interaction", "timeout_ms": 1500})
            time.sleep(0.05)
            os.write(master, b"\t")
            wait(b'"target":12')
            wait(b'}\n')
            request({"op": "draw"}, b'"focus":13')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"a"')
            # A real Escape key restores a maximized field before any binding.
            request({"op": "maximize", "key": 13}, b'{"maximized":13}')
            request({"op": "draw"}, b'"focus":13')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"o"')
            send({"op": "poll_interaction", "timeout_ms": 1500})
            time.sleep(0.05)
            os.write(master, b"\x1b")
            wait(b'"escape"')
            wait(b'"updated"')
            wait(b'}\n')
            request({"op": "maximized"}, b"null")
            request({"op": "draw"}, b'"focus":13')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"a"')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"owner":13')
            # A managed toast over buttons takes a real click on its inline action,
            # dismisses once, and expires on the realtime clock without input.
            toast_scene = {"op": "submit", "root": {"kind": "column", "key": 19, "children": [
                {"kind": "button", "key": 20 + index, "text": f"Button {index} " + "." * 20,
                 "action": 120 + index} for index in range(8)]}}
            request(reset, b'"lifecycle"')
            request(toast_scene, b'"lifecycle"')
            request({"op": "focus", "key": 20}, b"null")
            request({"op": "notify", "title": "Hi", "timeout_ms": 60000,
                     "body": [{"text": "ok", "target": {"action": 7}}]}, b'"id":')
            request({"op": "draw"}, b'"focus":20')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 13, "row": 4}, '"symbol":"▌"'.encode())
            request({"op": "inspect_cell", "column": 15, "row": 6}, b'"target":{"action":7}}')
            for report, marker in [(b"\x1b[<0;16;7M", b'"kind":"updated"'),
                                   (b"\x1b[<0;16;7m", b'"outcome":{"action":7,"kind":"action"}')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(marker)
                wait(b'}\n')
                assert b'"target":null' in output, output
            request({"op": "poll_notification"}, b'"target":{"action":7}}')
            request({"op": "draw"}, b'"focus":20')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 15, "row": 6}, b'"owner":26')
            request({"op": "notify", "body": "brief", "timeout_ms": 300}, b'"id":')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 15, "row": 6}, b'"notification":')
            time.sleep(0.5)
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 15, "row": 6}, b'"owner":26')
            request({"op": "notifications"}, b"[]")
            # Drag a text selection across two opted-in nodes with live SGR mouse reports.
            request(reset, b'"lifecycle"')
            request({"op": "submit", "root": {"kind": "column", "key": 60, "children": [
                {"kind": "rich_text", "key": 61, "selectable": True, "trim_wrap": True,
                 "spans": [{"text": "Alpha", "style": {"bold": True}}, {"text": " beta gamma"}]},
                {"kind": "label", "key": 62, "selectable": True, "text": "Delta epsilon"},
            ]}}, b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            for report, marker in [(b"\x1b[<0;3;1M", b'"target":61'), (b"\x1b[<32;5;2M", b'"target":62'),
                                   (b"\x1b[<0;5;2m", b'"target":62')]:
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(marker)
                wait(b'}\n')
            request({"op": "text_selection"}, b'"text":"pha beta gamma\\nDelt"')
            request({"op": "copy_text_selection"}, b'{"text":"pha beta gamma\\nDelt"}')
            request({"op": "clipboard"}, b'"pha beta gamma\\nDelt"')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 2, "row": 0}, b'"background":260')
            request({"op": "inspect_cell", "column": 4, "row": 1}, b'"background":0')
            # A click elsewhere in the terminal clears the selection.
            for report in (b"\x1b[<0;20;6M", b"\x1b[<0;20;6m"):
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(b'"target":')
                wait(b'}\n')
            request({"op": "text_selection"}, b'{"selection":null}')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 2, "row": 0}, b'"background":0')
            # With screen selection, a live double click selects the label, a triple
            # click its container, and a real Ctrl+C exports it with OSC 52.
            import base64
            request({"op": "set_screen_selection", "enabled": True}, b'{"screen_selection":true}')
            request({"op": "set_clipboard_export", "enabled": True}, b"null")
            for count, selected in [(2, b'"text":"Delta epsilon"'),
                                    (3, b'"text":"Alpha beta gamma\\nDelta epsilon"')]:
                for report in (b"\x1b[<0;3;2M", b"\x1b[<0;3;2m") * (1 if count == 3 else 2):
                    send({"op": "poll_interaction", "timeout_ms": 1500})
                    time.sleep(0.05)
                    os.write(master, report)
                    wait(b'"target":62')
                    wait(b'}\n')
                request({"op": "text_selection"}, selected)
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"background":260')
            request({"op": "inspect_cell", "column": 12, "row": 1}, b'"background":260')
            request({"op": "inspect_cell", "column": 13, "row": 1}, b'"background":0')
            send({"op": "poll_interaction", "timeout_ms": 1500})
            time.sleep(0.05)
            os.write(master, b"\x03")
            wait(b'"outcome":{"kind":"updated"}')
            wait(b'}\n')
            copied = "Alpha beta gamma\nDelta epsilon"
            assert b"\x1b]52;c;" + base64.b64encode(copied.encode()) + b"\x1b\\" in output, output
            request({"op": "clipboard"}, json.dumps(copied).encode())
            request({"op": "set_screen_selection", "enabled": False}, b'{"screen_selection":false}')
            # A bordered chart presentation keeps its plot as the overlay legend hides.
            request(reset, b'"lifecycle"')
            request({"op": "stylesheet", "css": "#plot { border: solid; }"}, b"null")
            presentation = {
                "rows": 8,
                "x": {"min": 0, "max": 1, "ticks": ["0", "1"], "style": {"foreground": 259}},
                "y": {"min": 0, "max": 1, "alignment": "end",
                      "ticks": ["lo", [{"text": "高", "style": {"foreground": 261}}]]},
                "legend": {"position": "top", "width": "uncapped", "height": "uncapped"},
                "datasets": [
                    {"name": "cpu", "kind": "area", "marker": "braille", "style": {"foreground": 263},
                     "points": [{"x": 0, "y": 0.25}, {"x": 1, "y": 0.75}]},
                    {"kind": "line", "marker": {"custom": "*"}, "style": {"foreground": 262},
                     "points": [{"x": -1, "y": 0.5}, {"x": 2, "y": 0.5}]},
                ],
            }
            chart = {"op": "submit", "root": {"kind": "chart", "key": 70, "id": "plot",
                                               "border_title": "Load", "presentation": presentation}}
            request(chart, b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            assert b"cpu" in output and "高".encode() in output, output
            request({"op": "inspect_cell", "column": 1, "row": 1},
                    '"foreground":261,'.encode())
            request({"op": "inspect_cell", "column": 1, "row": 1}, '"symbol":"高"'.encode())
            request({"op": "inspect_cell", "column": 3, "row": 5}, '"symbol":"└"'.encode())
            request({"op": "inspect_cell", "column": 12, "row": 2}, '"symbol":"⣿"'.encode())
            request({"op": "inspect_cell", "column": 14, "row": 2}, b'"foreground":263,')
            request({"op": "inspect_cell", "column": 14, "row": 2}, b'"symbol":"c"')
            request({"op": "inspect_cell", "column": 4, "row": 3}, b'"foreground":262,')
            presentation["legend"] = None
            request(chart, b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 14, "row": 2}, '"symbol":"⢀"'.encode())
            request({"op": "inspect_cell", "column": 11, "row": 3}, b'"symbol":"*"')
            request({"op": "inspect_cell", "column": 5, "row": 4}, '"symbol":"⣿"'.encode())
            request({"op": "stylesheet", "css": ""}, b"null")
            # Explicit color policies restyle, hide and recolor the committed cells.
            scene, stylesheet = color_policy_scene()
            request(reset, b'"lifecycle"')
            request(scene, b'"lifecycle"')
            request(stylesheet, b"null")
            request({"op": "draw"}, b'"focus":3')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"foreground":257,')
            request({"op": "color_policy", "palette": "rgb", "no_color": True}, b'"nocolor":true')
            request({"op": "draw"}, b'"focus":4')
            wait(b'}\n')
            assert b"\x1b[38;2;27;27;27m" in output and b"\x1b[48;2;182;182;182m" in output, output
            request({"op": "inspect_cell", "column": 0, "row": 0, "attributes": True},
                    f'"underline_color":{0x01363636}'.encode())
            request({"op": "inspect_cell", "column": 0, "row": 1}, f'"foreground":{0x01929292},'.encode())
            request({"op": "color_policy", "no_color": True}, b'"ansi":true')
            request({"op": "draw"}, b'"focus":4')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"background":0,')
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"foreground":0,')
            request({"op": "color_policy"}, b'"nocolor":false')
            request({"op": "draw"}, b'"focus":4')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 0}, f'"background":{0x0100ff00},'.encode())
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"H"')
            verify_color_policy_environment(command, stage)
            verify_bidi_environment(command, stage)
            verify_style_transitions(request, wait, output)
            # A live wheel report scrolls an overflowing binding table without moving focus.
            request(reset, b'"lifecycle"')
            request({"op": "submit", "root": {"kind": "column", "key": 60, "children": [
                {"kind": "button", "key": 61, "text": "Go", "action": 2},
                {"kind": "key_panel", "key": 62, "rows": 5, "table": True},
            ]}}, b'"lifecycle"')
            for action, character in enumerate("abcdefg", 71):
                request({"op": "register_binding", "scope": "global", "binding": {
                    "shortcut": {"key": {"character": character}},
                    "label": f"Run {character}", "action": action}}, b"null")
            request({"op": "draw"}, b'"focus":61')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"a"')
            request({"op": "scroll_state", "key": 62}, b'"max_y":2')
            assert b'"y":0' in output, output
            for report in (b"\x1b[<65;5;3M", b"\x1b[<65;5;3M"):
                send({"op": "poll_interaction", "timeout_ms": 1500})
                time.sleep(0.05)
                os.write(master, report)
                wait(b'"target":62')
                wait(b'}\n')
                assert b'"action"' not in output, output
            request({"op": "scroll_state", "key": 62}, b'"y":2')
            request({"op": "draw"}, b'"focus":61')
            wait(b'}\n')
            request({"op": "inspect_cell", "column": 0, "row": 1}, b'"symbol":"c"')
            request({"op": "inspect_cell", "column": 2, "row": 5}, b'"symbol":"R"')
            # Hide the table's global bindings so later checks see only their own.
            for character in "abcdefg":
                request({"op": "set_binding_availability", "scope": "global",
                         "shortcut": {"key": {"character": character}},
                         "availability": "hidden"}, b"null")
        if kind == "fullscreen":
            marker_fixture = Path(__file__).parent / "fixtures" / "subcell-markers.ndjson"
            marker_cases = [step["request"] for step in map(json.loads, marker_fixture.read_text().splitlines())
                            if step["request"]["op"] == "submit"]
            request(marker_cases[0], b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            assert "▀".encode() in output and "⢁".encode() in output
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"background":260')
            request(marker_cases[1], b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            request({"op": "inspect_cell", "column": 1, "row": 0}, b'"background":261')
            request(marker_cases[3], b'"lifecycle"')
            request({"op": "draw"}, b'"snapshot"')
            request({"op": "inspect_cell", "column": 7, "row": 0}, '"symbol":"⢸"'.encode())
            request({"op": "inspect_cell", "column": 8, "row": 0}, '"symbol":"•"'.encode())
            request({"op": "submit", "root": {"kind": "column", "key": 2, "children": [
                {"kind": "header", "key": 1},
                {"kind": "log", "key": 3, "rows": 2, "limit": 8, "follow_tail": True},
            ]}}, b'"lifecycle"')
            request({"op": "route_output", "stream": "stderr", "key": 3}, b"null")
            request({"op": "write_output", "stream": "stderr", "text": "Worker\x1b[7m"},
                    b'{"accepted":true}')
            assert b"Worker" not in output
            request({"op": "draw"}, b'"snapshot"')
            assert b"Worker" in output
            assert b"\x1b[7m" not in output
            request({"op": "inspect_cell", "column": 0, "row": 0}, b'"symbol":"R"')
        if kind == "fullscreen" and backend == "crossterm":
            # Each chained check gets its own budget, so slower hosted
            # runners do not exhaust the shared session deadline part way.
            for check, arguments in (
                (verify_live_tooltip, (master, send, request, wait, output)),
                (verify_live_styled_labels, (master, send, request, wait, output)),
                (verify_live_scroll_motion, (master, send, request, wait, output)),
                (verify_live_loading, (master, send, request, wait, output)),
                (verify_live_component_notifications,
                 (master, slave, process, send, request, wait)),
                (verify_live_command_fuzzy, (master, send, request, wait, output)),
                (verify_live_system_commands, (master, send, request, wait, output)),
                (verify_live_breakpoints, (slave, process, request, wait)),
                (verify_live_structured_list, (master, send, request, wait, output)),
                (verify_live_widget_parts, (master, send, request, wait, output)),
                (verify_live_split_panes, (master, send, request, wait, output)),
                (verify_live_chart_interaction, (master, send, request, wait, output)),
            ):
                with_own_deadline(10, check, *arguments)
            deadline[0] = time.monotonic() + 5
        request({"op": "suspend_terminal"}, b'{"changed":true}')
        os.write(master, b"\x04")
        assert process.wait(timeout=4) == 0, process.stderr.read()
        check_terminal_modes("exit", raw=False)
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_viewport_pointer_exit(master, trace, reported, column, row):
    def mouse(code, x, y, suffix, marker):
        trace.clear()
        os.write(master, f"\x1b[<{code};{x};{y}{suffix}".encode())
        reported(marker)

    targeted = b"outcome: Targeted(1) }"
    outside = b"target: None, outcome: Updated }"
    mouse(35, column, row, "M", targeted)
    assert b"Enter { component: ComponentId { key: 1," in trace, trace
    mouse(35, 1, 1, "M", outside)
    assert b"Leave { component: ComponentId { key: 1," in trace, trace
    mouse(35, column, row, "M", targeted)
    mouse(0, column, row, "M", targeted)
    mouse(0, 1, 1, "m", outside)
    assert b"pointer: Up(Left)" in trace
    assert b"Leave { component: ComponentId { key: 1," in trace, trace
    mouse(0, column, row, "m", targeted)
    assert b"outcome: Action(" not in trace
    trace.clear()


def verify_pty(stage, mode, fail_startup=False):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 24, 0, 0))
        process = subprocess.Popen(
            [stage / "rust-transport", mode], cwd=stage, stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True,
        )
        terminal = bytearray()
        trace = bytearray()
        deadline = time.monotonic() + 12

        def rendered(marker):
            wait_for(master, terminal, marker, deadline)

        def reported(marker):
            wait_for(process.stderr.fileno(), trace, marker, deadline)

        if mode == "inline":
            rendered(b"\x1b[6n")
            if fail_startup:
                assert process.wait(timeout=6) != 0
                assert termios.tcgetattr(slave) == before
                assert b"cursor position" in process.stderr.read()
                return
            os.write(master, b"\x1b[9;1R")

        rendered(b"Termite view")
        if mode == "fixed":
            rendered(b"\x1b[4;5H")
            reported(b'"area":{"x":4,"y":2,"width":12,"height":3}')
            verify_viewport_pointer_exit(master, trace, reported, 5, 3)
            os.write(master, b"\x1b[<0;1;1M\x1b[<0;5;3M\x1b[<0;5;3m")
            reported(b"column: 0, row: 0")
            reported(b"outcome: Targeted(1)")
            reported(b"outcome: Action(1)")
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 4, 10, 0, 0))
            os.kill(process.pid, signal.SIGWINCH)
            reported(b"Resized(Size { columns: 6, rows: 2 })")
        else:
            reported(b'"area":{"x":0,"y":8,"width":24,"height":3}')
            os.write(master, b"ll")
            rendered(b"inserted")
            reported(b'"area":{"x":0,"y":9,"width":24,"height":3}')
            rendered(b"\x1b[12;1H\r\n")
            verify_viewport_pointer_exit(master, trace, reported, 1, 10)
            os.write(master, b"\x1b[<0;1;10M\x1b[<0;1;10m")
            reported(b"column: 0, row: 0")
            reported(b"outcome: Targeted(1)")
            reported(b"outcome: Action(1)")
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 10, 20, 0, 0))
            os.kill(process.pid, signal.SIGWINCH)
            reported(b"Resized(Size { columns: 20, rows: 3 })")
        os.write(master, b"\x1b")
        rendered(b"\x1b[?1000l")
        assert process.wait(timeout=5) == 0
        assert trace.count(b"outcome: Action(1)") == 1, trace
        assert re.search(rb"pointer: Up\(Left\)[^\n]*outcome: Action\(1\)", trace), trace
        assert b"\x1b[?1049" not in terminal
        assert b"\x1b[2J" not in terminal
        assert termios.tcgetattr(slave) == before
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_optional_backend(binary, backend, pointer_shapes=False):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 48, 0, 0))
        process = subprocess.Popen(
            [binary, "fullscreen", backend, *(["pointer-shapes"] if pointer_shapes else [])],
            stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True,
        )
        deadline = time.monotonic() + 12
        terminal, trace = bytearray(), bytearray()
        wait_for(master, terminal, b"Termite view", deadline)
        wait_for(process.stderr.fileno(), trace, f'"backend":"{backend}"'.encode(), deadline)
        if backend == "crossterm":
            wait_for(process.stderr.fileno(), trace, b'"scrolling_regions":true', deadline)
            os.write(master, b"s")
            wait_for(master, terminal, b"\x1b[2;4r\x1b[1S\x1b[r", deadline)
        os.write(master, b"\r")
        wait_for(process.stderr.fileno(), trace, b"Action(1)", deadline)
        trace.clear()
        os.write(master, b"\x1b[<0;2;1M\x1b[<0;2;1m")
        wait_for(process.stderr.fileno(), trace, b"outcome: Action(1)", deadline)
        assert re.search(rb"pointer: Down\(Left\)[^\n]*outcome: Targeted\(1\)", trace), (backend, trace)
        assert re.search(rb"pointer: Up\(Left\)[^\n]*outcome: Action\(1\)", trace), (backend, trace)
        if backend == "crossterm":
            os.write(master, b"\x1b[<35;2;1M")
            wait_for(process.stderr.fileno(), trace, b"pointer: Move", deadline)
        if pointer_shapes:
            wait_for(master, terminal, b"\x1b]22;>pointer\x1b\\", deadline)
        os.write(master, b"w")
        wait_for(master, terminal, "界X".encode(), deadline)
        wait_for(process.stderr.fileno(), trace, b"key: Character('w')", deadline)
        assert trace.count(b"outcome: Action(1)") == 1, (backend, trace)
        if pointer_shapes:
            wait_for(master, terminal, b"\x1b]22;=crosshair\x1b\\", deadline)
        os.write(master, b"w")
        wait_for(master, terminal, b"Z  ", deadline)
        os.write(master, b"\x1b")
        wait_for(master, terminal, b"\x1b[?1049l", deadline)
        if pointer_shapes:
            assert terminal.count(b"\x1b]22;>pointer\x1b\\") == 1
            assert terminal.count(b"\x1b]22;=crosshair\x1b\\") == 1
            assert terminal.count(b"\x1b]22;<\x1b\\") == 1
            assert terminal.index(b"\x1b]22;<\x1b\\") < terminal.index(b"\x1b[?1049l")
        else:
            assert b"\x1b]22;" not in terminal
        assert process.wait(timeout=5) == 0, process.stderr.read()
        assert termios.tcgetattr(slave) == before
        print(f"{backend}: fullscreen frame, wide-cell clearing, button clicks, input, and restoration verified")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_live_inspect_mode(command, stage):
    """TERMITE_DEVTOOLS=1 starts the inspector; F12 and the mouse drive inspect mode in a real terminal."""
    import tempfile
    import threading
    import urllib.request

    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    url_file = Path(tempfile.mkdtemp()) / "devtools-url"
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 30, 0, 0))
        options = {"version": 1, "options": {
            "backend": "crossterm", "viewport": {"kind": "fullscreen"},
            "input": {"mouse": True, "focus": True},
        }}
        environment = os.environ.copy()
        environment.pop("NO_COLOR", None)
        environment["TERMITE_DEVTOOLS"] = "1"
        environment["TERMITE_DEVTOOLS_URL_FILE"] = str(url_file)
        process = subprocess.Popen(
            [*command, json.dumps(options)], cwd=stage, stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True, env=environment,
        )
        output = bytearray()
        deadline = time.monotonic() + 20

        def wait(marker):
            wait_for(master, output, marker, deadline)

        def send(payload):
            output.clear()
            os.write(master, json.dumps(payload).encode() + b"\n")

        def request(payload, marker):
            send(payload)
            wait(marker)

        def report(payload, marker, terminal):
            # Requests and terminal reports share the PTY, so report only while the poll waits.
            send({"op": "poll_interaction", "timeout_ms": 3000})
            time.sleep(0.2)
            os.write(master, terminal)
            wait(marker)

        wait(b"\x1b[?25l")
        request({"op": "devtools_status"}, b'"active":true')
        wait(b"}\n")
        serving = b'"server":true' in output
        request({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
            {"kind": "label", "key": 2, "text": "Title"},
            {"kind": "button", "key": 3, "id": "save", "classes": ["primary"], "text": "Save", "action": 7},
        ]}}, b'"lifecycle"')
        request({"op": "draw"}, b'"snapshot"')
        wait(b"}\n")
        assert b"Inspect" not in output, output

        # F12 (CSI 24 ~) enters inspect mode; the banner names the exit key.
        report(None, b'"function":12', b"\x1b[24~")
        wait(b'"outcome":{"kind":"updated"}')
        request({"op": "devtools_status"}, b'"inspect_mode":true')
        request({"op": "draw"}, b'"snapshot"')
        assert b"Inspect mode (F12 exits)" in output, output
        wait(b"}\n")

        # Pointing at the button outlines it and names it in a label below.
        report(None, b'"target":3', b"\x1b[<35;3;2M")
        request({"op": "draw"}, b'"snapshot"')
        assert b"button#save.primary key=3" in output, output
        wait(b"}\n")
        request({"op": "inspect_cell", "column": 0, "row": 1}, b'"background":269')

        # A click selects the component instead of pressing the button.
        report(None, b'"pointer":{"down":"left"}', b"\x1b[<0;3;2M")
        wait(b'"outcome":{"kind":"updated"}')
        report(None, b'"pointer":{"up":"left"}', b"\x1b[<0;3;2m")
        wait(b'"outcome":{"kind":"updated"}')
        request({"op": "devtools_status"}, b'"selected":3')
        request({"op": "devtools_events", "kinds": ["action"]}, b'"events":[]')

        # F12 again leaves inspect mode; the selection outline stays until cleared.
        report(None, b'"function":12', b"\x1b[24~")
        request({"op": "devtools_status"}, b'"inspect_mode":false')
        request({"op": "devtools_select", "key": None}, b'"selected":null')
        request({"op": "draw"}, b'"snapshot"')
        wait(b"}\n")
        request({"op": "inspect_cell", "column": 0, "row": 1}, b'"background":0')

        if serving:
            # The URL file is private to the user and the page is served on loopback.
            url = url_file.read_text().strip()
            assert re.fullmatch(r"http://127\.0\.0\.1:\d+/#[0-9a-f]{48}", url), url
            assert url_file.stat().st_mode & 0o077 == 0
            origin, token = url.split("/#")
            with urllib.request.urlopen(origin + "/") as page:
                assert b"Termite devtools" in page.read()
            replies = []

            def call():
                api = urllib.request.Request(origin + "/api", method="POST",
                                             data=b'{"op":"devtools_tree"}',
                                             headers={"Origin": origin, "X-Termite-Token": token})
                with urllib.request.urlopen(api, timeout=10) as reply:
                    replies.append(json.loads(reply.read()))

            caller = threading.Thread(target=call)
            caller.start()
            # The session answers inspector requests while it waits for input.
            request({"op": "poll_interaction", "timeout_ms": 1500}, b"null")
            caller.join(timeout=10)
            assert replies and replies[0]["ok"]["nodes"][2]["id"] == "save", replies
        else:
            assert not url_file.exists()

        request({"op": "devtools_stop"}, b'"stopped":true')
        request({"op": "suspend_terminal"}, b'{"changed":true}')
        os.write(master, b"\x04")
        assert process.wait(timeout=4) == 0, process.stderr.read()
        assert termios.tcgetattr(slave) == before
        print(f"{command[-1]}: inspect mode from TERMITE_DEVTOOLS, F12 toggle, pointer label, "
              f"click selection{' and the local inspector server' if serving else ''} verified")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_abi():
    import ctypes as ct
    import json
    from termite_tui import CAP_TRANSPORT_OPTIONS, _load

    native = _load()
    assert native.termite_abi_version() >> 16 == 1
    assert native.termite_abi_version() & 0xFFFF >= 4
    assert native.termite_capabilities() & CAP_TRANSPORT_OPTIONS
    handle = ct.c_uint64(123)
    document = json.dumps({
        "version": 1,
        "options": {"backend": "memory", "viewport": {"kind": "fullscreen"}},
    }).encode()
    assert native.termite_open_with_options(document, len(document), ct.byref(handle)) == 10
    assert handle.value == 0

    # Rejecting a profile must leave the original ABI 1.0 constructor usable.
    assert native.termite_open(1, 9, 4, ct.byref(handle)) == 0
    assert handle.value != 0
    assert native.termite_close(handle) == 0

    assert native.termite_open_with_options(b"\xff", 1, ct.byref(handle)) == 9
    assert handle.value == 0


def verify_live_images(command, stage):
    """Forced image protocols reach a live terminal and are replaced, withdrawn and deleted."""
    import base64
    quadrants = base64.b64encode(
        (Path(__file__).resolve().parent.parent / "crates/termite/tests/images/quadrants.png")
        .read_bytes()).decode()
    master, slave = pty.openpty()
    process = None
    try:
        # 20x6 cells of 8x16 pixels.
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 20, 160, 96))
        options = {"version": 1, "options": {"backend": "crossterm", "viewport": {"kind": "fullscreen"}}}
        environment = os.environ.copy()
        environment.pop("TERMITE_IMAGE_PROTOCOL", None)
        environment.update(TERM="xterm-256color", TERM_PROGRAM="termite-test")
        for name in ("KITTY_WINDOW_ID", "TMUX", "LC_TERMINAL"):
            environment.pop(name, None)
        process = subprocess.Popen(
            [*command, json.dumps(options)], cwd=stage, stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True, env=environment,
        )
        output = bytearray()
        deadline = time.monotonic() + 20

        def request(payload, marker):
            nonlocal deadline
            deadline = max(deadline, time.monotonic() + 5)
            output.clear()
            os.write(master, json.dumps(payload).encode() + b"\n")
            wait_for(master, output, marker, deadline)

        def draw():
            request({"op": "draw"}, b'"snapshot"')
            wait_for(master, output, b"}\n", deadline)
            return bytes(output)

        kitty = re.compile(rb"\x1b_Ga=T,f=32,s=(\d+),v=(\d+),i=(\d+),c=(\d+),r=(\d+),C=1,q=2")
        wait_for(master, output, b"\x1b[?25l", deadline)
        # The first poll installs the resize handler.
        request({"op": "poll_interaction", "timeout_ms": 0}, b"null")
        image = {"kind": "image", "key": 2, "data": quadrants, "rows": 4, "alt": "quadrants"}
        request({"op": "submit", "root": {"kind": "column", "key": 1, "children": [
            {"kind": "label", "key": 3, "text": "Image"}, image]}}, b'"lifecycle"')
        request({"op": "image_options"}, b'"detected":"cells"')
        painted = draw()
        assert b"\x1b_G" not in painted and b"1337;File" not in painted, painted
        assert "▀".encode() in painted or "█".encode() in painted

        request({"op": "image_options", "protocol": "kitty"}, b'"protocol":"kitty"')
        painted = draw()
        placements = kitty.findall(painted)
        assert placements == [(b"160", b"64", b"1", b"20", b"4")], painted[:200]
        # The image follows its cells: one row down, at the first column.
        assert b"\x1b[2;1H\x1b_Ga=T" in painted
        assert painted.endswith(b"}\n")
        # An unchanged frame does not send the image again.
        assert b"\x1b_G" not in draw()
        request({"op": "widget_state", "key": 2}, b'"graphics":true')

        # A tooltip over one cell withdraws the image; dismissing it shows a new one.
        request({"op": "show_overlay", "id": 90, "overlay": "tooltip",
                 "bounds": {"x": 3, "y": 2, "width": 2, "height": 1}, "text": "OK", "style": {}},
                b"null")
        covered = draw()
        assert b"\x1b_Ga=d,d=I,i=1,q=2\x1b\\" in covered and not kitty.search(covered), covered[:300]
        request({"op": "widget_state", "key": 2}, b'"covered":true')
        request({"op": "dismiss_overlay", "id": 90}, b'"removed":true')
        assert [match[2] for match in kitty.findall(draw())] == [b"2"]

        # Resizing re-places the image at the new size.
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 10, 80, 96))
        os.killpg(process.pid, signal.SIGWINCH)
        request({"op": "poll_interaction", "timeout_ms": 2000}, b'"resized"')
        resized = draw()
        assert b"\x1b_Ga=d,d=I,i=2,q=2\x1b\\" in resized
        assert kitty.findall(resized) == [(b"80", b"64", b"3", b"10", b"4")], resized[:300]

        # iTerm2 images replace the Kitty image without moving the cursor.
        request({"op": "image_options", "protocol": "iterm2"}, b'"protocol":"iterm2"')
        switched = draw()
        assert b"\x1b_Ga=d,d=I,i=3,q=2\x1b\\" in switched
        assert re.search(rb"\x1b\[2;1H\x1b\]1337;File=inline=1;size=\d+;width=10;height=4;"
                         rb"preserveAspectRatio=0;doNotMoveCursor=1:iVBORw0KGgo", switched), switched[:300]

        # Sixel: leaving iTerm2 clears the screen so the cells under it repaint.
        request({"op": "image_options", "protocol": "sixel"}, b'"protocol":"sixel"')
        sixel = draw()
        clear = sixel.find(b"\x1b[2J")
        start = sixel.find(b"\x1bP0;1;0q\"1;1;80;64")
        assert 0 <= clear < sixel.find("Image".encode()) < start, sixel[:300]
        assert b"\x1b\\" in sixel[start:]

        # Back to cells: no graphics, and the screen is repainted from cells.
        request({"op": "image_options", "protocol": "cells"}, b'"protocol":"cells"')
        cells = draw()
        assert b"\x1b[2J" in cells and b"\x1bP" not in cells and b"\x1b_G" not in cells

        # Suspension deletes Kitty images; resuming draws them again.
        request({"op": "image_options", "protocol": "kitty"}, b'"protocol":"kitty"')
        assert len(kitty.findall(draw())) == 1
        request({"op": "suspend_terminal"}, b'{"changed":true}')
        assert b"\x1b_Ga=d,d=I,i=4,q=2\x1b\\" in output
        request({"op": "resume_terminal"}, b'{"changed":true}')
        resumed = bytes(output)
        assert [match[2] for match in kitty.findall(resumed + draw())] == [b"5"]
        # Suspending again deletes the image still shown.
        request({"op": "suspend_terminal"}, b'{"changed":true}')
        assert b"\x1b_Ga=d,d=I,i=5,q=2\x1b\\" in output
        os.write(master, b"\x04")
        assert process.wait(timeout=10) == 0, process.stderr.read()
    finally:
        if process and process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)
        os.close(slave)


def drain(fd, transcript, quiet=0.05):
    """Read whatever the terminal has written until it stays quiet briefly."""
    import select
    while select.select([fd], [], [], quiet)[0]:
        try:
            chunk = os.read(fd, 65536)
        except OSError:
            return
        if not chunk:
            return
        transcript.extend(chunk)


def verify_live_series(binary):
    """Each live append rewrites only cells inside the chart and sparkline.

    The `live` example appends one point per series and tick with a frozen
    clock and headline. After the first full paint, every frame may move the
    cursor only into the rows of the chart and sparkline, and stays a small
    fraction of the first frame's bytes.
    """
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 62, 0, 0))
        process = subprocess.Popen(
            [binary, "--frozen", "--pushes", "40"], stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True,
        )
        terminal = bytearray()
        trace = bytearray()
        deadline = time.monotonic() + 30

        def reported(marker):
            # Keep reading the terminal so a full PTY buffer never blocks the app.
            import select
            error = process.stderr.fileno()
            while marker not in trace:
                wait = deadline - time.monotonic()
                ready = select.select([error, master], [], [], max(wait, 0))[0] if wait > 0 else []
                assert ready, f"missing {marker!r}: {bytes(trace[-200:])!r}"
                if master in ready:
                    terminal.extend(os.read(master, 65536))
                if error in ready:
                    chunk = os.read(error, 65536)
                    assert chunk, f"exited before {marker!r}: {bytes(trace)!r}"
                    trace.extend(chunk)

        reported(b"regions ")
        reported(b"\n")
        regions = re.search(rb"chart=Some\(Rect \{ x: \d+, y: (\d+), width: \d+, height: (\d+) \}\) "
                            rb"spark=Some\(Rect \{ x: \d+, y: (\d+), width: \d+, height: (\d+) \}\)", trace)
        assert regions, trace
        chart_y, chart_h, spark_y, spark_h = map(int, regions.groups())
        allowed = set(range(chart_y, chart_y + chart_h)) | set(range(spark_y, spark_y + spark_h))
        reported(b"drawn 0\n")
        drain(master, terminal)
        first = len(terminal)
        assert b"Live metrics" in terminal, terminal[-300:]
        sizes = []
        mark = first
        for tick in range(1, 41):
            # Frame bytes reach the terminal before the tick is reported.
            reported(f"drawn {tick}\n".encode())
            drain(master, terminal)
            frame = bytes(terminal[mark:])
            mark = len(terminal)
            rows = {int(row) - 1 for row in re.findall(rb"\x1b\[(\d+);\d+H", frame)}
            assert rows <= allowed, (tick, sorted(rows - allowed), frame[:200])
            sizes.append(len(frame))
        assert process.wait(timeout=10) == 0, process.stderr.read()
        assert max(sizes) * 3 < first, (first, sizes)
        assert sum(size > 0 for size in sizes) >= 30, sizes
        assert termios.tcgetattr(slave) == before
        print(f"Live series: first frame {first} bytes, appends at most {max(sizes)} bytes, "
              f"all inside rows {min(allowed)}-{max(allowed)}")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_system_monitor(binary):
    """The system monitor samples the live clock, collapses panels and quits on `q`.

    A wide PTY runs `--ticks 3`: the first frame paints every panel, each new
    second is reported on standard error, and the later frames are much
    smaller than the first because appends and rebuilds repaint only changed
    cells. A narrow PTY hides the side panels, and `q` exits cleanly.
    """
    import select

    def run(size, arguments, until, keys=b""):
        master, slave = pty.openpty()
        before = termios.tcgetattr(slave)
        process = None
        try:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", size[1], size[0], 0, 0))
            process = subprocess.Popen(
                [binary, *arguments], stdin=slave, stdout=slave,
                stderr=subprocess.PIPE, start_new_session=True,
            )
            terminal, trace, frames = bytearray(), bytearray(), []
            deadline = time.monotonic() + 30
            while until not in (trace if until.startswith(b"tick") else terminal):
                wait = deadline - time.monotonic()
                assert wait > 0, f"missing {until!r}: {bytes(trace)!r} {bytes(terminal[-300:])!r}"
                error = process.stderr.fileno()
                ready = select.select([error, master], [], [], wait)[0]
                if master in ready:
                    terminal.extend(os.read(master, 65536))
                if error in ready:
                    chunk = os.read(error, 65536)
                    assert chunk, f"exited before {until!r}: {bytes(trace)!r}"
                    trace.extend(chunk)
                    frames.append(len(terminal))
            drain(master, terminal)
            if keys:
                os.write(master, keys)
            while process.poll() is None and time.monotonic() < deadline:
                drain(master, terminal)
            assert process.wait(timeout=10) == 0, process.stderr.read()
            assert termios.tcgetattr(slave) == before
            return bytes(terminal), frames
        finally:
            if process is not None:
                if process.poll() is None:
                    process.kill()
                    process.wait()
                process.stderr.close()
            os.close(master)
            os.close(slave)

    terminal, ticks = run((120, 44), ["--ticks", "3"], b"tick 3\n")
    for text in ("termite sysmon", "Per-core load", "Processes", "alert 90%", "link 100 MB/s"):
        assert text.encode() in terminal, (text, terminal[:400])
    first = ticks[0]
    later = [b - a for a, b in zip(ticks, ticks[1:] + [len(terminal)])]
    assert max(later) * 2 < first, (first, later)
    terminal, _ = run((72, 32), [], b"termite sysmon", keys=b"q")
    assert b"Per-core load" not in terminal and b"Processes" in terminal, terminal[:400]
    print(f"System monitor: first frame {first} bytes, later seconds at most {max(later)} bytes; "
          "narrow layout and q verified")


def verify_immediate_demo(binary):
    """The immediate-mode demo redraws every frame but writes only changed cells.

    A PTY runs `--frames 6`: the demo draws the whole screen each frame with
    `ImmediateTerminal::draw` and reports each frame on standard error. The
    first frame paints every panel; the animation frames after it repaint
    only the scrolling plots. A second run pauses the simulation, moves the
    list selection (a whole-screen redraw that changes two rows, so it must
    write a small fraction of the first frame), switches to the Processes
    tab with the Right arrow (its table is a retained node drawn into the
    frame), and `q` exits with the terminal modes restored. An inline run
    draws in a 12-row viewport without the alternate screen.
    """
    import select

    def run(arguments, until, keys=()):
        master, slave = pty.openpty()
        before = termios.tcgetattr(slave)
        process = None
        try:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
            process = subprocess.Popen(
                [binary, *arguments], stdin=slave, stdout=slave,
                stderr=subprocess.PIPE, start_new_session=True,
            )
            terminal, trace, frames = bytearray(), bytearray(), []
            deadline = time.monotonic() + 30
            answered = 0
            while until not in (trace if until.startswith(b"frame") else terminal):
                wait = deadline - time.monotonic()
                assert wait > 0, f"missing {until!r}: {bytes(trace)!r} {bytes(terminal[-300:])!r}"
                error = process.stderr.fileno()
                ready = select.select([error, master], [], [], wait)[0]
                if master in ready:
                    terminal.extend(os.read(master, 65536))
                    # An inline viewport asks where the cursor is: answer
                    # as a terminal would, with the cursor at the top left.
                    while terminal.count(b"\x1b[6n") > answered:
                        os.write(master, b"\x1b[1;1R")
                        answered += 1
                if error in ready:
                    chunk = os.read(error, 65536)
                    assert chunk, f"exited before {until!r}: {bytes(trace)!r}"
                    trace.extend(chunk)
                    frames.append(len(terminal))
            drain(master, terminal)
            for key, marker in keys:
                start = len(terminal)
                frames.append(start)
                os.write(master, key)
                while marker is not None and marker not in terminal[start:]:
                    wait = deadline - time.monotonic()
                    assert wait > 0, f"missing {marker!r} after {key!r}: {bytes(terminal[-300:])!r}"
                    if select.select([master], [], [], wait)[0]:
                        terminal.extend(os.read(master, 65536))
                drain(master, terminal, quiet=0.5)
            while process.poll() is None and time.monotonic() < deadline:
                drain(master, terminal)
            assert process.wait(timeout=10) == 0, process.stderr.read()
            assert termios.tcgetattr(slave) == before
            return bytes(terminal), frames
        finally:
            if process is not None:
                if process.poll() is None:
                    process.kill()
                    process.wait()
                process.stderr.close()
            os.close(master)
            os.close(slave)

    terminal, frames = run(["--frames", "6"], b"frame 7\n")
    for text in ("Dashboard", "Resources", "Throughput", "Services", "Latency (ms)", "q quit"):
        assert text.encode() in terminal, (text, terminal[:400])
    # Each stderr report marks where a frame's output ended (the PTY may
    # deliver a frame's bytes just after its report, so compare loosely).
    sizes = [b - a for a, b in zip([0] + frames, frames + [len(terminal)])]
    first, later = max(sizes[:2]), sizes[2:]
    assert later and max(later) < first, (first, sizes)
    assert b"\x1b[?1049h" in terminal, "fullscreen uses the alternate screen"
    # An inline viewport draws the same frames below the prompt, without
    # the alternate screen.
    inline, _ = run(["--inline", "12", "--frames", "2"], b"frame 3\n")
    assert b"\x1b[?1049h" not in inline, inline[:200]
    assert b"Throughput" in inline and b"q quit" in inline, inline[:400]
    # Pause, then move the selection from `api` to `search`: only the two
    # list rows change, so the redraw writes a small fraction of the screen.
    terminal, marks = run([], b"Resources", keys=[
        (b" ", None), (b"\x1b[B", "▶ ".encode()), (b"\x1b[C", b"PID"), (b"q", None),
    ])
    selection = marks[2] - marks[1]
    assert 0 < selection * 10 < marks[0], (selection, marks)
    assert b"Memory" in terminal and b"storage" in terminal, terminal[-400:]
    print(f"Immediate demo: first frame {first} bytes, animation frames at most {max(later)} "
          f"bytes, a selection change {selection} bytes; tab switch, retained table and q verified")


def verify_python_app(library):
    """`examples/python/app_counter.py` counts with `+` and quits on `q` in a real PTY.

    The app layer owns the loop: it opens a fullscreen crossterm session,
    draws each change, dispatches the `+` binding to `action_increment`
    (whose reactive watcher updates the label with one keyed update), and
    `q` runs `action_quit`, after which the terminal modes are restored.
    """
    root = Path(__file__).resolve().parents[1]
    environment = dict(os.environ, TERMITE_LIBRARY=str(library),
                       PYTHONPATH=str(root / "bindings" / "python"))
    verify_counter_app([sys.executable, str(root / "examples" / "python" / "app_counter.py")],
                       environment, "Python app counter")


def verify_go_app(binary):
    """`bindings/go/examples/app_counter` (the idiomatic Go layer) in a real PTY.

    `tui.App.Run` owns the loop on its goroutine and draws each change; the
    `+` binding arrives on the Events channel as an Action, the handler
    repaints the label with one keyed update, and the `quit` binding ends
    Run, after which Close restores the terminal modes.
    """
    verify_counter_app([str(binary)], dict(os.environ), "Go app counter")


def verify_go_ui_app(binary):
    """`bindings/go/examples/ui_counter` (the Go component layer) in a real PTY.

    `ui.Run` owns the loop, the `+` binding runs the increment action, the
    reactive count repaints the label with one keyed update, and the `quit`
    action ends Run, which restores the terminal modes.
    """
    verify_counter_app([str(binary)], dict(os.environ), "Go ui counter")


def verify_counter_app(command, environment, name):
    """A counter app counts with `+`, repaints one cell and quits on `q` in a PTY."""
    import select

    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 40, 0, 0))
        process = subprocess.Popen(
            command, stdin=slave, stdout=slave, stderr=subprocess.PIPE, start_new_session=True,
            env=environment,
        )
        terminal = bytearray()
        deadline = time.monotonic() + 30

        def screen_shows(pattern):
            while not re.search(pattern, bytes(terminal)):
                wait = deadline - time.monotonic()
                assert wait > 0 and process.poll() is None, (
                    f"missing {pattern!r}: {bytes(terminal[-400:])!r} "
                    f"{process.stderr.read() if process.poll() is not None else b''!r}")
                if select.select([master], [], [], wait)[0]:
                    terminal.extend(os.read(master, 65536))

        screen_shows(rb"q Quit")
        screen_shows(rb"\x1b\[1;1H(\x1b\[[0-9;]*m)*0")
        os.write(master, b"+")
        screen_shows(rb"(\x1b\[[0-9;]*m)*1")
        mark = len(terminal)
        os.write(master, b"+")
        while b"2" not in terminal[mark:]:
            wait = deadline - time.monotonic()
            assert wait > 0, f"the count never reached 2: {bytes(terminal[mark:])!r}"
            if select.select([master], [], [], wait)[0]:
                terminal.extend(os.read(master, 65536))
        second = bytes(terminal[mark:])
        os.write(master, b"q")
        while process.poll() is None and time.monotonic() < deadline:
            drain(master, terminal)
        assert process.wait(timeout=10) == 0, process.stderr.read()
        assert termios.tcgetattr(slave) == before
        # The second press repaints only the changed label cell, not the scene.
        assert len(second) < 200, second
        print(f"{name}: + + q in a PTY; the second press wrote {len(second)} bytes")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def render_cursor_addressed(data, rows, columns):
    """Replay a full-screen renderer's output (cursor moves, erases, text) onto a grid.

    Enough of a terminal for frames that position the cursor before writing:
    CUP, CR/LF, ED 2, EL and text; colours and other sequences are skipped.
    Returns the rows joined by newlines.
    """
    grid = [[" "] * columns for _ in range(rows)]
    row = column = 0
    text = data.decode("utf-8", "replace")
    index = 0
    sequence = re.compile(r"\x1b(?:\[([0-9;?]*)([ -/]*[@-~])|\][^\x07\x1b]*(?:\x07|\x1b\\)|[()][0-9A-Za-z]|.)")
    while index < len(text):
        character = text[index]
        if character == "\x1b":
            match = sequence.match(text, index)
            if match is None:
                break
            index = match.end()
            final = match.group(2)
            parameters = [int(part) if part.isdigit() else 0
                          for part in (match.group(1) or "").replace("?", "").split(";")]
            if final in ("H", "f"):
                row = max(1, parameters[0] if parameters and parameters[0] else 1) - 1
                column = max(1, parameters[1] if len(parameters) > 1 and parameters[1] else 1) - 1
            elif final == "J" and parameters and parameters[0] == 2:
                grid = [[" "] * columns for _ in range(rows)]
            elif final == "K" and row < rows:
                mode = parameters[0] if parameters else 0
                span = range(column, columns) if mode == 0 else \
                    range(0, column + 1) if mode == 1 else range(columns)
                for cell in span:
                    grid[row][cell] = " "
            elif final == "G":
                column = max(1, parameters[0] if parameters and parameters[0] else 1) - 1
            elif final == "C":
                column += parameters[0] if parameters and parameters[0] else 1
            continue
        index += 1
        if character == "\r":
            column = 0
        elif character == "\n":
            row = min(rows - 1, row + 1)
        elif character >= " " and row < rows and column < columns:
            grid[row][column] = character
            column += 1
    return "\n".join("".join(line) for line in grid)


def verify_python_weather(library):
    """`examples/python/app_weather.py` runs on asyncio in a real PTY.

    `App.run()` drives the app with `asyncio.run`: the loop waits on the
    session's wait handle (`add_reader`), so typed keys arrive without
    polling. Each keystroke starts an exclusive async worker that sleeps
    (the simulated request); typing again cancels the request in flight, so
    only the final city is shown with a count of cancelled requests. Ctrl+Q
    exits and the terminal modes are restored.
    """
    import select

    root = Path(__file__).resolve().parents[1]
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 12, 70, 0, 0))
        environment = dict(os.environ, TERMITE_LIBRARY=str(library),
                           PYTHONPATH=str(root / "bindings" / "python"),
                           TERMITE_WEATHER_DELAY="1.0")
        process = subprocess.Popen(
            [sys.executable, str(root / "examples" / "python" / "app_weather.py")],
            stdin=slave, stdout=slave, stderr=subprocess.PIPE, start_new_session=True,
            env=environment,
        )
        terminal = bytearray()
        deadline = time.monotonic() + 30

        def screen():
            return render_cursor_addressed(bytes(terminal), 12, 70)

        def screen_shows(pattern):
            while not re.search(pattern, screen()):
                wait = deadline - time.monotonic()
                assert wait > 0 and process.poll() is None, (
                    f"missing {pattern!r}:\n{screen()}\n"
                    f"{process.stderr.read() if process.poll() is not None else b''!r}")
                if select.select([master], [], [], wait)[0]:
                    terminal.extend(os.read(master, 65536))

        screen_shows(r"Ctrl\+q Quit")
        screen_shows(r"Type a city name")
        started = time.monotonic()
        for character in b"Lisbon":
            os.write(master, bytes([character]))
            time.sleep(0.05)
        screen_shows(r"Fetching the weather for Lisbon\.\.\.")
        fetching = time.monotonic() - started
        screen_shows(r"Updated; [0-9]+ earlier requests cancelled")
        elapsed = time.monotonic() - started
        frame = screen()
        assert re.search(r"Lisbon: [A-Za-z ]+, -?[0-9]+ C, wind [0-9]+ km/h", frame), frame
        cancelled = int(re.search(r"Updated; ([0-9]+) earlier", frame).group(1))
        # Six keystrokes start six requests; at most the last one completes.
        assert 1 <= cancelled <= 5, frame
        assert elapsed < 10, elapsed
        os.write(master, b"\x11")  # Ctrl+Q
        while process.poll() is None and time.monotonic() < deadline:
            drain(master, terminal)
        assert process.wait(timeout=10) == 0, process.stderr.read()
        assert termios.tcgetattr(slave) == before
        print(f"Python weather app: typed Lisbon in a PTY; the last request started after "
              f"{fetching * 1000:.0f} ms, {cancelled} stale requests were cancelled, the result "
              f"arrived after {elapsed * 1000:.0f} ms and Ctrl+Q restored the terminal")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


def verify_async_dashboard(binary):
    """The Tokio dashboard repaints as its tasks post responses and quits on `q`.

    The UI loop awaits `next_event`: posted responses from the fetch tasks
    and terminal input (seen through the session's watcher thread) both
    resume it, so every service reports a latency and `q` exits promptly.
    """
    import select

    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        process = subprocess.Popen([binary], stdin=slave, stdout=slave, stderr=subprocess.PIPE,
                                   start_new_session=True)
        terminal = bytearray()
        deadline = time.monotonic() + 30
        # The first response writes the whole status line (row 18); later
        # responses repaint only the digits that changed on that row.
        def responded():
            text = re.sub(rb"\x1b\[[0-9;?]*[A-Za-z]", b"", bytes(terminal))
            return b"api " in text and b" ms" in text and terminal.count(b"\x1b[18;") >= 20
        while not responded():
            wait = deadline - time.monotonic()
            assert wait > 0, bytes(terminal[-400:])
            if select.select([master], [], [], wait)[0]:
                terminal.extend(os.read(master, 65536))
        started = time.monotonic()
        os.write(master, b"q")
        while process.poll() is None and time.monotonic() < started + 10:
            drain(master, terminal)
        elapsed = time.monotonic() - started
        assert process.wait(timeout=10) == 0, process.stderr.read()
        assert elapsed < 5, elapsed
        assert termios.tcgetattr(slave) == before
        repaints = terminal.count(b"\x1b[18;")
        print(f"Async dashboard: {repaints} status repaints from posted responses; q exited "
              f"after {elapsed * 1000:.0f} ms with terminal modes restored")
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


if __name__ == "__main__" and sys.argv[1] == "--python-app":
    # python3 tests/verify_transport.py --python-app target/debug/libtermite_ffi.so
    verify_python_app(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--go-app":
    # python3 tests/verify_transport.py --go-app target/debug/go-app-counter
    verify_go_app(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--go-ui-app":
    # python3 tests/verify_transport.py --go-ui-app target/debug/go-ui-counter
    verify_go_ui_app(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--python-weather":
    # python3 tests/verify_transport.py --python-weather target/debug/libtermite_ffi.so
    verify_python_weather(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--async-dashboard":
    # python3 tests/verify_transport.py --async-dashboard target/debug/examples/async_dashboard
    verify_async_dashboard(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--devtools":
    dashboard = Path(sys.argv[2]).resolve()
    verify_live_inspect_mode([dashboard], dashboard.parent)
elif __name__ == "__main__" and sys.argv[1] == "--live-series":
    # python3 tests/verify_transport.py --live-series target/debug/examples/live
    verify_live_series(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--system-monitor":
    # python3 tests/verify_transport.py --system-monitor target/debug/examples/system_monitor
    verify_system_monitor(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--immediate-demo":
    # python3 tests/verify_transport.py --immediate-demo target/debug/examples/immediate_demo
    verify_immediate_demo(Path(sys.argv[2]).resolve())
elif __name__ == "__main__" and sys.argv[1] == "--bidi":
    # python3 tests/verify_transport.py --bidi target/debug/examples/dashboard_replay
    dashboard = Path(sys.argv[2]).resolve()
    verify_bidi_environment([dashboard], dashboard.parent)
    print("TERMITE_BIDI, explicit bidi mode and its restoration verified")
elif __name__ == "__main__" and sys.argv[1] == "--live":
    # python3 tests/verify_transport.py --live target/debug/examples/dashboard_replay
    dashboard = Path(sys.argv[2]).resolve()
    verify_suspension([dashboard], dashboard.parent, {"kind": "fullscreen"}, (26, 8))
    print("Fullscreen live checks, suspension, and terminal restoration verified")
elif __name__ == "__main__" and sys.argv[1] == "--images":
    # python3 tests/verify_transport.py --images target/debug/examples/dashboard_replay
    dashboard = Path(sys.argv[2]).resolve()
    verify_live_images([dashboard], dashboard.parent)
    print("Kitty, iTerm2 and Sixel images, replacement, withdrawal and suspension verified")
elif __name__ == "__main__" and sys.argv[1] == "--backends":
    transport = Path(sys.argv[2]).resolve()
    dashboard = Path(sys.argv[3]).resolve()
    for backend in ("termina", "termion", "termwiz"):
        verify_optional_backend(transport, backend)
        verify_suspension([dashboard], dashboard.parent, {"kind": "fullscreen"}, (26, 8), backend)
        print(f"{backend}: fullscreen text effects, suspension, and terminal restoration verified")
elif __name__ == "__main__":
    staged = Path(sys.argv[1]).resolve()
    verify_abi()
    verify_replay(staged, sys.argv[2], "transport", options={
        "version": 1,
        "options": {
            "backend": "memory",
            "viewport": {"kind": "headless", "columns": 9, "rows": 4},
            "input": {"mouse": True},
        },
    })
    verify_replay(staged, sys.argv[2], "authoring", arguments=("--compose",))
    for name, command in dashboard_consumers(staged, sys.argv[2]).items():
        verify_suspension(command, staged, {"kind": "fullscreen"}, (26, 8))
        print(f"{name}: fullscreen text effects, suspension, and terminal restoration verified")
    verify_suspension([staged / "rust-dashboard"], staged,
                      {"kind": "fixed", "x": 2, "y": 1, "columns": 12, "rows": 3}, (12, 3))
    verify_suspension([staged / "rust-dashboard"], staged, {"kind": "inline", "rows": 3}, (26, 3))
    verify_live_images([staged / "rust-dashboard"], staged)
    print("Fixed and inline viewport text effects and suspension verified")
    verify_live_inspect_mode([staged / "rust-dashboard"], staged)
    verify_optional_backend(staged / "rust-transport", "crossterm")
    verify_optional_backend(staged / "rust-transport", "crossterm", pointer_shapes=True)
    verify_pty(staged, "fixed")
    verify_pty(staged, "inline")
    verify_pty(staged, "inline", fail_startup=True)
    print("Fixed and inline PTY geometry, button clicks, scrollback, and restoration verified")
