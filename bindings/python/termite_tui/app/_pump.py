"""Per-node message pumps: the queues that let ``async def`` handlers run concurrently.

Every DOM node (the app, each screen and each widget) has its own pump, as in
Textual. A pump runs at most one handler at a time, so a node sees its
messages, actions, timer ticks and ``call_later`` callbacks in order. While a
handler of one node awaits, only that node's later work waits: input, other
nodes' handlers, timers and repaints keep flowing.

The app creates a pump when a node first has work to hold back and drops it
once the pump is idle, so idle nodes cost nothing.
"""

from __future__ import annotations

import asyncio
from collections import deque
from typing import TYPE_CHECKING, Any, Awaitable, Callable, Deque, Dict, Iterator, Optional, Tuple

from ._message import Message

if TYPE_CHECKING:
    from ._widget import DOMNode


class Delivery:
    """One message on its way from its origin up through the ancestors.

    ``node`` is the node handling it (or the next one to enter) and
    ``handlers`` that node's remaining handlers, ``None`` until it entered.
    """

    __slots__ = ("message", "node", "handlers", "entered")

    def __init__(self, message: Message, node: Optional["DOMNode"]) -> None:
        self.message = message
        self.node = node
        self.handlers: Optional[Iterator[Callable[..., Any]]] = None
        self.entered = False


class Call:
    """A callback held back until its node's pump is free (an action, timer tick or call_later)."""

    __slots__ = ("callback", "args", "kwargs", "key")

    def __init__(self, callback: Callable[..., Any], args: Tuple[Any, ...] = (),
                 kwargs: Optional[Dict[str, Any]] = None, key: Any = None) -> None:
        self.callback = callback
        self.args = args
        self.kwargs = kwargs or {}
        #: Calls with the same key are not queued twice (a timer that ticks while
        #: its node is busy runs once when the node is free, not once per tick).
        self.key = key


class Await:
    """An awaitable to start once the pump is free, then continue ``resume``."""

    __slots__ = ("awaitable", "resume")

    def __init__(self, awaitable: Awaitable[Any], resume: Optional[Delivery]) -> None:
        self.awaitable = awaitable
        self.resume = resume


class Pump:
    """The work queue of one node."""

    __slots__ = ("node", "queue", "next", "task", "resume")

    def __init__(self, node: "DOMNode") -> None:
        self.node = node
        #: Work from outside, in arrival order.
        self.queue: Deque[Any] = deque()
        #: Work the running handler queued for its own node; it runs before
        #: ``queue``, like Textual's ``call_next``.
        self.next: Deque[Any] = deque()
        self.task: Optional["asyncio.Future[Any]"] = None
        #: The message whose remaining handlers wait for ``task``.
        self.resume: Optional[Delivery] = None

    @property
    def busy(self) -> bool:
        return self.task is not None or bool(self.queue) or bool(self.next)

    def holds(self, key: Any) -> bool:
        return any(isinstance(item, Call) and item.key == key
                   for items in (self.next, self.queue) for item in items)

    def discard(self) -> None:
        """Drop queued work and cancel the running handler (the node unmounted or the app exits)."""
        task, self.task, self.resume = self.task, None, None
        if task is not None and not task.done():
            task.cancel()
        for items in (self.next, self.queue):
            while items:
                item = items.popleft()
                awaitable = item.awaitable if isinstance(item, Await) else item
                close = getattr(awaitable, "close", None)
                if close is not None and not isinstance(item, (Call, Delivery)):
                    close()
