"""The node, run without Tetera."""

import numpy as np

from {module} import gain


def test_each_sample_is_multiplied():
    image = np.array([[0, 10], [100, 200]], dtype="uint8")
    out = gain(image, gain=2.0)
    assert out.tolist() == [[0, 20], [200, 255]]
    assert out.dtype == np.uint8
