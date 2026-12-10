"""The asyncio loop of the Python app layer: async handlers, workers, push_screen_wait,
run_test pilots and timers, runnable with pytest (with or without pytest-asyncio) or as a
script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_async.py
"""

from __future__ import annotations

import asyncio
import threading
import time
from typing import Any, Awaitable, Callable, List, Optional, Tuple

from termite_tui.app import (
    App, ComposeResult, Message, ModalScreen, Widget, Worker, WorkerCancelled,
    WorkerDeclarationError, WorkerFailed, WorkerState, get_current_worker, on, reactive, work,
)
from termite_tui.widgets import Button, Horizontal, Input, Label, Vertical


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


# ─── Async handlers and the message pump ──────────────────────────────────────


class Box(Widget):
    """A container whose handler is async and awaits before the app sees the message."""

    def __init__(self, *children: Widget, log: List[str], id: Optional[str] = None,
                 stop: bool = False) -> None:
        super().__init__(*children, id=id)
        self.log = log
        self.stop = stop

    async def on_button_pressed(self, message: Button.Pressed) -> None:
        self.log.append(f"box start {message.button.id}")
        await asyncio.sleep(0.02)
        self.log.append(f"box end {message.button.id}")
        if self.stop:
            message.stop()


class Ordered(App[None]):
    ENABLE_COMMAND_PALETTE = False
    BINDINGS = [("s", "slow", "Slow"), ("f", "fast", "Fast")]
    value = reactive(0)

    def __init__(self, stop: bool = False) -> None:
        super().__init__()
        self.log: List[str] = []
        self.stop = stop

    def compose(self) -> ComposeResult:
        with Box(log=self.log, id="box", stop=self.stop):
            yield Button("A", id="a")
            yield Button("B", id="b")
        yield Label("", id="status")

    async def on_mount(self) -> None:
        self.log.append("mount start")
        await asyncio.sleep(0.01)
        self.query_one("#status", Label).update("mounted")
        self.log.append("mount end")

    def on_button_pressed(self, message: Button.Pressed) -> None:
        self.log.append(f"app {message.button.id}")

    async def action_slow(self) -> None:
        self.log.append("slow start")
        self.value += 1
        await asyncio.sleep(0.02)
        self.log.append("slow end")

    def action_fast(self) -> None:
        self.log.append("fast")

    async def watch_value(self, value: int) -> None:
        self.log.append(f"watch start {value}")
        await asyncio.sleep(0.01)
        self.log.append(f"watch end {value}")


def test_async_handlers_run_in_message_order() -> None:
    async def scenario() -> None:
        app = Ordered()
        async with app.run_test(size=(30, 6)) as pilot:
            assert app.log == ["watch start 0", "watch end 0", "mount start", "mount end"], \
                app.log
            assert "mounted" in pilot.screen_text()
            app.log.clear()
            # Two inputs queued at once: B's handlers wait for A's async handler.
            for selector in ("#a", "#b"):
                column, row = pilot._point(selector, (0, 0))
                for pointer in ({"down": "left"}, {"up": "left"}):
                    pilot.call("inject_interaction", input={
                        "kind": "pointer", "column": column, "row": row, "pointer": pointer})
            await pilot.pause()
            assert app.log == ["box start a", "box end a", "app a",
                               "box start b", "box end b", "app b"], app.log
            app.log.clear()
            # An async action, then the async watcher it triggered (queued behind the
            # action, as Textual's call_next does), both finish before the next key.
            pilot.call("inject_interaction", input={
                "kind": "key", "key": {"character": "s"}, "phase": "press", "modifiers": {}})
            pilot.call("inject_interaction", input={
                "kind": "key", "key": {"character": "f"}, "phase": "press", "modifiers": {}})
            await pilot.pause()
            assert app.log == ["slow start", "slow end", "watch start 1", "watch end 1",
                               "fast"], app.log

    run(scenario)


def test_stop_after_an_await_ends_bubbling() -> None:
    async def scenario() -> None:
        app = Ordered(stop=True)
        async with app.run_test(size=(30, 6)) as pilot:
            app.log.clear()
            await pilot.click("#a")
            assert app.log == ["box start a", "box end a"], app.log

    run(scenario)


def test_handler_exceptions_end_the_app_and_are_reraised() -> None:
    class Failing(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Button("Go", id="go")

        async def on_button_pressed(self) -> None:
            await asyncio.sleep(0)
            raise ValueError("handler failed")

    async def scenario() -> None:
        app = Failing()
        try:
            async with app.run_test(size=(20, 3)) as pilot:
                await pilot.press("enter")
                raise AssertionError("the pilot must surface the handler's exception")
        except ValueError as error:
            assert str(error) == "handler failed"
        assert not app.is_running and app.return_code == 1

    run(scenario)

    class FailingRun(Failing):
        def on_mount(self) -> None:
            self.query_one(Button).press()

    try:
        FailingRun().run(headless=True, size=(20, 3))
    except ValueError as error:
        assert str(error) == "handler failed"
    else:
        raise AssertionError("run() must re-raise the handler's exception")


# ─── Per-widget message pumps ────────────────────────────────────────────────


class Note(Message, bubble=False):
    def __init__(self, value: int) -> None:
        super().__init__()
        self.value = value


class Lane(Widget):
    """A widget whose async handler awaits ``gate`` (an event the test controls)."""

    def __init__(self, *, log: List[str], gate: Optional[asyncio.Event] = None,
                 id: Optional[str] = None) -> None:
        super().__init__(id=id)
        self.log = log
        self.gate = gate

    def on_mount(self) -> None:
        self.set_interval(0.5, self.tick)

    def tick(self) -> None:
        self.log.append(f"{self.id} tick")

    async def on_note(self, message: Note) -> None:
        self.log.append(f"{self.id} start {message.value}")
        try:
            if self.gate is not None:
                await self.gate.wait()
            else:
                await asyncio.sleep(0)
        except asyncio.CancelledError:
            self.log.append(f"{self.id} cancelled {message.value}")
            raise
        self.log.append(f"{self.id} end {message.value}")
        if self.gate is None:
            self.app.query_one("#status", Label).update(f"fast {message.value}")


class Lanes(App[None]):
    ENABLE_COMMAND_PALETTE = False
    BINDINGS = [("k", "key", "Key")]

    def __init__(self) -> None:
        super().__init__()
        self.log: List[str] = []
        self.gate = asyncio.Event()

    def compose(self) -> ComposeResult:
        yield Lane(log=self.log, gate=self.gate, id="slow")
        yield Lane(log=self.log, id="fast")
        yield Label("idle", id="status")

    def on_mount(self) -> None:
        self.set_interval(0.5, lambda: self.log.append("app tick"))

    def action_key(self) -> None:
        self.log.append("key")


def _key(pilot: Any, character: str) -> None:
    pilot.call("inject_interaction", input={
        "kind": "key", "key": {"character": character}, "phase": "press", "modifiers": {}})


def _lane(log: List[str], name: str) -> List[str]:
    return [entry for entry in log if entry.startswith(name + " ")]


def test_an_awaiting_handler_only_holds_back_its_own_widget() -> None:
    async def scenario() -> None:
        app = Lanes()
        async with app.run_test(size=(30, 4)) as pilot:
            slow, fast = app.query_one("#slow", Lane), app.query_one("#fast", Lane)
            slow.post_message(Note(1))
            await pilot.wait_until(lambda: "slow start 1" in app.log)
            # The slow lane's handler now waits on the gate. Its next note waits
            # for it; the other lane, key bindings, timers and repaints do not.
            slow.post_message(Note(2))
            fast.post_message(Note(1))
            fast.post_message(Note(2))
            await pilot.wait_until(lambda: "fast end 2" in app.log)
            await pilot.wait_until(lambda: pilot.screen_text().find("fast 2") >= 0)
            _key(pilot, "k")
            await pilot.wait_until(lambda: "key" in app.log)
            for _ in range(3):
                pilot.call("advance_clock", millis=500)
                ticks = app.log.count("app tick") + 1
                await pilot.wait_until(lambda: app.log.count("app tick") >= ticks)
                await pilot.wait_until(lambda: app.log.count("fast tick") >= ticks - 1)
            assert app.log.count("app tick") == 3 and app.log.count("fast tick") == 3, app.log
            assert _lane(app.log, "fast") == ["fast start 1", "fast end 1", "fast start 2",
                                              "fast end 2", "fast tick", "fast tick",
                                              "fast tick"], app.log
            assert _lane(app.log, "slow") == ["slow start 1"], app.log
            # Released, the slow lane handles what it held back, in order; the
            # timer that fell due three times while it waited runs once.
            app.gate.set()
            await pilot.pause()
            assert _lane(app.log, "slow") == ["slow start 1", "slow end 1", "slow start 2",
                                              "slow end 2", "slow tick"], app.log

    run(scenario)


def test_unmounting_a_widget_cancels_its_awaiting_handler() -> None:
    async def scenario() -> None:
        app = Lanes()
        async with app.run_test(size=(30, 4)) as pilot:
            slow = app.query_one("#slow", Lane)
            slow.post_message(Note(1))
            slow.post_message(Note(2))
            await pilot.wait_until(lambda: "slow start 1" in app.log)
            slow.remove()
            await pilot.wait_until(lambda: "slow cancelled 1" in app.log)
            await pilot.pause()  # nothing is held back any more
            assert _lane(app.log, "slow") == ["slow start 1", "slow cancelled 1"], app.log
            app.query_one("#fast", Lane).post_message(Note(3))
            await pilot.pause()
            assert "fast end 3" in app.log and app.is_running

    run(scenario)


# ─── run_test, timers and the controlled clock ───────────────────────────────


class Counter(App[int]):
    ENABLE_COMMAND_PALETTE = False
    BINDINGS = [("+", "increment", "Add"), ("q", "quit", "Quit")]
    count = reactive(0)

    def __init__(self) -> None:
        super().__init__()
        self.ticks: List[float] = []

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("0", id="value")
            with Horizontal():
                yield Button("-", id="dec")
                yield Button("+", id="inc")

    def on_mount(self) -> None:
        self.set_interval(0.5, self.tick)

    async def tick(self) -> None:
        await asyncio.sleep(0)
        self.ticks.append(time.monotonic())

    def watch_count(self, value: int) -> None:
        self.query_one("#value", Label).update(str(value))

    @on(Button.Pressed, "#inc")
    def action_increment(self) -> None:
        self.count += 1

    @on(Button.Pressed, "#dec")
    def decrement(self) -> None:
        self.count -= 1

    def action_quit(self) -> None:
        self.exit(self.count)


def test_run_test_pilot_presses_clicks_and_controls_the_clock() -> None:
    async def scenario() -> None:
        app = Counter()
        async with app.run_test(size=(20, 4)) as pilot:
            assert pilot.app is app
            await pilot.press("+", "+")
            await pilot.click("#inc")
            await pilot.click("#dec")
            assert app.count == 2 and pilot.screen_text().startswith("2"), pilot.screen_text()
            # Real time passing does not fire timers; the session clock does.
            await pilot.pause(0.6)
            assert app.ticks == []
            await pilot.advance(0.5)
            assert len(app.ticks) == 1
            await pilot.advance(0.5)
            await pilot.advance(0.5)
            assert len(app.ticks) == 3, app.ticks
            await pilot.press("q")
            assert not app.is_running and app.return_value == 2

    run(scenario)


class Paced(App[None]):
    """An app with one half-second interval the test pauses and resumes."""

    def __init__(self) -> None:
        super().__init__()
        self.ticks = 0
        self.timer: Optional[Any] = None

    def compose(self) -> ComposeResult:
        yield Label("paced")

    def on_mount(self) -> None:
        self.timer = self.set_interval(0.5, self.tick)

    def tick(self) -> None:
        self.ticks += 1


def test_resume_continues_the_time_a_paused_timer_had_left() -> None:
    async def scenario() -> None:
        app = Paced()
        async with app.run_test(size=(20, 3)) as pilot:
            await pilot.advance(0.5)
            assert app.ticks == 1, app.ticks
            # 0.3 s of the period are left when the timer pauses.
            await pilot.advance(0.2)
            assert app.timer is not None
            app.timer.pause()
            await pilot.advance(5.0)
            assert app.ticks == 1, app.ticks
            # Resuming after a pause much longer than the period does not
            # fire at once: the timer continues the 0.3 s it had left.
            app.timer.resume()
            await pilot.pause()
            assert app.ticks == 1, "a long pause made the resumed timer fire at once"
            await pilot.advance(0.2)
            assert app.ticks == 1, app.ticks
            await pilot.advance(0.1)
            assert app.ticks == 2, app.ticks
            await pilot.advance(0.5)
            assert app.ticks == 3, app.ticks

    run(scenario)


def test_run_returns_the_exit_result_from_asyncio() -> None:
    class Quick(App[str]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Label("quick")

        async def on_mount(self) -> None:
            self.started = time.monotonic()
            self.set_timer(0.05, self.done)

        async def done(self) -> None:
            await asyncio.sleep(0.01)
            self.exit("finished", return_code=3)

    app = Quick()
    assert app.run(headless=True, size=(10, 2)) == "finished" and app.return_code == 3

    async def inside_a_running_loop() -> None:
        other = Quick()
        ticks = 0

        async def background() -> None:
            nonlocal ticks
            while True:
                await asyncio.sleep(0.005)
                ticks += 1

        task = asyncio.ensure_future(background())
        assert await other.run_async(headless=True, size=(10, 2)) == "finished"
        task.cancel()
        assert ticks > 0, "the app must not block the running loop"

    run(inside_a_running_loop)


# ─── Workers ─────────────────────────────────────────────────────────────────


class Workers(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.states: List[Tuple[str, WorkerState]] = []
        self.progress: List[Tuple[float, Optional[float]]] = []
        self.gate = asyncio.Event()
        self.release = threading.Event()

    def compose(self) -> ComposeResult:
        yield Label("idle", id="status")
        yield Input(id="query")

    def on_worker_state_changed(self, message: Worker.StateChanged) -> None:
        self.states.append((message.worker.name, message.state))

    def on_worker_progress(self, message: Worker.Progress) -> None:
        self.progress.append((message.completed, message.total))

    @work
    async def wait_for_gate(self) -> str:
        assert get_current_worker().name == "wait_for_gate"
        await self.gate.wait()
        self.query_one("#status", Label).update("opened")
        return "done"

    @work(exclusive=True, group="search")
    async def search(self, text: str) -> str:
        await asyncio.sleep(0.05)
        self.query_one("#status", Label).update(f"found {text}")
        return text

    @work(thread=True, name="crunch")
    def crunch(self, steps: int) -> int:
        worker = get_current_worker()
        caller = threading.get_ident()
        assert self.release.wait(30)
        total = 0
        for step in range(steps):
            total += step
            worker.update(completed=step + 1, total=steps)
        label = self.call_from_thread(self.query_one, "#status", Label)
        self.call_from_thread(label.update, f"crunched {total}")
        assert caller != self.main_thread
        return total

    @work(exit_on_error=False)
    async def broken(self) -> None:
        await asyncio.sleep(0)
        raise KeyError("broken worker")

    def on_mount(self) -> None:
        self.main_thread = threading.get_ident()


def test_worker_lifecycle_messages_and_results() -> None:
    async def scenario() -> None:
        app = Workers()
        async with app.run_test(size=(30, 4)) as pilot:
            worker = app.wait_for_gate()
            await pilot.pause()
            assert worker.state is WorkerState.RUNNING and worker.is_running
            assert list(app.workers) == [worker]
            app.gate.set()
            assert await worker.wait() == "done"
            await pilot.pause()
            assert worker.result == "done" and worker.is_finished
            assert app.states == [("wait_for_gate", WorkerState.RUNNING),
                                  ("wait_for_gate", WorkerState.SUCCESS)], app.states
            assert pilot.screen_text().startswith("opened")
            assert len(app.workers) == 0

    run(scenario)


def test_workers_are_cancelled_exclusively_on_request_and_on_exit() -> None:
    async def scenario() -> None:
        app = Workers()
        async with app.run_test(size=(30, 4)) as pilot:
            first, second, third = app.search("a"), app.search("ab"), app.search("abc")
            await pilot.wait_for_workers()
            assert first.state is WorkerState.CANCELLED and second.is_cancelled
            assert third.state is WorkerState.SUCCESS and third.result == "abc"
            assert pilot.screen_text().startswith("found abc"), pilot.screen_text()
            try:
                await first.wait()
            except WorkerCancelled:
                pass
            else:
                raise AssertionError("waiting on a cancelled worker must raise")
            gate = app.wait_for_gate()
            await pilot.pause()
            gate.cancel()
            await pilot.pause()
            assert gate.state is WorkerState.CANCELLED
            assert ("wait_for_gate", WorkerState.CANCELLED) in app.states
            group = app.search("x")
            other = app.wait_for_gate()
            assert app.workers.cancel_group(app, "search") == [group]
            assert other.is_running or other.state is WorkerState.PENDING
            await pilot.pause()
            lingering = app.wait_for_gate()
            await pilot.pause()
        assert other.state is WorkerState.CANCELLED and lingering.is_cancelled, \
            "exit cancels running workers"

    run(scenario)


def test_widget_workers_stop_when_the_widget_unmounts() -> None:
    class Poller(Label):
        def on_mount(self) -> None:
            self.worker = self.run_worker(self.poll(), name="poll")

        async def poll(self) -> None:
            while True:
                await asyncio.sleep(0.01)

    class Host(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Poller("polling", id="poller")

    async def scenario() -> None:
        app = Host()
        async with app.run_test(size=(20, 3)) as pilot:
            poller = app.query_one("#poller", Poller)
            await pilot.wait_until(lambda: poller.worker.is_running)
            poller.remove()
            await pilot.pause()
            assert poller.worker.state is WorkerState.CANCELLED

    run(scenario)


def test_thread_workers_post_back_through_the_waker() -> None:
    for thread_waiter in (False, True):
        async def scenario() -> None:
            app = Workers()
            async with app.run_test(size=(30, 4), thread_waiter=thread_waiter) as pilot:
                worker = app.crunch(5)
                assert worker.thread
                await pilot.pause()
                assert worker.is_running
                # The loop is idle now: only the session's waker, which makes its wait
                # handle ready, can make it run the thread's callbacks.
                app.release.set()
                assert await worker.wait() == 10
                await pilot.pause()
                assert pilot.screen_text().startswith("crunched 10"), pilot.screen_text()
                assert app.progress == [(step, 5) for step in range(1, 6)], app.progress
                assert app.states == [("crunch", WorkerState.RUNNING),
                                      ("crunch", WorkerState.SUCCESS)], app.states
                try:
                    app.call_from_thread(lambda: None)
                except RuntimeError:
                    pass
                else:
                    raise AssertionError("call_from_thread() on the app thread must raise")

        run(scenario)


def test_worker_exceptions() -> None:
    async def tolerated() -> None:
        app = Workers()
        async with app.run_test(size=(30, 4)) as pilot:
            worker = app.broken()
            await pilot.wait_for_workers()
            assert worker.state is WorkerState.ERROR and isinstance(worker.error, KeyError)
            try:
                await worker.wait()
            except WorkerFailed as failure:
                assert isinstance(failure.error, KeyError)
            assert app.is_running, "exit_on_error=False keeps the app running"

    run(tolerated)

    class Fatal(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def on_mount(self) -> None:
            self.run_worker(self.explode)

        async def explode(self) -> None:
            await asyncio.sleep(0)
            raise RuntimeError("worker exploded")

    async def fatal() -> None:
        app = Fatal()
        try:
            async with app.run_test(size=(10, 2)) as pilot:
                await pilot.wait_for_workers()
        except RuntimeError as error:
            assert str(error) == "worker exploded"
        else:
            raise AssertionError("a failing worker must end the app")

    run(fatal)
    try:
        @work
        def plain(self: Any) -> None:
            pass
    except WorkerDeclarationError:
        pass
    else:
        raise AssertionError("@work on a plain function without thread=True must raise")


# ─── Screens ─────────────────────────────────────────────────────────────────


class Confirm(ModalScreen):
    MODAL_WIDTH = 16
    MODAL_HEIGHT = 3

    def compose(self) -> ComposeResult:
        with Horizontal():
            yield Button("Yes", id="yes")
            yield Button("No", id="no")

    def on_button_pressed(self, message: Button.Pressed) -> None:
        self.dismiss(message.button.id)


class Asking(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.answers: List[Optional[str]] = []
        self.errors: List[str] = []

    def compose(self) -> ComposeResult:
        yield Button("Ask", id="ask")
        yield Button("Bad", id="bad")

    @on(Button.Pressed, "#ask")
    def ask(self) -> None:
        self.confirm()

    @work
    async def confirm(self) -> None:
        self.answers.append(await self.push_screen_wait(Confirm()))

    @on(Button.Pressed, "#bad")
    async def ask_in_handler(self) -> None:
        try:
            await self.push_screen_wait(Confirm())
        except RuntimeError as error:
            self.errors.append(str(error))


def _confirming(app: App[Any]) -> bool:
    return isinstance(app.screen, Confirm)


def test_push_screen_wait_returns_the_modal_result() -> None:
    async def scenario() -> None:
        app = Asking()
        async with app.run_test(size=(30, 7)) as pilot:
            await pilot.click("#ask")
            assert _confirming(app)
            await pilot.click("#yes")
            await pilot.wait_for_workers()
            assert app.answers == ["yes"] and not _confirming(app)
            await pilot.click("#ask")
            await pilot.press("escape")
            await pilot.wait_for_workers()
            assert app.answers == ["yes", None]
            await pilot.click("#bad")
            assert app.errors and "worker" in app.errors[0], app.errors
            assert not _confirming(app)

    run(scenario)


class Ping(Message):
    def __init__(self, value: int) -> None:
        super().__init__()
        self.value = value


def test_call_later_and_posted_messages_from_tasks() -> None:
    class Tasks(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def __init__(self) -> None:
            super().__init__()
            self.seen: List[int] = []

        def compose(self) -> ComposeResult:
            yield Label("", id="out")

        async def on_ping(self, message: Ping) -> None:
            await asyncio.sleep(0)
            self.seen.append(message.value)
            self.query_one("#out", Label).update(str(sum(self.seen)))

    async def scenario() -> None:
        app = Tasks()
        async with app.run_test(size=(10, 2)) as pilot:
            async def producer() -> None:
                for value in range(1, 6):
                    app.post_message(Ping(value))
                    await asyncio.sleep(0)
            await asyncio.ensure_future(producer())
            app.call_later(app.seen.append, 100)
            await pilot.pause()
            assert app.seen == [1, 2, 3, 4, 5, 100], app.seen
            assert pilot.screen_text().startswith("15")

    run(scenario)


def test_the_async_pilot_types_clusters_as_text_inputs() -> None:
    class Form(App[None]):
        def compose(self) -> ComposeResult:
            yield Input(id="name")

    async def scenario() -> None:
        app = Form()
        async with app.run_test(size=(20, 3)) as pilot:
            app.query_one("#name", Input).focus()
            await pilot.pause()
            typed = "ók \U0001F44D\U0001F3FD"
            await pilot.type(typed)
            assert app.query_one("#name", Input).value == typed
            state = pilot.call("widget_state", key=app.query_one("#name", Input).runtime_key)
            # Four clusters: the accented o, k, the space and the emoji.
            assert state["cursor_grapheme"] == 4, state

    run(scenario)


# ─── The examples ────────────────────────────────────────────────────────────


def _example(name: str) -> Any:
    import importlib.util
    from pathlib import Path
    path = Path(__file__).resolve().parents[2] / "examples" / "python" / f"{name}.py"
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_the_weather_example_cancels_stale_requests() -> None:
    weather = _example("app_weather")
    weather.DELAY = 1.0

    async def scenario() -> None:
        app = weather.WeatherApp()
        async with app.run_test(size=(60, 8)) as pilot:
            await pilot.type("Lis")
            await pilot.pause(0.05)
            await pilot.type("bon")
            await pilot.wait_for_workers()
            lines = pilot.screen_text().split("\n")
            assert lines[2].startswith("Lisbon: "), lines
            assert app.cancelled == 5, app.cancelled
            assert lines[4].startswith("Updated; 5 earlier requests cancelled"), lines
            await pilot.press("ctrl+q")
            assert not app.is_running

    run(scenario)


def test_the_progress_example_reports_and_cancels() -> None:
    progress = _example("app_progress")
    progress.STEP = 0.002

    async def scenario() -> None:
        app = progress.ProgressApp()
        async with app.run_test(size=(50, 6)) as pilot:
            await pilot.click("#start")
            await pilot.wait_for_workers()
            bar = app.query_one("#bar", progress.ProgressBar)
            assert bar.progress == progress.STEPS
            assert "Done: " in pilot.screen_text(), pilot.screen_text()
            progress.STEP = 0.05
            await pilot.click("#start")
            # Cancel once the thread has reported at least one step; a fixed
            # pause is too short on a loaded CI runner.
            await pilot.wait_until(lambda: bar.progress > 0, timeout=30)
            await pilot.click("#cancel")
            await pilot.wait_until(lambda: "Cancelled" in pilot.screen_text(), timeout=30)
            assert 0 < bar.progress < progress.STEPS, bar.progress

    run(scenario)


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app asyncio tests passed")


if __name__ == "__main__":
    main()
