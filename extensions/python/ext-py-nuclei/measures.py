"""Each nucleus measured, in µm through the pixel's size, and its outline as a polygon."""

from dataclasses import dataclass

import numpy as np
from skimage import measure


@dataclass(frozen=True)
class Nucleus:
    """A nucleus's measures."""

    number: int
    x: float
    """Its centre, pixels from the picture's left and top edges: pixel `i` spans `i` to `i + 1`,
    as an annotation's shapes do."""
    y: float
    area: float
    """µm²."""
    perimeter: float
    """µm."""
    eccentricity: float
    """Of the ellipse with its second moments: 0 for a circle."""
    haematoxylin: float
    """Its mean amount."""
    cell_area: float
    """Its cell's, µm²."""
    edge: bool
    """Whether it touches the picture's edge, where it may be cut."""


def measured(
    labels: np.ndarray, cells: np.ndarray, haematoxylin: np.ndarray, pixel_um: float
) -> list[Nucleus]:
    """Each nucleus of `labels`, numbered from 1 with none missing, its cell in `cells`."""
    cell_px = np.bincount(cells.ravel(), minlength=int(labels.max()) + 1)
    rim = np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]])
    at_edge = set(np.unique(rim).tolist())
    found = []
    for region in measure.regionprops(labels, intensity_image=haematoxylin):
        row, column = region.centroid
        found.append(
            Nucleus(
                number=region.label,
                x=float(column) + 0.5,
                y=float(row) + 0.5,
                area=float(region.area) * pixel_um**2,
                perimeter=float(region.perimeter) * pixel_um,
                eccentricity=float(region.eccentricity),
                haematoxylin=float(region.intensity_mean),
                cell_area=float(cell_px[region.label]) * pixel_um**2,
                edge=region.label in at_edge,
            )
        )
    return found


def outlines(labels: np.ndarray) -> list[list[tuple[float, float]]]:
    """Each nucleus's outline, in its number's order, (x, y) in pixels from the picture's left
    and top edges, through its pixels' edge: the contour of its mask halfway between the pixels
    in and out, kept to within a quarter of a pixel of it."""
    return [outline(region.image, *region.bbox[:2]) for region in measure.regionprops(labels)]


def outline(inside: np.ndarray, top: int, left: int) -> list[tuple[float, float]]:
    """The outline of mask `inside`, whose top left pixel is at (`left`, `top`)."""
    # A pixel's margin all round, so that the contour closes at the picture's edge too.
    padded = np.pad(inside.astype(np.float64), 1)
    longest = max(measure.find_contours(padded, 0.5), key=len)
    # A pixel's contour is a diamond, its corners half a pixel from its middle: kept whole.
    kept = measure.approximate_polygon(longest, tolerance=0.25)
    # The contour runs through the pixels' centres' coordinates, closed, its last point its
    # first; a pixel's edge is half a pixel from its centre.
    return [(float(c + left - 0.5), float(r + top - 0.5)) for r, c in kept[:-1]]
