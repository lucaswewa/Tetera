"""Each nucleus's measures, in µm, and its outline."""

import math

import numpy as np
import pytest

import measures
from drawn import ellipse


def test_a_discs_measures_are_in_um_through_the_pixel():
    shape = (60, 80)
    disc = ellipse(shape, (30, 25), (12, 12))
    labels = disc.astype(np.int32)
    # Darker to its right: its mean, 1.25, isn't its most.
    haematoxylin = np.where(disc, 1.25 + 0.01 * (np.arange(80) - 30), 0.1).astype(np.float32)
    [n] = measures.measured(labels, labels, haematoxylin, pixel_um=0.5)
    # Its pixels, each a quarter of a µm²: those whose centres lie within it, about π r².
    assert n.area == disc.sum() * 0.25
    assert n.area == pytest.approx(math.pi * 6.0**2, rel=0.03)
    assert n.perimeter == pytest.approx(2 * math.pi * 6.0, rel=0.05)
    assert n.eccentricity == pytest.approx(0.0, abs=0.05)
    assert n.haematoxylin == pytest.approx(1.25)
    # Its centre, from the edges: pixel 30 spans 30 to 31.
    assert (n.x, n.y) == (pytest.approx(30.5), pytest.approx(25.5))
    assert (n.number, n.cell_area, n.edge) == (1, n.area, False)


def test_an_ellipses_eccentricity_and_its_cells_area():
    shape = (60, 80)
    oval = ellipse(shape, (40, 30), (20, 10), angle=0.5)
    labels = oval.astype(np.int32)
    cell = ellipse(shape, (40, 30), (24, 14), angle=0.5).astype(np.int32)
    [n] = measures.measured(labels, cell, np.ones(shape, np.float32), pixel_um=0.2)
    assert n.eccentricity == pytest.approx(math.sqrt(1 - (10 / 20) ** 2), abs=0.01)
    assert n.area == pytest.approx(math.pi * 20 * 10 * 0.04, rel=0.02)
    assert n.cell_area == pytest.approx(cell.sum() * 0.04)


def test_nuclei_are_numbered_in_order_and_those_at_the_edge_said():
    labels = np.zeros((20, 30), np.int32)
    labels[5:9, 5:9] = 1
    labels[0:4, 12:16] = 2
    labels[10:14, 26:30] = 3
    found = measures.measured(labels, labels, np.zeros((20, 30), np.float32), pixel_um=1.0)
    assert [(n.number, n.edge, n.area) for n in found] == [
        (1, False, 16),
        (2, True, 16),
        (3, True, 16),
    ]
    none = np.zeros((4, 4), np.int32)
    assert measures.measured(none, none, np.zeros((4, 4)), 1.0) == []


def test_an_outline_runs_along_its_pixels_edge_its_corners_cut():
    labels = np.zeros((12, 12), np.int32)
    labels[3:7, 4:9] = 1  # x 4 to 9, y 3 to 7, from the edges
    [points] = measures.outlines(labels)
    assert len(points) >= 4
    for x, y in points:
        assert 4 - 1e-9 <= x <= 9 + 1e-9 and 3 - 1e-9 <= y <= 7 + 1e-9
        to_edge = min(abs(x - 4), abs(x - 9), abs(y - 3), abs(y - 7))
        assert to_edge <= 0.5 + 1e-9
    # Its area, by the shoelace: the 20 pixels', less its four corners' cut, an eighth each.
    xs, ys = np.array(points).T
    area = 0.5 * abs(np.dot(xs, np.roll(ys, 1)) - np.dot(ys, np.roll(xs, 1)))
    assert area == pytest.approx(19.5)


def test_outlines_follow_the_nuclei_and_reach_the_pictures_edge():
    labels = np.zeros((10, 10), np.int32)
    labels[0:3, 0:3] = 1
    labels[6:10, 6:10] = 2
    first, second = measures.outlines(labels)
    assert min(x for x, _ in first) == 0.0 and min(y for _, y in first) == 0.0
    assert max(x for x, _ in second) == 10.0 and max(y for _, y in second) == 10.0


def test_a_nucleus_of_one_pixel_still_has_a_polygon():
    labels = np.zeros((5, 5), np.int32)
    labels[2, 2] = 1
    [points] = measures.outlines(labels)
    assert len(points) >= 3
    assert all(2.0 <= x <= 3.0 and 2.0 <= y <= 3.0 for x, y in points)
