"""The Python half of the `shm` example: a worker with one node, `invert`, which inverts 12-bit
frames."""

import time

import numpy as np

from tetera_ext import protocol, values


def run(message):
    (frame,) = (values.read(v) for v in message["inputs"])
    start = time.perf_counter()
    inverted = values.Raw(np.subtract(4095, frame.sites), frame.tile, frame.bits)
    ms = (time.perf_counter() - start) * 1e3
    return {"outputs": [values.write(channel, i, v) for i, v in enumerate([inverted, ms])]}


channel = protocol.Channel.to_host()
print("this stray print breaks nothing")
channel.hello()
channel.serve({"run": run})
