"""The stains: sRGB made linear, its density, and each stain's amount."""

import numpy as np
import pytest

import stains
from drawn import picture


def test_samples_are_made_linear_by_srgbs_curve_either_side_of_its_knee():
    # 10 / 255 is below the knee, 0.04045; 11 / 255 above it.
    assert stains.linear(np.array([0, 10, 11, 255])) == pytest.approx(
        [0.0, 10 / 255 / 12.92, ((11 / 255 + 0.055) / 1.055) ** 2.4, 1.0]
    )


def test_the_glass_has_no_density_and_the_darkest_samples_are_held_at_3():
    assert stains.density(np.array([255]))[0] == pytest.approx(0.0, abs=1e-12)
    # Sample 1 is 0.0003 of the light: below a thousandth, so held.
    assert stains.density(np.array([0, 1])).tolist() == [3.0, 3.0]
    assert stains.density(np.array([128]))[0] == pytest.approx(0.6658, abs=1e-4)


def test_the_matrix_is_of_unit_vectors_the_third_across_both():
    m = stains.matrix()
    assert np.linalg.norm(m, axis=1) == pytest.approx([1.0, 1.0, 1.0])
    assert m[2] @ m[0] == pytest.approx(0.0, abs=1e-12)
    assert m[2] @ m[1] == pytest.approx(0.0, abs=1e-12)
    h = np.array(stains.HAEMATOXYLIN)
    assert m[0] == pytest.approx(h / np.linalg.norm(h))


@pytest.mark.parametrize(
    "haematoxylin, eosin", [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.5, 0.8), (1.2, 0.3)]
)
def test_each_stains_amount_is_found_from_colours_made_of_known_amounts(haematoxylin, eosin):
    rgb = picture(np.full((2, 3), haematoxylin), eosin)
    found = stains.amounts(rgb)
    assert found.shape == (2, 3, 3) and found.dtype == np.float32
    # The vectors are nearly unit, so an amount is found nearly as drawn; 8 bits round it.
    h_norm, e_norm = (np.linalg.norm(v) for v in (stains.HAEMATOXYLIN, stains.EOSIN))
    assert found[0, 0] == pytest.approx([haematoxylin * h_norm, eosin * e_norm, 0.0], abs=0.02)
    assert (found == found[0, 0]).all()
    assert stains.amount(rgb, 0) == pytest.approx(found[:, :, 0])


def test_haematoxylin_and_eosin_are_told_apart():
    blue = stains.amounts(picture(np.array([[1.0]]), 0.0))[0, 0]
    pink = stains.amounts(picture(np.array([[0.0]]), 1.0))[0, 0]
    assert blue[0] > 0.9 and abs(blue[1]) < 0.05
    assert pink[1] > 0.9 and abs(pink[0]) < 0.05


@pytest.mark.parametrize(
    "rgb",
    [np.zeros((2, 2, 3), np.uint16), np.zeros((2, 2), np.uint8), np.zeros((2, 2, 4), np.uint8)],
)
def test_a_picture_not_of_8_bit_colour_is_refused(rgb):
    with pytest.raises(ValueError, match="8-bit, 3 channels"):
        stains.amount(rgb, 0)
