"""The sample `ext-py-regions`: its regions, and the artifacts it makes of them."""

import importlib.util
from pathlib import Path

import numpy as np

from tetera_ext import artifacts

SAMPLE = Path(__file__).parents[3] / "extensions/samples/python/ext-py-regions/regions.py"


def sample():
    spec = importlib.util.spec_from_file_location("regions", SAMPLE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_its_regions_and_their_artifacts():
    regions = sample()
    u = [
        [1, 0, 1, 0, 1],
        [1, 0, 1, 0, 0],
        [1, 1, 1, 0, 1],
    ]
    # A U, joined at its foot; and two pixels by the side that don't touch.
    assert regions.label(np.array(u, dtype=bool)).tolist() == [
        [1, 0, 1, 0, 2],
        [1, 0, 1, 0, 0],
        [1, 1, 1, 0, 3],
    ]
    assert not regions.label(np.zeros((2, 2), dtype=bool)).any()

    image = np.zeros((48, 64), "u1")
    image[4:12, 10:20] = 200
    image[30, 40] = 250
    with artifacts.collected() as made:
        same, count = regions.regions(image, level=128.0, smallest=4)
    assert (same is image, count) == (True, 1)
    assert [m.name for m in made] == ["regions", "outlines", "mask", "summary"]
    assert made[0].contents["rows"] == [[1, 80, 14.5, 7.5, 200.0]]
    [shape] = made[1].contents["shapes"]
    assert shape["at"] == {"shape": "box", "x": 10.0, "y": 4.0, "width": 10.0, "height": 8.0}
    assert (shape["label"], shape["properties"]) == ("1", {"area": 80})
    assert made[2].parts[0].sum() == 80 * 255
    assert made[3].contents["shows"] == [made[0].id, made[1].id]
