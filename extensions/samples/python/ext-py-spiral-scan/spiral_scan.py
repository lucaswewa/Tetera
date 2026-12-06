"""`samples.py_spiral_scan`: frames along a spiral from where the stage is, into a dataset. It is
`ext-spiral-scan` in Python, and goes to the same positions. Each frame is named for its point on
the spiral, and the dataset keeps the spiral as its plan (P3.04a). The frames are written behind
the run, so each `add` returns at once: the result says how long they took."""

import math
import statistics
import time
from collections.abc import Iterator
from itertools import islice
from typing import Annotated

from tetera_ext import Between, Instrument, workflow

# How much of the frame's shorter side the spacing is, when none is given.
COVER = 0.9


@workflow(
    "samples.py_spiral_scan",
    "Takes frames along a spiral from where the stage is, into a dataset.",
)
def spiral_scan(
    instrument: Instrument,
    *,
    project: Annotated[str, "The project the dataset goes into."],
    name: Annotated[str, "The dataset's name."],
    frames: Annotated[int, Between(1, 10_000), "How many frames."],
    spacing_um: Annotated[
        float | None,
        Between(0.001, 1e6),
        "How far apart the spiral's turns are, and the frames along it, µm: nine tenths of the "
        "frame's shorter side when not given. The first frames are closer, as the spiral is "
        "most curled in its middle.",
    ] = None,
) -> dict:
    state = instrument.state()
    centre = state.position
    spacing = COVER * min(state.field) if spacing_um is None else spacing_um
    points = list(islice(spiral(spacing), frames))
    plan = {"kind": "spiral", "centre": list(centre), "spacing_um": spacing, "frames": frames}
    instrument.dataset(project, name, frames=frames, plan=plan)
    adds = []
    for n, (x, y) in enumerate(points):
        instrument.progress(n / frames, f"frame {n + 1} of {frames}")
        instrument.move_to(centre.x + x, centre.y + y, centre.z)
        with instrument.snap() as frame:
            began = time.perf_counter()
            instrument.add(frame, f"point {n + 1}")
            adds.append((time.perf_counter() - began) * 1e3)
    instrument.progress(1, "back to the middle")
    instrument.move_to(*centre)
    made = instrument.finish()
    return {
        "dataset": made.id,
        "frames": made.frames,
        "spacing_um": spacing,
        "add_ms": {"median": statistics.median_high(adds), "longest": max(adds)},
    }


def spiral(spacing: float) -> Iterator[tuple[float, float]]:
    """The points of an Archimedean spiral (r = bθ) from its middle: its turns `spacing` apart,
    and the points as far apart along it. Their angles are found from the spiral's length,
    b/2 (θ√(1 + θ²) + asinh θ), by Newton's method (E. W. Weisstein, "Archimedes' Spiral",
    MathWorld)."""
    angle, n = 0.0, 0
    while True:
        # Over b, the length to point n, and the length's slope.
        length = n * math.tau
        for _ in range(50):
            root = math.hypot(angle, 1.0)
            step = (0.5 * (angle * root + math.asinh(angle)) - length) / root
            angle -= step
            if abs(step) < 1e-12:
                break
        r = spacing / math.tau * angle
        yield r * math.cos(angle), r * math.sin(angle)
        n += 1
