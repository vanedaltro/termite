"""Workers: background tasks and threads that report back to the app.

An async worker is an :class:`asyncio.Task` on the app's loop; a thread
worker runs in a :class:`threading.Thread` and returns to the app's thread
through :meth:`App.call_from_thread`, which wakes the session with its
thread-safe waker. Every state change posts :class:`Worker.StateChanged`
to the node that started the worker, and :meth:`Worker.update` posts
:class:`Worker.Progress`.
"""

from __future__ import annotations

import asyncio
import contextvars
import enum
import functools
import inspect
import threading
from typing import (
    TYPE_CHECKING, Any, Awaitable, Callable, Coroutine, Dict, Generic, Iterator, List,
    Optional, Protocol, TypeVar, Union, cast, overload,
)

from ._message import Message

if TYPE_CHECKING:
    from typing_extensions import ParamSpec

    from ._app import App
    from ._widget import DOMNode

    P = ParamSpec("P")

R = TypeVar("R")

WorkType = Union[Callable[[], Any], Awaitable[Any]]

_CURRENT_WORKER: contextvars.ContextVar[Optional["Worker[Any]"]] = contextvars.ContextVar(
    "termite_current_worker", default=None)


class WorkerError(RuntimeError):
    """Base class for worker errors."""


class WorkerDeclarationError(WorkerError):
    """``@work`` or :meth:`run_worker` was given work it cannot run."""


class WorkerCancelled(WorkerError):
    """:meth:`Worker.wait` was awaited on a cancelled worker."""


class WorkerFailed(WorkerError):
    """:meth:`Worker.wait` was awaited on a worker that raised; ``error`` is the exception."""

    def __init__(self, error: BaseException) -> None:
        super().__init__(f"worker raised {type(error).__name__}: {error}")
        self.error = error


class NoActiveWorker(WorkerError):
    """:func:`get_current_worker` was called outside a worker."""


class WorkerState(enum.Enum):
    """The lifecycle of a :class:`Worker`."""

    PENDING = "pending"
    RUNNING = "running"
    CANCELLED = "cancelled"
    ERROR = "error"
    SUCCESS = "success"


_FINISHED = (WorkerState.CANCELLED, WorkerState.ERROR, WorkerState.SUCCESS)


def get_current_worker() -> "Worker[Any]":
    """The worker running the calling code (an async worker's task or a worker thread)."""
    worker = _CURRENT_WORKER.get()
    if worker is None:
        raise NoActiveWorker("no worker is running here")
    return worker


class Worker(Generic[R]):
    """One unit of background work started by ``@work`` or :meth:`run_worker`.

    ``state`` moves from ``PENDING`` to ``RUNNING`` and ends as ``SUCCESS``
    (with ``result``), ``ERROR`` (with ``error``) or ``CANCELLED``.
    """

    class StateChanged(Message, bubble=True):
        """A worker changed state; handled by ``on_worker_state_changed``."""

        def __init__(self, worker: "Worker[Any]", state: WorkerState) -> None:
            super().__init__()
            self.worker = worker
            self.state = state

    class Progress(Message, bubble=True):
        """A worker reported progress; handled by ``on_worker_progress``."""

        def __init__(self, worker: "Worker[Any]", completed: float,
                     total: Optional[float]) -> None:
            super().__init__()
            self.worker = worker
            self.completed = completed
            self.total = total

        @property
        def fraction(self) -> Optional[float]:
            """``completed / total``, or ``None`` without a total."""
            if not self.total:
                return None
            return min(1.0, max(0.0, self.completed / self.total))

    def __init__(self, node: "DOMNode", work: WorkType, *, name: str = "",
                 group: str = "default", description: str = "", exit_on_error: bool = True,
                 thread: bool = False, exclusive: bool = False) -> None:
        self.node = node
        self.name = name
        self.group = group
        self.description = description
        self.exit_on_error = exit_on_error
        self.thread = thread
        self.exclusive = exclusive
        self._work = work
        self._state = WorkerState.PENDING
        self._result: Optional[R] = None
        self._error: Optional[BaseException] = None
        self._cancelled = False
        self._task: Optional["asyncio.Task[Any]"] = None
        self._thread: Optional[threading.Thread] = None
        self._done: Optional[asyncio.Event] = None
        self._finished = threading.Event()
        self._completed = 0.0
        self._total: Optional[float] = None
        self._app: Optional["App[Any]"] = None

    def __repr__(self) -> str:
        label = self.name or getattr(self._work, "__name__", type(self._work).__name__)
        return f"<Worker {label!r} {self._state.value}>"

    # State -----------------------------------------------------------------------

    @property
    def state(self) -> WorkerState:
        """The worker's lifecycle stage."""
        return self._state

    @property
    def result(self) -> Optional[R]:
        """The return value once the state is ``SUCCESS``."""
        return self._result

    @property
    def error(self) -> Optional[BaseException]:
        """The exception once the state is ``ERROR``."""
        return self._error

    @property
    def is_cancelled(self) -> bool:
        """True once :meth:`cancel` ran; thread workers poll it to stop early."""
        return self._cancelled

    @property
    def is_running(self) -> bool:
        """Whether the worker's function is running."""
        return self._state is WorkerState.RUNNING

    @property
    def is_finished(self) -> bool:
        """Whether the worker succeeded, failed or was cancelled."""
        return self._state in _FINISHED

    @property
    def is_started(self) -> bool:
        """True once the worker was started and until it finishes."""
        return not self.is_finished and (self._task is not None or self._thread is not None)

    @property
    def completed(self) -> float:
        """The progress reported with :meth:`update` or :meth:`advance`."""
        return self._completed

    @property
    def total(self) -> Optional[float]:
        """The total progress reported with :meth:`update`, or ``None`` when unknown."""
        return self._total

    def _set_state(self, state: WorkerState) -> None:
        if self._state is state or self._state in _FINISHED:
            return
        self._state = state
        if state in _FINISHED:
            self._finished.set()
            if self._done is not None:
                self._done.set()
            app = self._app
            if app is not None:
                app.workers._discard(self)
        self._post(Worker.StateChanged(self, state))

    def _post(self, message: Message) -> None:
        from ._widget import Widget
        if isinstance(self.node, Widget):
            message._sender = self.node
            if not self.node.is_mounted:
                return
        self.node.post_message(message)

    # Running ------------------------------------------------------------------------

    def start(self) -> None:
        """Start a worker created with ``run_worker(..., start=False)``."""
        if self._state is not WorkerState.PENDING or self._task is not None \
                or self._thread is not None:
            return
        if self._app is None:
            raise WorkerError("the worker does not belong to an app")
        self._start(self._app)

    def _start(self, app: "App[Any]") -> None:
        self._app = app
        if self.thread:
            self._set_state(WorkerState.RUNNING)
            thread = threading.Thread(target=self._thread_main, daemon=True,
                                      name=f"termite-worker-{self.name or 'thread'}")
            self._thread = thread
            thread.start()
            return
        loop = app._event_loop()
        if loop is None:
            raise WorkerError("async workers need the asyncio loop: start the app with run(), "
                              "run_async() or run_test()")
        self._done = asyncio.Event()
        if self.is_finished:
            self._done.set()
        context = contextvars.copy_context()
        context.run(_CURRENT_WORKER.set, self)
        from ._app import _IN_HANDLER
        context.run(_IN_HANDLER.set, False)
        # Tasks copy the current context, so create it inside the worker's.
        self._task = context.run(loop.create_task, self._run_async())

    async def _run_async(self) -> None:
        self._set_state(WorkerState.RUNNING)
        try:
            work = self._work
            awaitable = work() if callable(work) else work
            if inspect.isawaitable(awaitable):
                result = await awaitable
            else:
                result = awaitable
        except asyncio.CancelledError:
            self._cancelled = True
            self._set_state(WorkerState.CANCELLED)
            return
        except Exception as error:
            self._fail(error)
            return
        if self._cancelled:
            self._set_state(WorkerState.CANCELLED)
            return
        self._result = cast(R, result)
        self._set_state(WorkerState.SUCCESS)

    def _thread_main(self) -> None:
        _CURRENT_WORKER.set(self)
        app = self._app
        assert app is not None
        try:
            work = self._work
            result = work() if callable(work) else work
            if inspect.isawaitable(result):
                result = asyncio.run(_await(result))
        except BaseException as error:  # reported on the app's thread
            app._post_from_thread(self._thread_failed, error)
            return
        app._post_from_thread(self._thread_succeeded, result)

    def _thread_succeeded(self, result: Any) -> None:
        if self._cancelled:
            return
        self._result = cast(R, result)
        self._set_state(WorkerState.SUCCESS)

    def _thread_failed(self, error: BaseException) -> None:
        if self._cancelled:
            return
        self._fail(error)

    def _fail(self, error: BaseException) -> None:
        self._error = error
        self._set_state(WorkerState.ERROR)
        app = self._app
        if self.exit_on_error and app is not None:
            app._fail(error)

    # Control ------------------------------------------------------------------------

    def cancel(self) -> None:
        """Stop the worker.

        An async worker's task is cancelled at its next ``await``; a thread
        worker keeps running until it returns, but should check
        :attr:`is_cancelled`, and its result is discarded.
        """
        if self.is_finished:
            return
        self._cancelled = True
        task = self._task
        if task is not None and not task.done():
            task.cancel()
        self._set_state(WorkerState.CANCELLED)

    async def wait(self) -> Optional[R]:
        """Wait for the worker to finish and return its result.

        Raises :class:`WorkerCancelled` or :class:`WorkerFailed`.
        """
        if not self.is_finished:
            if self._done is None:
                self._done = asyncio.Event()
            await self._done.wait()
        if self._state is WorkerState.CANCELLED:
            raise WorkerCancelled(f"{self!r} was cancelled")
        if self._state is WorkerState.ERROR:
            assert self._error is not None
            raise WorkerFailed(self._error)
        return self._result

    def update(self, completed: Optional[float] = None, total: Optional[float] = None, *,
               advance: float = 0) -> None:
        """Report progress; posts :class:`Worker.Progress` (safe from a worker thread).

        Reports after the worker was cancelled or finished are ignored.
        """
        if self._cancelled or self.is_finished:
            return
        if total is not None:
            self._total = total
        if completed is not None:
            self._completed = completed
        self._completed += advance
        message = Worker.Progress(self, self._completed, self._total)
        app = self._app
        if app is not None and not app._on_ui_thread():
            app._post_from_thread(self._post, message)
        else:
            self._post(message)

    def advance(self, amount: float = 1) -> None:
        """Add ``amount`` to the completed progress."""
        self.update(advance=amount)


async def _await(awaitable: Awaitable[Any]) -> Any:
    return await awaitable


class WorkerManager:
    """The app's running workers: ``app.workers``."""

    def __init__(self) -> None:
        self._workers: Dict[int, Worker[Any]] = {}

    def __iter__(self) -> Iterator[Worker[Any]]:
        return iter(list(self._workers.values()))

    def __len__(self) -> int:
        return len(self._workers)

    def _add(self, worker: Worker[Any]) -> None:
        self._workers[id(worker)] = worker

    def _discard(self, worker: Worker[Any]) -> None:
        self._workers.pop(id(worker), None)

    def cancel_group(self, node: "DOMNode", group: str) -> List[Worker[Any]]:
        """Cancel the workers of ``node`` in ``group``."""
        cancelled = [worker for worker in self if worker.node is node and worker.group == group]
        for worker in cancelled:
            worker.cancel()
        return cancelled

    def cancel_node(self, node: "DOMNode") -> List[Worker[Any]]:
        """Cancel every worker started by ``node``."""
        cancelled = [worker for worker in self if worker.node is node]
        for worker in cancelled:
            worker.cancel()
        return cancelled

    def cancel_all(self) -> None:
        """Cancel every worker the manager tracks."""
        for worker in self:
            worker.cancel()

    async def wait_for_complete(self, workers: Optional[List[Worker[Any]]] = None) -> None:
        """Wait until the given workers (default: all running ones) have finished."""
        pending = list(workers) if workers is not None else \
            [worker for worker in self if worker.is_started]
        for worker in pending:
            try:
                await worker.wait()
            except WorkerError:
                pass


class _WorkDecorator(Protocol):
    """What ``@work(...)`` with arguments returns."""

    @overload
    def __call__(self, method: "Callable[P, Coroutine[Any, Any, R]]",
                 ) -> "Callable[P, Worker[R]]": ...

    @overload
    def __call__(self, method: "Callable[P, R]") -> "Callable[P, Worker[R]]": ...


@overload
def work(method: "Callable[P, Coroutine[Any, Any, R]]") -> "Callable[P, Worker[R]]": ...


@overload
def work(method: "Callable[P, R]") -> "Callable[P, Worker[R]]": ...


@overload
def work(*, name: str = "", group: str = "default", exclusive: bool = False,
         exit_on_error: bool = True, thread: bool = False,
         description: Optional[str] = None) -> _WorkDecorator: ...


def work(method: Optional[Callable[..., Any]] = None, *, name: str = "",
         group: str = "default", exclusive: bool = False, exit_on_error: bool = True,
         thread: bool = False, description: Optional[str] = None) -> Any:
    """Turn a method into a worker: calling it starts the work and returns a :class:`Worker`.

    ``async def`` methods run as asyncio tasks; plain methods need
    ``thread=True`` and run in a thread. ``exclusive=True`` cancels the
    node's other workers in the same ``group`` first, so a new search
    replaces the previous one.
    """

    def decorator(function: Callable[..., Any]) -> Callable[..., Worker[Any]]:
        if not thread and not inspect.iscoroutinefunction(function):
            raise WorkerDeclarationError(
                f"@work on {function.__qualname__}: plain functions need thread=True")

        @functools.wraps(function)
        def start(self: "DOMNode", *args: Any, **kwargs: Any) -> Worker[Any]:
            label = description if description is not None else \
                f"{function.__qualname__}()"
            return self.run_worker(functools.partial(function, self, *args, **kwargs),
                                   name=name or function.__name__, group=group,
                                   description=label, exit_on_error=exit_on_error,
                                   exclusive=exclusive, thread=thread)

        return start

    if method is not None:
        return decorator(method)
    return decorator
