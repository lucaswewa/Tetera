"""An H&E picture's stains, by colour deconvolution (Ruifrok and Johnston, 2001): each pixel's
optical densities in red, green and blue, as a sum of each stain's amount times its densities."""

import numpy as np

HAEMATOXYLIN = (0.650, 0.704, 0.286)
"""Haematoxylin's optical density in red, green and blue, for a unit of it (Ruifrok and
Johnston, 2001)."""
EOSIN = (0.072, 0.990, 0.105)
"""Eosin's."""
LEAST_LIGHT = 1e-3
"""The least light let through that has a density: below it, the density is held at 3."""


def linear(samples: np.ndarray) -> np.ndarray:
    """8-bit sRGB samples made linear, 0 to 1, by sRGB's curve (IEC 61966-2-1)."""
    c = np.asarray(samples, dtype=np.float64) / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def density(samples: np.ndarray) -> np.ndarray:
    """The optical density of 8-bit sRGB samples: −log₁₀ of the light let through, the glass's
    being 1 once the flat is applied."""
    return -np.log10(np.maximum(linear(samples), LEAST_LIGHT))


def matrix() -> np.ndarray:
    """The stains' unit vectors as rows: haematoxylin, eosin, and their cross product for what
    neither explains."""
    h, e = (np.array(v) / np.linalg.norm(v) for v in (HAEMATOXYLIN, EOSIN))
    rest = np.cross(h, e)
    return np.array([h, e, rest / np.linalg.norm(rest)])


# Each 8-bit sample's density, and the inverse of the stains' matrix: an amount is the
# densities times a column of it.
_DENSITY = density(np.arange(256))
_UNMIX = np.linalg.inv(matrix())


def amount(rgb: np.ndarray, stain: int) -> np.ndarray:
    """The amount of stain `stain`, 0 haematoxylin, 1 eosin, 2 neither, at each pixel of `rgb`,
    8-bit sRGB, rows by columns by 3: each channel's densities looked up, then weighed."""
    if rgb.dtype != np.uint8 or rgb.ndim != 3 or rgb.shape[2] != 3:
        raise ValueError(f"an H&E picture is 8-bit, 3 channels, not {rgb.dtype} of {rgb.shape}")
    weights = (_DENSITY * _UNMIX[c, stain] for c in range(3))
    tables = [w.astype(np.float32) for w in weights]
    out = tables[0][rgb[:, :, 0]]
    out += tables[1][rgb[:, :, 1]]
    out += tables[2][rgb[:, :, 2]]
    return out


def amounts(rgb: np.ndarray) -> np.ndarray:
    """Every stain's amount, rows by columns by 3: haematoxylin, eosin, and neither."""
    return np.stack([amount(rgb, k) for k in range(3)], axis=2)
