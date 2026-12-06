"""Cross-thread wakeups, posted messages, the wait handle and deadlines through
the Python binding, runnable with pytest or as a script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_event_loop.py
"""

from __future__ import annotations

import json
import sys
import threading
import time
from typing import Dict, List

import termite_tui
from termite_tui import EventKind, Posted, Session, TermiteError


def _session() -> Session:
    session = Session(headless=True, columns=20, rows=4)
    session.runtime(json.dumps({"op": "submit", "root": {"kind": "label", "key": 1, "text": "x"}}))
    return session


def _ready(handle: int, timeout: float) -> bool:
    if sys.platform == "win32":
        import ctypes

        kernel32 = ctypes.WinDLL("kernel32")
        kernel32.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
        kernel32.WaitForSingleObject.restype = ctypes.c_uint32
        return kernel32.WaitForSingleObject(handle, int(timeout * 1000)) == 0
    import select

    readable, _, _ = select.select([handle], [], [], timeout)
    return bool(readable)


def test_a_thread_wakes_a_blocking_poll():
    assert termite_tui.event_loop_features() & termite_tui.LOOP_WAKE
    with _session() as session:
        waker = session.waker()
        assert session.waker() is waker

        def wake_soon() -> None:
            time.sleep(0.05)
            waker.wake()

        thread = threading.Thread(target=wake_soon)
        thread.start()
        started = time.monotonic()
        event = session.poll(30_000)
        elapsed = time.monotonic() - started
        thread.join()
        assert event.kind == EventKind.IDLE
        assert elapsed < 10, elapsed


def test_threads_post_messages_in_order_without_loss():
    senders, messages = 4, 300
    with _session() as session:
        session.waker()

        def send(sender: int) -> None:
            for sequence in range(messages):
                session.post(sender << 32 | sequence, json.dumps({"n": sequence}))

        threads = [threading.Thread(target=send, args=(sender,)) for sender in range(senders)]
        for thread in threads:
            thread.start()
        received: Dict[int, List[int]] = {sender: [] for sender in range(senders)}
        deadline = time.monotonic() + 60
        while sum(map(len, received.values())) < senders * messages:
            assert time.monotonic() < deadline
            session.poll(1000)
            message = session.poll_posted()
            while message is not None:
                sender, sequence = message.tag >> 32, message.tag & 0xFFFFFFFF
                assert message.json() == {"n": sequence}
                received[sender].append(sequence)
                message = session.poll_posted()
        for thread in threads:
            thread.join()
        assert all(sequences == list(range(messages)) for sequences in received.values())
        assert session.poll_posted() is None


def test_the_wait_handle_and_deadline_follow_the_session():
    with _session() as session:
        assert session.next_deadline() is None
        session.runtime(json.dumps({"op": "timer", "owner": 1, "delay_ms": 1500, "action": 3}))
        assert session.next_deadline() == 1.5
        handle = session.wait_handle()
        assert not _ready(handle, 0)
        waker = session.waker()
        threading.Timer(0.05, waker.post_json, args=(9, {"ok": True})).start()
        assert _ready(handle, 10)
        assert session.next_deadline() == 0
        assert session.poll_posted() == Posted(9, '{"ok": true}')
        assert session.poll_posted() is None
        assert not _ready(handle, 0)


def test_closed_sessions_reject_wakes_and_owner_calls_stay_on_the_owner():
    session = _session()
    waker = session.waker()
    errors: List[int] = []

    def other_thread() -> None:
        try:
            session.wait_handle()
        except TermiteError as error:
            errors.append(error.status)

    thread = threading.Thread(target=other_thread)
    thread.start()
    thread.join()
    assert errors == [termite_tui.STATUS_WRONG_THREAD]
    session.close()
    try:
        waker.post(1, "late")
    except TermiteError as error:
        assert error.status != 0
    else:
        raise AssertionError("a post after close must fail")


if __name__ == "__main__":
    test_a_thread_wakes_a_blocking_poll()
    test_threads_post_messages_in_order_without_loss()
    test_the_wait_handle_and_deadline_follow_the_session()
    test_closed_sessions_reject_wakes_and_owner_calls_stay_on_the_owner()
    print("Python event loop tests passed")
