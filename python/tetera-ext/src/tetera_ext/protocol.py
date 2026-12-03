"""The messages between a worker and the host (P2.04b, ADR-0028).

A message is its length, a little-endian 32-bit number, then that many bytes of JSON. It has an
ID and a type. A question's answer, `done`, `error` or `cancelled`, has the question's ID; each
side counts its own questions. The worker's end of the socket is its file descriptor 3, so
whatever it prints can't break a message.
"""

import json
import os
import platform
import queue
import socket
import struct
import threading
import traceback
from collections.abc import Callable
from typing import Any

from . import __version__

# The protocol's version. Both sides must have the same one.
PROTOCOL = 1

# The most bytes in a message: frames go through shared memory.
MAX_MESSAGE = 16 << 20

# The worker's end of the socket.
WORKERS_END = 3

_LENGTH = struct.Struct("<I")

_ANSWERS = ("done", "error", "cancelled")

Message = dict[str, Any]


class Closed(Exception):
    """The host closed the channel: the worker's work is over."""


class ProtocolError(Exception):
    """A message that isn't one, or isn't one that can come now."""


class HostError(Exception):
    """The host answered a question with an error."""


class Cancelled(BaseException):
    """The run was cancelled. It isn't an `Exception`, so that a workflow's `except Exception`
    doesn't stop it."""


class Channel:
    """A worker's end of the socket to its host."""

    def __init__(self, end: socket.socket) -> None:
        self._end = end
        self._next = 1
        self._sending = threading.Lock()
        # What was heard, if a thread listens.
        self._heard: queue.SimpleQueue[Message | Exception] | None = None

    @classmethod
    def to_host(cls) -> "Channel":
        """The channel the host gave this process."""
        # A program that this one starts must not have it.
        os.set_inheritable(WORKERS_END, False)
        return cls(socket.socket(fileno=WORKERS_END))

    def send(self, id: int, type: str, **fields: Any) -> None:
        """Sends a message."""
        # No NaN: JSON hasn't one. `values` sends such numbers as text.
        text = json.dumps({"id": id, "type": type, **fields}, allow_nan=False)
        data = text.encode()
        if len(data) > MAX_MESSAGE:
            raise ValueError(f"a message of {len(data)} bytes is longer than {MAX_MESSAGE}")
        with self._sending:
            self._end.sendall(_LENGTH.pack(len(data)) + data)

    def receive(self) -> Message:
        """Waits for the next message."""
        (length,) = _LENGTH.unpack(self._take(_LENGTH.size, at_start=True))
        if length > MAX_MESSAGE:
            raise ProtocolError(f"a message of {length} bytes is longer than {MAX_MESSAGE}")
        data = self._take(length)
        try:
            message = json.loads(data)
        except ValueError as e:
            raise ProtocolError(f"what came isn't JSON: {e}") from e
        if (
            not isinstance(message, dict)
            or type(message.get("id")) is not int
            or not isinstance(message.get("type"), str)
        ):
            raise ProtocolError("what came isn't a message")
        return message

    def _take(self, count: int, *, at_start: bool = False) -> bytes:
        """The next `count` bytes."""
        data = bytearray()
        while len(data) < count:
            more = self._end.recv(min(count - len(data), 1 << 20))
            if not more:
                if at_start and not data:
                    raise Closed
                raise ProtocolError("a message cut short")
            data += more
        return bytes(data)

    def listen(self) -> None:
        """From now on a thread receives. It answers pings, whatever this one is doing, and keeps
        the rest for `ask` and `serve`."""
        self._heard = heard = queue.SimpleQueue()

        def listen() -> None:
            try:
                while True:
                    message = self.receive()
                    if message["type"] == "ping":
                        self.send(message["id"], "done", value=None)
                    else:
                        heard.put(message)
            except Exception as e:
                heard.put(e)

        threading.Thread(target=listen, name="listen", daemon=True).start()

    def _hear(self) -> Message:
        """The next message."""
        if self._heard is None:
            return self.receive()
        heard = self._heard.get()
        if isinstance(heard, Exception):
            # For the next question, too.
            self._heard.put(heard)
            raise heard
        return heard

    def hello(self) -> None:
        """Tells the host that this worker has started."""
        self.ask("hello", protocol=PROTOCOL, sdk=__version__, python=platform.python_version())

    def ask(self, type: str, **fields: Any) -> Any:
        """Asks the host, and waits for its answer. A ping that comes first is answered."""
        id = self._next
        self._next += 1
        self.send(id, type, **fields)
        while True:
            message = self._hear()
            if message["type"] == "ping":
                self.send(message["id"], "done", value=None)
            elif message["type"] not in _ANSWERS or message["id"] != id:
                raise ProtocolError(f"`{message['type']}` came, when question {id} was asked")
            elif message["type"] == "cancelled":
                raise Cancelled
            elif message["type"] == "error":
                raise HostError(message.get("message", "it said nothing of why"))
            else:
                return message.get("value")

    def serve(self, answers: dict[str, Callable[[Message], Any]]) -> None:
        """Answers the host's questions, each by its type's function, until it closes the
        channel. A function that raises answers with the error, and the next is served."""
        while True:
            try:
                message = self._hear()
            except Closed:
                return
            if message["type"] == "ping":
                self.send(message["id"], "done", value=None)
                continue
            answer = answers.get(message["type"])
            if answer is None:
                self.send(
                    message["id"], "error", message=f"it answers no `{message['type']}`"
                )
                continue
            try:
                value = answer(message)
                self.send(message["id"], "done", value=value)
            except Cancelled:
                self.send(message["id"], "cancelled")
            except (Closed, ProtocolError, OSError):
                # The channel is of no more use.
                raise
            except Exception as e:
                why = f"{type(e).__name__}: {e}"
                self.send(message["id"], "error", message=why, trace=traceback.format_exc())
