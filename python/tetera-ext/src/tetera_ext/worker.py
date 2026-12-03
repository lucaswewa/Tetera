"""A worker: imports an extension's module, and runs its nodes for the host (P2.04c, ADR-0028).

The host starts it in the extension's folder, with its end of the socket as descriptor 3:

    python -P -m tetera_ext.worker <module>
"""

import importlib
import os
import select
import sys
import threading
import time
from typing import Any

from . import nodes, schema, shm, values
from .protocol import WORKERS_END, Channel, Message


def serve(channel: Channel, found: dict[str, nodes.Node]) -> None:
    """Serves the host's questions with the nodes `found`, until it closes the channel."""

    def describe(_: Message) -> Any:
        return {"nodes": [node.describe() for node in found.values()]}

    def named(message: Message) -> nodes.Node:
        node = found.get(message["node"])
        if node is None:
            raise LookupError(f"there is no node `{message['node']}`")
        return node

    def check(message: Message) -> None:
        schema.check(named(message).parameters, message["params"])

    def run(message: Message) -> Any:
        node = named(message)
        inputs = [values.read(v, maps) for v in message["inputs"]]
        start = time.perf_counter()
        made = node.run(inputs, message["params"])
        work_ms = (time.perf_counter() - start) * 1e3
        outputs = [values.write(channel, i, m, maps) for i, m in enumerate(made)]
        return {"outputs": outputs, "work_ms": work_ms}

    maps = shm.Maps()
    channel.serve({"describe": describe, "check": check, "run": run})


def end_with_host() -> None:
    """Ends this process when the host's end of the socket closes, even in the middle of a
    node: a host that is killed can't stop its workers."""
    closed = select.poll()
    # No event is asked for, as a hang-up is always told.
    closed.register(WORKERS_END, 0)

    def wait() -> None:
        closed.poll()
        os._exit(0)

    threading.Thread(target=wait, name="end-with-host", daemon=True).start()


def main() -> None:
    """Imports the module named, and serves."""
    channel = Channel.to_host()
    end_with_host()
    # After the SDK, so that no module of the extension's can stand in for it; before Python's
    # own, as for any program.
    sys.path.insert(1, os.getcwd())
    importlib.import_module(sys.argv[1])
    channel.hello()
    serve(channel, nodes.declared())


if __name__ == "__main__":
    main()
