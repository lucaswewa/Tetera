"""The `python-node` example's extension: one node, as a function."""

from typing import Annotated

import numpy as np

from tetera_ext import Between, Image, node


@node("example.threshold", "Keeps the samples above a level, and counts them.")
def threshold(
    image: Image(channels=1, sample="u8"),
    *,
    level: Annotated[int, Between(0, 255), "Samples above it are kept."] = 128,
) -> {"image": Image(like="image"), "kept": float}:
    kept = image > level
    return np.where(kept, image, 0).astype("uint8"), kept.sum()
