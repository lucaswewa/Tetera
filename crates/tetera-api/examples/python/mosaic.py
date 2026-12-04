"""A Python workflow that writes a pyramid larger than memory, a tile at a time (P3.02d′): the
twin of `ext-fixture-artifacts`' tiles, for `large-pyramid -- --python`.

Its manifest doesn't ask for the `instrument` permission, so the server runs it as a compute
job. Its package borrows `pyproject.toml` and `uv.lock` from `ext-py-spiral-scan`, as it too
needs only NumPy.
"""

import numpy as np

from tetera_ext import Instrument, artifacts, workflow


@workflow("fixture.py_mosaic", "Writes a colour pyramid in tiles, its progress told.")
def mosaic(instrument: Instrument, *, width: int, height: int, tile: int, dataset: str):
    """Sample `c` at (x, y) is `x + 2 y + 85 c`, modulo 256, as `ext-fixture-artifacts` makes
    it. Only one tile is in memory at a time."""
    across, down = -(-width // tile), -(-height // tile)
    channel = np.arange(3, dtype=np.uint32) * 85
    with artifacts.pyramid_by_regions(
        "mosaic", (width, height), channels=3, dataset=dataset
    ) as pyramid:
        for n in range(across * down):
            x, y = n % across * tile, n // across * tile
            xs = np.arange(x, min(x + tile, width), dtype=np.uint32)
            ys = np.arange(y, min(y + tile, height), dtype=np.uint32)
            samples = xs[None, :, None] + 2 * ys[:, None, None] + channel
            pyramid.region(x, y, (samples % 256).astype(np.uint8))
            instrument.progress((n + 1) / (across * down), f"tile {n + 1} of {across * down}")
    return [pyramid.id]
