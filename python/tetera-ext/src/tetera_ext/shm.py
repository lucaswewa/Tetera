"""The host's shared memory, as NumPy arrays (P2.04a, ADR-0028).

The host makes each segment and owns it; a worker only maps it, by its name. An array here
shares the segment's memory: nothing is copied. An input's is read-only, an output's is
written in place.

The segments are mapped with `mmap`, not `multiprocessing.shared_memory`, whose tracker
unlinks segments it didn't make before Python 3.13.
"""

import math
import mmap
import os
import re
from collections import OrderedDict
from typing import Any

import numpy as np

# Where Linux keeps shared memory by its name.
_FOLDER = "/dev/shm"

# A name as the host gives one. Nothing else is opened: no path, no other program's memory.
_NAME = re.compile(r"tetera-[0-9]+-[0-9]+")

# The samples a segment holds: 8-bit, 16-bit and float, little-endian.
_SAMPLES = ("|u1", "<u2", "<f4")


class SegmentError(ValueError):
    """A segment that can't be mapped as asked, saying why."""


def array(
    name: str,
    dtype: Any,
    shape: tuple[int, ...],
    *,
    offset: int = 0,
    writable: bool = False,
    maps: "Maps | None" = None,
) -> np.ndarray:
    """The samples of segment `name` from byte `offset`, sharing its memory.

    Read-only unless `writable`: a step's inputs are the host's to change. The memory stays
    mapped for as long as the array, or a view of it, is held; and for longer, if it is one
    of `maps`'.
    """
    if _NAME.fullmatch(name) is None:
        raise SegmentError(f"{name!r} isn't a segment's name")
    sample = np.dtype(dtype)
    if sample.str not in _SAMPLES:
        raise SegmentError(f"a segment holds no samples of type {sample}")
    if not shape or any(n < 1 for n in shape):
        raise SegmentError(f"an array of shape {shape} holds nothing")
    if offset < 0 or offset % sample.itemsize != 0:
        raise SegmentError(f"byte {offset} isn't where a sample of type {sample} can be")
    # Python's own numbers: they can't wrap around, as NumPy's can.
    count = math.prod(int(n) for n in shape)
    end = offset + count * sample.itemsize

    mapped = _map(name, end, writable) if maps is None else maps.get(name, end, writable)
    return np.frombuffer(mapped, sample, count, offset).reshape(shape)


class Maps:
    """Segments kept mapped from one call to the next, as the host uses them again: mapping
    40 MB takes longer than copying it. The last few used are kept (P2.05)."""

    def __init__(self, kept: int = 8) -> None:
        self._kept = kept
        self._maps: OrderedDict[tuple[str, bool], mmap.mmap] = OrderedDict()

    def get(self, name: str, needed: int, writable: bool) -> mmap.mmap:
        """Segment `name`, mapped, if it holds the bytes `needed`."""
        key = (name, writable)
        mapped = self._maps.get(key)
        if mapped is None:
            mapped = _map(name, needed, writable)
            self._maps[key] = mapped
            if len(self._maps) > self._kept:
                # An array that still uses it keeps it.
                self._maps.popitem(last=False)
        elif len(mapped) < needed:
            raise SegmentError(f"segment {name} holds {len(mapped)} bytes, fewer than {needed}")
        self._maps.move_to_end(key)
        return mapped


def _map(name: str, needed: int, writable: bool) -> mmap.mmap:
    """Segment `name` mapped whole, if it holds the bytes `needed`."""
    access = os.O_RDWR if writable else os.O_RDONLY
    try:
        fd = os.open(f"{_FOLDER}/{name}", access | os.O_CLOEXEC | os.O_NOFOLLOW)
    except OSError as e:
        raise SegmentError(f"segment {name} can't be opened: {e.strerror}") from e
    try:
        size = os.fstat(fd).st_size
        if size < needed:
            raise SegmentError(f"segment {name} holds {size} bytes, fewer than {needed}")
        prot = mmap.PROT_READ | (mmap.PROT_WRITE if writable else 0)
        return mmap.mmap(fd, size, flags=mmap.MAP_SHARED, prot=prot)
    finally:
        os.close(fd)
