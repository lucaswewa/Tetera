"""`nuclei.find` (P3.08): an H&E picture's nuclei and cells, found and measured. The method is
in the phase's notes, its steps in `stains`, `segment` and `measures`."""

from typing import Annotated

import numpy as np

import measures
import segment
import stains
from tetera_ext import Between, Image, artifacts, node

MOST = 65_535
"""The most nuclei a picture may have: its labels are 16-bit."""


@node("nuclei.find", "Finds the nuclei and cells of an H&E picture, and measures them.")
def find(
    image: Image(channels=3, sample="u8", summary="An H&E picture: 8-bit sRGB, its flat applied."),
    *,
    pixel_size_um: Annotated[float, Between(0.01, 10.0), "The picture's pixel, µm."],
    least: Annotated[
        float, Between(0.0, 5.0), "The least haematoxylin a nucleus has: the level's floor."
    ] = 0.3,
    smallest_um2: Annotated[float, Between(0.0, 1000.0), "Specks smaller are removed, µm²."] = 6.0,
    holes_um2: Annotated[float, Between(0.0, 1000.0), "Holes up to this are filled, µm²."] = 5.0,
    h_um: Annotated[
        float,
        Between(0.01, 10.0),
        "How much higher than the saddle to its neighbour a nucleus's middle stands, in its "
        "distance from the edge, µm.",
    ] = 0.5,
    cell_um: Annotated[float, Between(0.0, 50.0), "How far each nucleus grows, µm."] = 4.0,
) -> {"image": Image(like="image"), "nuclei": float}:
    pixel_area = pixel_size_um**2
    haematoxylin = stains.amount(image, 0)
    at = segment.level(haematoxylin, least)
    inside = segment.mask(haematoxylin, at, holes_um2 / pixel_area, smallest_um2 / pixel_area)
    labels = segment.nuclei(inside, pixel_size_um, h_um)
    count = int(labels.max())
    if count > MOST:
        raise ValueError(f"the picture has {count} nuclei, more than its labels hold, {MOST}")
    grown = segment.cells(labels, pixel_size_um, cell_um)
    found = measures.measured(labels, grown, haematoxylin, pixel_size_um)

    height, width = labels.shape
    columns = [
        artifacts.Column("nucleus", "integer"),
        artifacts.Column("x", unit="px", summary="Its centre's, from the left edge."),
        artifacts.Column("y", unit="px", summary="Its centre's, from the top edge."),
        artifacts.Column("area", unit="µm²"),
        artifacts.Column("perimeter", unit="µm"),
        artifacts.Column("eccentricity", summary="Of the ellipse of its moments: 0 a circle."),
        artifacts.Column("haematoxylin", summary="Its mean amount."),
        artifacts.Column("cell_area", unit="µm²", summary="Its cell's."),
        artifacts.Column("edge", "integer", summary="1 if it touches the picture's edge."),
    ]
    rows = [
        [n.number, n.x, n.y, n.area, n.perimeter, n.eccentricity, n.haematoxylin, n.cell_area]
        + [int(n.edge)]
        for n in found
    ]
    table = artifacts.table("nuclei", columns, rows)
    shapes = [
        artifacts.polygon(points, str(n.number), area=round(n.area, 3))
        for n, points in zip(found, measures.outlines(labels), strict=True)
    ]
    outlines = artifacts.annotations("outlines", shapes, size=(width, height))
    for name, numbered, what in [("labels", labels, "nucleus's"), ("cells", grown, "cell's")]:
        sixteen = numbered.astype(np.uint16)
        artifacts.image(name, sixteen, pixel_size_um=pixel_size_um, summary=f"Each {what} number.")
    median = float(np.median([n.area for n in found])) if found else 0.0
    text = (
        f"# Nuclei\n\n{count} nuclei, their median area {median:.1f} µm², above a level of "
        f"{at:.3f} haematoxylin.\n"
    )
    artifacts.report("summary", text, shows=[table, outlines])
    return image, float(count)
