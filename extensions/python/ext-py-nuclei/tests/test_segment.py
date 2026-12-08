"""The nuclei, step by step, on pictures made by hand; and their cells."""

import numpy as np
import pytest

import segment
from drawn import ellipse


def test_the_level_is_otsus_between_two_classes_never_below_the_least():
    values = np.concatenate([np.full(300, 0.1), np.full(100, 1.5)]).reshape(20, 20)
    at = segment.level(values.astype(np.float32), least=0.3)
    assert 0.1 < at < 1.5
    assert ((values > at) == (values == 1.5)).all()
    # Two classes both below the least: nothing is above the level.
    assert segment.level((values / 10).astype(np.float32), least=0.3) == 0.3
    # One value alone.
    assert segment.level(np.full((3, 3), 0.7, np.float32), least=0.3) == pytest.approx(0.7)


def test_a_hole_up_to_its_size_is_filled_and_one_larger_is_kept():
    drawn = np.zeros((30, 40), np.float32)
    drawn[5:25, 5:35] = 1.0
    drawn[10:12, 10:12] = 0.0  # 4 pixels
    drawn[10:13, 20:23] = 0.0  # 9 pixels
    inside = segment.mask(drawn, 0.5, holes_px=5, smallest_px=1)
    assert inside[10:12, 10:12].all()
    assert not inside[10:13, 20:23].any()
    # Up to its size: a hole of exactly 4 pixels with 4.
    assert segment.mask(drawn, 0.5, holes_px=4, smallest_px=1)[10:12, 10:12].all()
    assert not segment.mask(drawn, 0.5, holes_px=3.9, smallest_px=1)[10:12, 10:12].any()


def test_holes_that_touch_by_a_corner_are_two():
    drawn = np.ones((12, 12), np.float32)
    # Two holes of 3 pixels each, an L and its turn, touching at two corners: 6 if joined.
    for y, x in [(3, 3), (3, 4), (4, 3), (4, 5), (5, 5), (5, 4)]:
        drawn[y, x] = 0.0
    assert segment.mask(drawn, 0.5, holes_px=5, smallest_px=1).all()


def test_a_speck_smaller_than_the_smallest_is_removed_and_one_as_large_kept():
    drawn = np.zeros((20, 20), np.float32)
    drawn[2:4, 2:5] = 1.0  # 6 pixels
    drawn[10:12, 10:12] = 1.0  # 4 pixels
    drawn[15, 15] = drawn[16, 16] = 1.0  # 2 pixels, joined by a corner
    inside = segment.mask(drawn, 0.5, holes_px=0, smallest_px=5.5)
    assert inside.sum() == 6 and inside[2:4, 2:5].all()
    assert segment.mask(drawn, 0.5, holes_px=0, smallest_px=4).sum() == 10
    # Joined by a corner, the two pixels are one part of 2.
    assert segment.mask(drawn, 0.5, holes_px=0, smallest_px=2).sum() == 12
    assert segment.mask(drawn, 0.5, holes_px=0, smallest_px=0).sum() == 12


def test_the_distance_is_to_the_nearest_pixel_outside_in_um():
    inside = np.zeros((9, 9), bool)
    inside[2:7, 2:7] = True
    far = segment.distance(inside, pixel_um=0.5)
    assert far[4, 4] == pytest.approx(1.5)
    assert far[2, 4] == pytest.approx(0.5)
    assert far[0, 0] == 0.0


def two_touching_discs(apart: float) -> np.ndarray:
    """Two discs of radius 10 pixels, their centres `apart` pixels from each other."""
    shape = (40, 70)
    left = ellipse(shape, (20, 20), (10, 10))
    return left | ellipse(shape, (20 + apart, 20), (10, 10))


def test_two_touching_discs_are_split_along_their_neck():
    inside = two_touching_discs(16)
    labels = segment.nuclei(inside, pixel_um=0.25, h_um=0.5)
    assert sorted(np.unique(labels).tolist()) == [0, 1, 2]
    assert ((labels > 0) == inside).all()
    # Each disc's centre in a nucleus of its own, the split at the neck's middle, x = 28.
    assert labels[20, 20] != labels[20, 36]
    for x in range(12, 28):
        assert labels[20, x] == labels[20, 20]
    for x in range(29, 46):
        assert labels[20, x] == labels[20, 36]


def test_two_discs_whose_neck_is_too_wide_for_h_stay_one():
    # 16 pixels apart, each disc's middle is 2.51 µm from the nearest pixel outside, and the
    # neck's 1.75: 0.76 µm higher. With h above that, they are one nucleus, as high as each
    # other as they are.
    inside = two_touching_discs(16)
    far = segment.distance(inside, 0.25)
    assert (far[20, 20], far[20, 28]) == (pytest.approx(2.512, abs=1e-3), 1.75)
    assert segment.nuclei(inside, pixel_um=0.25, h_um=0.8).max() == 1
    assert segment.nuclei(inside, pixel_um=0.25, h_um=0.7).max() == 2


def test_a_part_without_a_marker_of_its_own_is_one_nucleus():
    inside = ellipse((30, 30), (15, 15), (8, 8))
    # Its middle stands 2 µm high: no h-maximum of 5.
    assert segment.markers(segment.distance(inside, 0.25), 5.0).max() == 0
    labels = segment.nuclei(inside, pixel_um=0.25, h_um=5.0)
    assert labels.max() == 1 and ((labels == 1) == inside).all()


def test_nothing_inside_is_no_nucleus():
    assert segment.nuclei(np.zeros((8, 8), bool), pixel_um=0.25, h_um=0.5).max() == 0


def test_each_cell_grows_from_its_nucleus_without_overlapping_its_neighbour():
    labels = np.zeros((20, 60), np.int32)
    labels[8:12, 10:14] = 1
    labels[8:12, 22:26] = 2
    labels[8:12, 50:54] = 3
    grown = segment.cells(labels, pixel_um=0.5, cell_um=2.0)
    # 2 µm is 4 pixels; nuclei 1 and 2 are 8 apart, so their cells meet halfway.
    assert (grown[labels > 0] == labels[labels > 0]).all()
    assert grown[10, 6] == 1 and grown[10, 5] == 0
    assert grown[10, 17] == 1 and grown[10, 18] == 2
    assert grown[10, 46] == 3 and grown[10, 45] == 0
    assert grown[3, 11] == 0 and grown[4, 11] == 1
    assert (segment.cells(labels, pixel_um=0.5, cell_um=0.0) == labels).all()
