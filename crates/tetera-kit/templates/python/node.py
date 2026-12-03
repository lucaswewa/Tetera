"""`{node}`: an image's samples, multiplied by a gain."""

from typing import Annotated

import numpy as np

from tetera_ext import Between, Image, node


@node("{node}", "Multiplies each sample of an image by a gain.")
def gain(
    image: Image(sample="u8", summary="An image of 8-bit samples."),
    *,
    gain: Annotated[float, Between(0, 1000), "What each sample is multiplied by."] = 2.0,
) -> {"image": Image(like="image")}:
    # Too large a number becomes 255.
    return np.clip(np.rint(image * gain), 0, 255).astype("uint8")
