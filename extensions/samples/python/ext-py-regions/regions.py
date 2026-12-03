"""`samples.py_regions`: the regions of an image that are brighter than a level, as a table, boxes
and a mask (P2.07a″)."""

from typing import Annotated

import numpy as np

from tetera_ext import Between, Image, artifacts, node


def label(mask: np.ndarray) -> np.ndarray:
    """Each region of `mask` numbered, from 1: pixels that touch by a side are in the same one.

    The runs of each row are joined with those they touch in the row above: union-find, as in
    Wu, Otoo and Suzuki, "Optimizing two-pass connected-component labeling algorithms" (2009).
    """
    parent: list[int] = []

    def root(run: int) -> int:
        while parent[run] != run:
            parent[run] = parent[parent[run]]
            run = parent[run]
        return run

    runs, above = [], []
    for y, row in enumerate(mask):
        edges = np.flatnonzero(np.diff(row, prepend=False, append=False))
        here = []
        for start, end in zip(edges[::2].tolist(), edges[1::2].tolist(), strict=True):
            run = len(parent)
            parent.append(run)
            for other, left, right in above:
                if left < end and start < right:
                    parent[root(run)] = root(other)
            here.append((run, start, end))
            runs.append((run, y, start, end))
        above = here
    labels = np.zeros(mask.shape, dtype=np.int64)
    numbers: dict[int, int] = {}
    for run, y, start, end in runs:
        labels[y, start:end] = numbers.setdefault(root(run), len(numbers) + 1)
    return labels


@node("samples.py_regions", "Finds the regions brighter than a level, and measures them.")
def regions(
    image: Image(channels=1, summary="A grey image."),
    *,
    level: Annotated[float, "Pixels above it are in a region."] = 128.0,
    smallest: Annotated[int, Between(1, 1_000_000), "The fewest pixels in a region."] = 4,
) -> {"image": Image(like="image"), "regions": float}:
    labels = label(image > level)
    areas = np.bincount(labels.ravel())
    kept = [n for n in range(1, len(areas)) if areas[n] >= smallest]

    rows, boxes = [], []
    for number, n in enumerate(kept, 1):
        ys, xs = np.nonzero(labels == n)
        rows.append([number, int(areas[n]), xs.mean(), ys.mean(), image[ys, xs].mean()])
        left, top = xs.min(), ys.min()
        size = (xs.max() - left + 1, ys.max() - top + 1)
        boxes.append(artifacts.box(left, top, *size, str(number), area=int(areas[n])))

    height, width = image.shape
    columns = [
        artifacts.Column("region", "integer"),
        artifacts.Column("area", "integer", unit="px", summary="How many pixels it has."),
        artifacts.Column("x", unit="px", summary="Its centre's x."),
        artifacts.Column("y", unit="px", summary="Its centre's y."),
        artifacts.Column("mean", summary="Its pixels' mean."),
    ]
    table = artifacts.table("regions", columns, rows)
    outlines = artifacts.annotations("outlines", boxes, size=(width, height))
    mask = np.isin(labels, kept).astype("uint8") * 255
    artifacts.image("mask", mask)
    text = f"# Regions\n\n{len(kept)} regions are brighter than {level:g}.\n"
    artifacts.report("summary", text, shows=[table, outlines])
    return image, len(kept)
