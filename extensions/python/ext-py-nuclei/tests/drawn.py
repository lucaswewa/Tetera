"""Pictures for the tests, drawn from known amounts of each stain, as the simulator draws its
section (P1.11a): Beer–Lambert in each channel, then sRGB's curve, in 8 bits."""

import numpy as np

import stains


def picture(haematoxylin: np.ndarray, eosin: np.ndarray | float = 0.0) -> np.ndarray:
    """The 8-bit sRGB picture of each pixel's amounts of haematoxylin and eosin."""
    h = np.asarray(haematoxylin, dtype=np.float64)
    e = np.broadcast_to(np.asarray(eosin, dtype=np.float64), h.shape)
    od = h[..., None] * np.array(stains.HAEMATOXYLIN) + e[..., None] * np.array(stains.EOSIN)
    light = 10.0 ** (-od)
    encoded = np.where(light <= 0.0031308, 12.92 * light, 1.055 * light ** (1 / 2.4) - 0.055)
    return np.round(np.clip(encoded, 0, 1) * 255).astype(np.uint8)


def ellipse(
    shape: tuple[int, int], centre: tuple[float, float], axes: tuple[float, float], angle=0.0
) -> np.ndarray:
    """The pixels of an ellipse, its centre (x, y) and semi-axes in pixels, turned by `angle`
    radians: those whose centres lie within it."""
    y, x = np.mgrid[: shape[0], : shape[1]]
    dx, dy = x - centre[0], y - centre[1]
    along = np.cos(angle) * dx + np.sin(angle) * dy
    across = -np.sin(angle) * dx + np.cos(angle) * dy
    return (along / axes[0]) ** 2 + (across / axes[1]) ** 2 <= 1.0
