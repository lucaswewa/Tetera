"""`nuclei.find`: its parameters, its artifacts, and a drawn field found against its truth."""

import numpy as np
import pytest

import nuclei
from drawn import ellipse, picture
from tetera_ext import artifacts, nodes, schema

PIXEL = 0.25
"""The drawn pictures' pixel, µm."""


def field(seed: int, shape=(240, 320)) -> tuple[np.ndarray, list[tuple[float, float, float]]]:
    """A field of nuclei on a grid 10 µm apart, jittered, their semi-axes 2.2 to 3.8 µm by
    0.55 to 1 of that, as the simulator's (P1.11a), in eosin with a little haematoxylin: the
    picture, and each nucleus's centre (x, y) from the edges and area, in µm."""
    rng = np.random.default_rng(seed)
    h = np.full(shape, 0.08)
    truth = []
    cell = 10.0 / PIXEL
    for j in range(int(shape[0] / cell)):
        for i in range(int(shape[1] / cell)):
            if rng.random() < 0.2:
                continue
            x, y = (np.array([i, j]) + 0.5 + 0.35 * (2 * rng.random(2) - 1)) * cell
            a = (2.2 + 1.6 * rng.random()) / PIXEL
            b = a * (0.55 + 0.45 * rng.random())
            inside = ellipse(shape, (x, y), (a, b), angle=rng.random() * np.pi)
            h = np.where(inside, 1.2 + 0.4 * rng.random(), h)
            truth.append(((x + 0.5) * PIXEL, (y + 0.5) * PIXEL, np.pi * a * b * PIXEL**2))
    rgb = picture(h + rng.normal(0, 0.03, shape).clip(-0.05, 0.05), 0.4)
    return rgb, truth


def run(rgb: np.ndarray, **given):
    """The node run on `rgb`: what it returned, and the artifacts it made."""
    declared = nodes.declared()["nuclei.find"].parameters
    params = schema.check(declared, {"pixel_size_um": PIXEL} | given)
    with artifacts.collected() as made:
        returned = nuclei.find(rgb, **params)
    return returned, {m.name: m for m in made}


def test_its_artifacts_say_each_nucleus_and_its_measures_in_their_units():
    rgb, truth = field(1)
    (same, count), made = run(rgb)
    assert same is rgb and count == len(truth)
    count = int(count)
    assert list(made) == ["nuclei", "outlines", "labels", "cells", "summary"]
    table = made["nuclei"].contents
    assert [(c["name"], c.get("unit")) for c in table["columns"]] == [
        ("nucleus", None), ("x", "px"), ("y", "px"), ("area", "µm²"), ("perimeter", "µm"),
        ("eccentricity", None), ("haematoxylin", None), ("cell_area", "µm²"), ("edge", None),
    ]
    rows = table["rows"]
    assert [r[0] for r in rows] == list(range(1, count + 1))
    labels, cells = made["labels"].parts[0], made["cells"].parts[0]
    assert labels.dtype == cells.dtype == np.uint16 and labels.max() == count
    assert made["labels"].contents["pixel_size_um"] == PIXEL
    # Each nucleus's area its pixels', and its cell larger and holding it.
    for number, _, _, area, _, _, _, cell_area, _ in rows:
        assert area == pytest.approx((labels == number).sum() * PIXEL**2)
        assert cell_area > area and (cells[labels == number] == number).all()
    shapes = made["outlines"].contents["shapes"]
    assert [s["label"] for s in shapes] == [str(n) for n in range(1, count + 1)]
    assert (made["outlines"].contents["width"], made["outlines"].contents["height"]) == (320, 240)
    assert f"{count} nuclei" in made["summary"].contents["markdown"]
    assert made["summary"].contents["shows"] == [made["nuclei"].id, made["outlines"].id]


@pytest.mark.parametrize("seed", [1, 2, 3])
def test_a_drawn_field_is_found_against_its_own_truth(seed):
    rgb, truth = field(seed)
    _, made = run(rgb)
    found = [(r[1] * PIXEL, r[2] * PIXEL, r[3]) for r in made["nuclei"].contents["rows"]]
    # Each true nucleus matched to the nearest found within 2 µm, the nearest pairs first.
    pairs = sorted(
        (np.hypot(f[0] - t[0], f[1] - t[1]), i, k)
        for i, t in enumerate(truth)
        for k, f in enumerate(found)
    )
    matched, used_t, used_f = [], set(), set()
    for d, i, k in pairs:
        if d <= 2.0 and i not in used_t and k not in used_f:
            matched.append((i, k))
            used_t.add(i)
            used_f.add(k)
    f1 = 2 * len(matched) / (len(truth) + len(found))
    ts, ks = zip(*matched, strict=True)
    assert f1 >= 0.95
    areas = [np.median([of[n][2] for n in ns]) for of, ns in ((found, ks), (truth, ts))]
    assert areas[0] / areas[1] == pytest.approx(1.0, abs=0.1)


def test_the_sizes_of_holes_and_specks_are_in_um2():
    shape = (80, 80)
    h = np.full(shape, 0.08)
    # A nucleus of radius 3 µm, a hole of 2 µm² in it; and a speck of 4 µm² beside it.
    nucleus = ellipse(shape, (30, 40), (12, 12)) & ~ellipse(shape, (30, 40), (3.2, 3.2))
    speck = ellipse(shape, (65, 15), (4.5, 4.5))
    assert 1.5 < (ellipse(shape, (30, 40), (3.2, 3.2)).sum() * PIXEL**2) < 2.5
    assert 3.5 < speck.sum() * PIXEL**2 < 4.5
    h = np.where(nucleus | speck, 1.4, h)
    (_, count), made = run(picture(h, 0.4))
    labels = made["labels"].parts[0]
    assert count == 1 and labels[40, 30] == 1 and not labels[15, 65]
    # Holes up to 1 µm² filled, specks under 3 µm² removed: the hole kept, the speck too.
    (_, count), made = run(picture(h, 0.4), holes_um2=1.0, smallest_um2=3.0)
    labels = made["labels"].parts[0]
    assert count == 2 and labels[40, 30] == 0 and labels[15, 65] > 0


def test_a_picture_of_glass_or_eosin_alone_has_no_nuclei():
    for eosin in (0.0, 0.8):
        (_, count), made = run(picture(np.zeros((40, 50)), eosin))
        assert count == 0 and made["nuclei"].contents["rows"] == []
        assert made["outlines"].contents["shapes"] == [] and not made["labels"].parts[0].any()


def test_more_nuclei_than_16_bit_labels_hold_are_refused(monkeypatch):
    rgb, truth = field(1)
    monkeypatch.setattr(nuclei, "MOST", len(truth) - 1)
    with pytest.raises(ValueError, match="more than its labels hold"):
        run(rgb)


@pytest.mark.parametrize(
    "given, why",
    [
        ({"pixel_size_um": None}, "`pixel_size_um` is missing"),
        ({"pixel_size_um": 0.0}, "pixel_size_um"),
        ({"pixel_size_um": 11.0}, "pixel_size_um"),
        ({"least": -0.1}, "least"),
        ({"smallest_um2": 1001.0}, "smallest_um2"),
        ({"holes_um2": -1.0}, "holes_um2"),
        ({"h_um": 0.0}, "h_um"),
        ({"cell_um": 51.0}, "cell_um"),
        ({"level": 0.5}, "there is no parameter `level`"),
    ],
)
def test_parameters_out_of_range_are_refused(given, why):
    params = {"pixel_size_um": PIXEL} | given
    params = {k: v for k, v in params.items() if v is not None}
    with pytest.raises(schema.ParameterError, match=why):
        schema.check(nodes.declared()["nuclei.find"].parameters, params)


def test_its_declared_inputs_outputs_and_defaults():
    said = nodes.declared()["nuclei.find"].describe()
    assert said["inputs"][0]["type"] == {"kind": "image", "channels": 3, "sample": "u8"}
    assert [o["name"] for o in said["outputs"]] == ["image", "nuclei"]
    params = schema.check(nodes.declared()["nuclei.find"].parameters, {"pixel_size_um": 0.12})
    assert params == {
        "pixel_size_um": 0.12, "least": 0.3, "smallest_um2": 6.0, "holes_um2": 5.0,
        "h_um": 0.5, "cell_um": 4.0,
    }
