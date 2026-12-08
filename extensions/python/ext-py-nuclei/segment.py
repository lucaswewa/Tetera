"""The nuclei, from the haematoxylin's amounts: Otsu's level (1979), holes filled and specks
removed, and touching nuclei split by the watershed of the distance transform from its
h-maxima (Vincent and Soille, 1991; Beucher and Meyer, 1993; Soille, 2003). Then each nucleus's
cell, the nucleus grown without overlapping its neighbours."""

import math

import numpy as np
from scipy import ndimage
from skimage import filters, measure, morphology, segmentation

EIGHT = 2
"""Pixels that touch by a side or a corner are joined: scikit-image's connectivity 2."""
FOUR = 1
"""By a side alone: a hole's, so that it is not joined across the corner of its nucleus."""


def level(haematoxylin: np.ndarray, least: float) -> float:
    """Otsu's level on the haematoxylin, over 256 bins from its least to its most; never below
    `least`. A picture of one value has that value's."""
    low, high = float(haematoxylin.min()), float(haematoxylin.max())
    otsu = low if low == high else float(filters.threshold_otsu(haematoxylin, nbins=256))
    return max(otsu, least)


def mask(haematoxylin: np.ndarray, at: float, holes_px: float, smallest_px: float) -> np.ndarray:
    """The pixels above level `at`; holes of up to `holes_px` pixels filled, then parts of
    fewer than `smallest_px` removed."""
    above = haematoxylin > at
    filled = morphology.remove_small_holes(
        above, max_size=math.floor(holes_px), connectivity=FOUR
    )
    kept = math.ceil(smallest_px) - 1
    if kept < 1:
        return filled
    return morphology.remove_small_objects(filled, max_size=kept, connectivity=EIGHT)


def distance(inside: np.ndarray, pixel_um: float) -> np.ndarray:
    """Each pixel of `inside`'s exact Euclidean distance to the nearest pixel outside it, µm;
    0 outside."""
    return ndimage.distance_transform_edt(inside, sampling=pixel_um)


def markers(far: np.ndarray, h: float) -> np.ndarray:
    """The h-maxima of distance `far`, numbered from 1: the regional maxima of `far`
    reconstructed by dilation from itself less `h`, each connected one a marker."""
    raised = morphology.reconstruction(far - h, far, method="dilation")
    # Not scikit-image's `h_maxima`, which keeps the top h of every dome, so that two equal
    # peaks joined by a shallow saddle stay two at any h.
    tops = morphology.local_maxima(raised, connectivity=EIGHT, allow_borders=True)
    return measure.label(tops, connectivity=EIGHT)


def nuclei(inside: np.ndarray, pixel_um: float, h_um: float) -> np.ndarray:
    """The nuclei of mask `inside`, numbered from 1: the watershed of its negated distance from
    its markers. A part of the mask with no marker is one nucleus."""
    far = distance(inside, pixel_um)
    seeds = markers(far, h_um)
    labels = segmentation.watershed(-far, seeds, connectivity=EIGHT, mask=inside)
    left = inside & (labels == 0)
    if left.any():
        parts, _ = ndimage.label(left, structure=np.ones((3, 3)))
        labels[left] = parts[left] + labels.max()
    return labels


def cells(labels: np.ndarray, pixel_um: float, cell_um: float) -> np.ndarray:
    """Each nucleus of `labels` grown by up to `cell_um`, each pixel going to the nearest
    nucleus within it, so that no two overlap."""
    return segmentation.expand_labels(labels, distance=cell_um, spacing=pixel_um)
