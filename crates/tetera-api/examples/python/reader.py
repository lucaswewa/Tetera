"""A Python workflow that reads saved datasets (P3.02a′): the twin of `ext-fixture-reader`'s,
for `dataset-reads` and the server's tests.

Its manifest doesn't ask for the `instrument` permission, so the server runs it as a compute
job, beside the microscope's jobs. Its package borrows `pyproject.toml` and `uv.lock` from
`ext-py-spiral-scan`, as it too needs only NumPy.
"""

import time

from tetera_ext import Instrument, Raw, artifacts, workflow


@workflow("fixture.py_reads", "Reads saved datasets, in Python, as its parameters say.")
def reads(
    instrument: Instrument,
    *,
    does: str = "reads",
    dataset: str = "",
    table: bool = False,
    index: int = 0,
):
    """`reads` reads every frame of `dataset`: where each was taken, and its samples added up.
    With `table`, it keeps a table of the positions with the dataset. `frame` reads frame
    `index` alone. `moves` tries to move the stage, which it may not. `waits` says how far it
    has got, over and over, until cancelled."""
    if does == "frame":
        with instrument.read_frame(dataset, index) as frame:
            return {"at": list(frame.position)}
    if does == "moves":
        instrument.move_to(0, 0, 0)
    if does == "waits":
        while True:
            instrument.progress(0.5, "waiting")
            time.sleep(0.005)
    about = instrument.dataset_info(dataset)
    positions, sums = [], []
    for index in range(about.frames):
        with instrument.read_frame(dataset, index) as frame:
            positions.append(list(frame.position))
            samples = frame.image.sites if isinstance(frame.image, Raw) else frame.image
            sums.append(int(samples.sum()))
        instrument.progress((index + 1) / about.frames, "reading")
    if table:
        columns = [artifacts.Column(axis, unit="µm") for axis in ("x", "y", "z")]
        artifacts.table(
            "positions, from Python",
            columns,
            positions,
            summary="Where each frame was taken.",
            dataset=dataset,
        )
    return {
        "frames": about.frames,
        "bayer": about.bayer,
        "objective": None if about.objective is None else about.objective.name,
        "positions": positions,
        "sums": sums,
    }
