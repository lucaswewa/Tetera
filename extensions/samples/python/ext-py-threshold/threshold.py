"""`samples.threshold`: an image's samples above a level are kept, and the rest are 0."""

from typing import Annotated

import numpy as np

from tetera_ext import Between, Image, node


@node("samples.threshold", "Keeps the samples above a level, and counts them.")
def threshold(
    image: Image(channels=1, sample="u8", summary="A grey image."),
    *,
    level: Annotated[int, Between(0, 255), "Samples above it are kept."] = 128,
) -> {"image": Image(like="image"), "kept": float}:
    kept = image > level
    return np.where(kept, image, 0).astype("uint8"), kept.sum()
