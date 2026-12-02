"""A worker: imports an extension's module, and runs its nodes for the host (P2.04c, ADR-0028).

The host starts it in the extension's folder, with its end of the socket as descriptor 3:

    python -P -m tetera_ext.worker <module>
"""

import importlib
import os
import sys
from typing import Any

from . import nodes, values
from .protocol import Channel, Message


def serve(channel: Channel, found: dict[str, nodes.Node]) -> None:
    """Serves the host's questions with the nodes `found`, until it closes the channel."""

    def describe(_: Message) -> Any:
        return {"nodes": [node.describe() for node in found.values()]}

    def run(message: Message) -> Any:
        node = found.get(message["node"])
        if node is None:
            raise LookupError(f"there is no node `{message['node']}`")
        inputs = [values.read(v) for v in message["inputs"]]
        made = node.run(inputs, message["params"])
        return {"outputs": [values.write(channel, i, m) for i, m in enumerate(made)]}

    channel.serve({"describe": describe, "run": run})


def main() -> None:
    """Imports the module named, and serves."""
    channel = Channel.to_host()
    # After the SDK, so that no module of the extension's can stand in for it; before Python's
    # own, as for any program.
    sys.path.insert(1, os.getcwd())
    importlib.import_module(sys.argv[1])
    channel.hello()
    serve(channel, nodes.declared())


if __name__ == "__main__":
    main()
