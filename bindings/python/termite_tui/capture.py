"""Scoped capture of Python's standard streams into a Termite session."""

from collections import deque
import errno
import io
import json
import sys
import threading

_RECORD_BYTES = 16 * 1024


def _records(text):
    """Split text into UTF-8 records of at most 16 KiB on character boundaries."""
    data = text.encode("utf-8")
    while len(data) > _RECORD_BYTES:
        end = _RECORD_BYTES
        while data[end] & 0xC0 == 0x80:
            end -= 1
        yield data[:end].decode("utf-8")
        data = data[end:]
    if data:
        yield data.decode("utf-8")


class _CaptureStream(io.TextIOBase):
    """A text stream that submits each write as one `write_output` record.

    Writes from the session owner thread are submitted at once. Writes from
    other threads wait in order until the next owner-thread write, `flush`,
    or the end of the capture scope.
    """

    def __init__(self, capture, name, original):
        super().__init__()
        self._capture = capture
        self._name = name
        self._original = original

    @property
    def encoding(self):
        return "utf-8"

    def writable(self):
        return True

    def isatty(self):
        return False

    def fileno(self):
        # Direct descriptor writes stay with the host stream.
        raise io.UnsupportedOperation("captured Termite streams have no descriptor")

    def write(self, text):
        if not isinstance(text, str):
            raise TypeError(f"write() argument must be str, not {type(text).__name__}")
        self._capture._write(self._name, self._original, text)
        return len(text)

    def flush(self):
        self._capture._drain()
        if self._capture.tee:
            self._original.flush()


class OutputCapture:
    """Redirect `sys.stdout` and `sys.stderr` to a session's output streams.

    Each Python write becomes one record for the stream's route and its
    subscribers. With `tee`, every write is also echoed to the replaced
    stream, as a headless application might do. Leaving the scope, normally
    or through an exception, restores the previous streams. Closing the
    session invalidates the capture streams.
    """

    def __init__(self, session, *, stdout=True, stderr=True, tee=False):
        if not (stdout or stderr):
            raise ValueError("capture at least one stream")
        self.session = session
        self.tee = tee
        self._streams = [name for name, enabled in (("stdout", stdout), ("stderr", stderr))
                         if enabled]
        self._owner = threading.get_ident()
        self._pending = deque()
        self._lock = threading.Lock()
        self._saved = None

    def __enter__(self):
        if self._saved is not None:
            raise RuntimeError("output capture is already active")
        self._saved = {name: getattr(sys, name) for name in self._streams}
        for name, original in self._saved.items():
            setattr(sys, name, _CaptureStream(self, name, original))
        return self

    def __exit__(self, *_):
        try:
            if self.session._handle:
                self._drain()
        finally:
            for name, original in self._saved.items():
                setattr(sys, name, original)
            self._saved = None
        return False

    def _write(self, name, original, text):
        if not text:
            return
        if self.tee:
            original.write(text)
        if threading.get_ident() != self._owner:
            with self._lock:
                self._pending.append((name, text))
            return
        self._drain()
        self._submit(name, text)

    def _drain(self):
        if threading.get_ident() != self._owner:
            return
        while True:
            with self._lock:
                if not self._pending:
                    return
                name, text = self._pending.popleft()
            self._submit(name, text)

    def _submit(self, name, text):
        if not self.session._handle:
            raise BrokenPipeError(errno.EPIPE, "the Termite session is closed")
        for record in _records(text):
            self.session.runtime(json.dumps({"op": "write_output", "stream": name,
                                             "text": record}))


def capture_output(session, *, stdout=True, stderr=True, tee=False):
    """Return a context manager that captures the selected Python streams."""
    return OutputCapture(session, stdout=stdout, stderr=stderr, tee=tee)
