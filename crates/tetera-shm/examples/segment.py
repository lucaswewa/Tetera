"""The Python half of the `segment` example: inverts a 12-bit frame, from one segment into
another, in place, and prints how long that took, in ms."""

import sys
import time

import numpy as np

from tetera_ext import shm

given, made, height, width = sys.argv[1:]
shape = (int(height), int(width))
frame = shm.array(given, "uint16", shape)
out = shm.array(made, "uint16", shape, writable=True)
start = time.perf_counter()
np.subtract(4095, frame, out=out)
print(f"{(time.perf_counter() - start) * 1e3:.1f}")
