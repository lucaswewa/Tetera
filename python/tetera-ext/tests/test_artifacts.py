"""Artifacts: what each function asks of the host, its pixels in the host's memory, what is
refused, and those collected in a test. The host here is the test's own."""

import itertools
import math
import os
import threading
from pathlib import Path

import numpy as np
import pytest

from tetera_ext import ArtifactError, Cancelled, artifacts
from tetera_ext.protocol import HostError

NUMBERS = itertools.count(3_000_000)


class Host:
    """Keeps what it is asked, and the pixels it is given. It may refuse a call."""

    def __init__(self) -> None:
        self.asked = []
        self.pixels = []
        self.refuses = {}
        self.segments = []

    def ask(self, type, **fields):
        call = fields["request"]["call"] if type == "artifact" else type
        self.asked.append((call, fields))
        if call in self.refuses:
            raise self.refuses[call]
        if type == "memory":
            name = f"tetera-{os.getpid()}-{next(NUMBERS)}"
            path = Path("/dev/shm") / name
            path.write_bytes(bytes(1024))
            self.segments.append(path)
            return name
        if call in ("part", "region"):
            self.pixels.append(self.segments[-1].read_bytes())
        return "a1"

    @property
    def calls(self):
        return [call for call, _ in self.asked]

    @property
    def begun(self):
        """The artifact that was begun."""
        begun = next(fields for call, fields in self.asked if call == "begin")
        return begun["request"]["artifact"]


@pytest.fixture
def host():
    made = Host()
    yield made
    for path in made.segments:
        path.unlink(missing_ok=True)


@pytest.fixture
def during(host):
    with artifacts.during(host):
        yield host


@pytest.mark.parametrize(
    ("dtype", "sample"), [("u1", "u8"), ("<u2", "u16"), ("<f4", "f32")]
)
def test_an_image_is_begun_given_its_pixels_and_finished(during, dtype, sample):
    pixels = np.arange(18, dtype=dtype).reshape(2, 3, 3)
    id = artifacts.image("mask", pixels, pixel_size_um=np.float32(0.5), summary="s", frame=2)
    assert id == "a1"
    assert during.begun == {
        "name": "mask",
        "summary": "s",
        "frame": 2,
        "contents": {
            "kind": "image",
            "width": 3,
            "height": 2,
            "channels": 3,
            "sample": sample,
            "pixel_size_um": 0.5,
        },
    }
    assert during.asked[1:] == [
        ("memory", {"artifact": "a1", "part": 0}),
        ("part", {"request": {"call": "part", "id": "a1", "part": 0}}),
        ("finish", {"request": {"call": "finish", "id": "a1"}}),
    ]
    assert during.pixels[0].startswith(pixels.tobytes())


def test_a_view_of_an_array_gives_its_own_pixels(during):
    pixels = np.arange(24, dtype="u1").reshape(4, 6)[::2, 1::2]
    artifacts.image("mask", pixels[:, :, np.newaxis])
    assert during.begun["contents"]["channels"] == 1
    assert during.pixels[0].startswith(bytes([1, 3, 5, 13, 15, 17]))


def test_a_pyramid_and_a_volume_are_given_part_by_part(during):
    levels = [np.full((2, 4), 1, "<u2"), np.full((1, 2), 2, "<u2")]
    artifacts.pyramid("zoom", levels)
    assert during.begun["contents"] == {
        "kind": "pyramid",
        "levels": [[4, 2], [2, 1]],
        "channels": 1,
        "sample": "u16",
        "pixel_size_um": None,
    }
    assert during.calls == ["begin", "memory", "part", "memory", "part", "finish"]
    during.asked.clear()
    planes = np.stack([np.full((2, 3), n, "u1") for n in (7, 8)])
    artifacts.volume("depth", planes, z_step_um=2)
    assert during.begun["contents"] == {
        "kind": "volume",
        "width": 3,
        "height": 2,
        "planes": 2,
        "sample": "u8",
        "pixel_size_um": None,
        "z_step_um": 2.0,
    }
    assert [p[:6] for p in during.pixels[2:]] == [bytes([7] * 6), bytes([8] * 6)]
    # Planes with a third axis of one are the same.
    begun = during.begun["contents"]
    during.asked.clear()
    artifacts.volume("depth", planes[:, :, :, np.newaxis], z_step_um=2)
    assert during.begun["contents"] == begun


class Planes:
    """Planes in colour, each made as it is indexed, which `host` is told of."""

    def __init__(self, host, count, shapes=None):
        self.host = host
        self.count = count
        self.shapes = shapes or {}

    def __len__(self):
        return self.count

    def __getitem__(self, n):
        self.host.asked.append((f"plane {n}", {}))
        shape = self.shapes.get(n, (2, 3, 3))
        return np.full(shape, 10 * n, "u1") + np.arange(3, dtype="u1")


def test_a_volume_in_colour_is_given_a_plane_at_a_time(during):
    artifacts.volume("stack", Planes(during, 3), pixel_size_um=0.5, z_step_um=1)
    assert during.begun["contents"] == {
        "kind": "volume",
        "width": 3,
        "height": 2,
        "planes": 3,
        "channels": 3,
        "sample": "u8",
        "pixel_size_um": 0.5,
        "z_step_um": 1.0,
    }
    # Each plane is taken once the one before it is given.
    assert during.calls == [
        "plane 0",
        "begin",
        "memory",
        "part",
        "plane 1",
        "memory",
        "part",
        "plane 2",
        "memory",
        "part",
        "finish",
    ]
    for n, given in enumerate(during.pixels):
        assert given[:18] == bytes([10 * n, 10 * n + 1, 10 * n + 2] * 6)


def test_a_plane_unlike_the_first_drops_the_volume(during):
    with pytest.raises(ArtifactError, match=r"its planes aren't all alike: 2 is \(\(2, 3\)"):
        artifacts.volume("stack", Planes(during, 3, {2: (2, 3)}))
    assert during.calls[-3:] == ["part", "plane 2", "drop"]


def test_a_volume_in_colour_is_collected():
    with artifacts.collected() as made:
        artifacts.volume("stack", [np.zeros((2, 3, 3), "<u2")] * 2, dataset="d1")
    assert made[0].contents["channels"] == 3
    assert [part.shape for part in made[0].parts] == [(2, 3, 3), (2, 3, 3)]
    assert made[0].dataset == "d1"


def test_a_table_has_plain_cells(during):
    columns = [
        "n",
        artifacts.Column("area", unit="µm²", summary="Its area."),
        artifacts.Column("note", "text"),
        artifacts.Column("whole", "boolean"),
    ]
    rows = [
        (np.int64(1), np.float32(0.5), "round", np.True_),
        [2, math.nan, None, False],
    ]
    artifacts.table("cells", columns, rows)
    assert during.begun["contents"] == {
        "kind": "table",
        "columns": [
            {"name": "n", "type": "number"},
            {"name": "area", "type": "number", "unit": "µm²", "summary": "Its area."},
            {"name": "note", "type": "text"},
            {"name": "whole", "type": "boolean"},
        ],
        "rows": [[1, 0.5, "round", True], [2, None, None, False]],
    }
    kinds = [type(cell) for cell in during.begun["contents"]["rows"][0]]
    assert kinds == [int, float, str, bool]
    assert during.calls == ["begin", "finish"]


def test_annotations_and_a_report(during):
    shapes = [
        artifacts.point(np.float32(1.5), 2, "a", score=np.float32(0.5), kept=True),
        artifacts.line([(0, 0), (4, 3)]),
        artifacts.polygon(np.array([[0, 0], [4, 0], [4, 4]])),
        artifacts.box(0, 1, 8, 4),
    ]
    artifacts.annotations("outlines", shapes, size=(np.int32(64), 48))
    assert during.begun["contents"] == {
        "kind": "annotations",
        "width": 64,
        "height": 48,
        "shapes": [
            {
                "at": {"shape": "point", "x": 1.5, "y": 2.0},
                "label": "a",
                "properties": {"score": 0.5, "kept": True},
            },
            {"at": {"shape": "line", "points": [[0.0, 0.0], [4.0, 3.0]]}},
            {"at": {"shape": "polygon", "points": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]]}},
            {"at": {"shape": "box", "x": 0.0, "y": 1.0, "width": 8.0, "height": 4.0}},
        ],
    }
    during.asked.clear()
    artifacts.report("summary", "# Cells", shows=("a0", "a1"))
    assert during.begun["contents"] == {
        "kind": "report",
        "markdown": "# Cells",
        "shows": ["a0", "a1"],
    }


def test_a_refusal_is_its_words_and_what_was_begun_is_dropped(during):
    during.refuses["begin"] = HostError("it has no name")
    with pytest.raises(ArtifactError, match="^it has no name$"):
        artifacts.report("", "a")
    assert during.calls == ["begin"]
    during.refuses = {"part": HostError("the wrong size")}
    during.asked.clear()
    with pytest.raises(ArtifactError, match="^the wrong size$"):
        artifacts.image("a", np.zeros((1, 1), "u1"))
    assert during.calls == ["begin", "memory", "part", "drop"]
    # A drop that is refused too doesn't hide why.
    during.refuses["drop"] = HostError("no such artifact")
    with pytest.raises(ArtifactError, match="^the wrong size$"):
        artifacts.image("a", np.zeros((1, 1), "u1"))


def test_a_cancel_goes_through_and_what_was_begun_is_dropped(during):
    during.refuses["finish"] = Cancelled()
    with pytest.raises(Cancelled):
        artifacts.report("a", "b")
    assert during.calls == ["begin", "finish", "drop"]


@pytest.mark.parametrize(
    ("make", "why"),
    [
        (lambda: artifacts.image("a", np.zeros((2, 2))), "not float64"),
        (lambda: artifacts.image("a", np.zeros(4, "u1")), "2 or 3 axes, not 1"),
        (lambda: artifacts.image("a", np.zeros((0, 2), "u1")), "holds nothing"),
        (lambda: artifacts.pyramid("a", []), "a pyramid without a level"),
        (
            lambda: artifacts.pyramid("a", [np.zeros((2, 2), "u1"), np.zeros((1, 1), "u2")]),
            "its levels aren't all alike: 1 is",
        ),
        (lambda: artifacts.volume("a", []), "a volume without a plane"),
        (lambda: artifacts.volume("a", [np.zeros((2, 2), "f8")]), "plane 0's samples are"),
        (lambda: artifacts.table("a", ["n"], [[object()]]), "a cell can't be"),
    ],
)
def test_what_cant_be_one_isnt_begun(during, make, why):
    with pytest.raises(ArtifactError, match=why):
        make()
    assert during.asked == []


def test_outside_a_run_and_in_another_thread_there_is_no_host(host):
    with pytest.raises(ArtifactError, match="made during a run"):
        artifacts.report("a", "b")
    said = []

    def other():
        try:
            artifacts.report("a", "b")
        except ArtifactError as e:
            said.append(str(e))

    with artifacts.during(host):
        thread = threading.Thread(target=other)
        thread.start()
        thread.join()
    assert said == ["artifacts are made during a run, in its own thread"]
    assert host.asked == []
    with pytest.raises(ArtifactError):
        artifacts.report("a", "b")


def test_a_test_collects_what_is_made():
    pixels = np.zeros((2, 2), "u1")
    with artifacts.collected() as made:
        first = artifacts.image("mask", pixels, summary="s", frame=1)
        second = artifacts.report("summary", "a", shows=[first])
    assert [first, second] == [m.id for m in made]
    assert first != second
    assert (made[0].name, made[0].summary, made[0].frame) == ("mask", "s", 1)
    pixels[:] = 9
    assert made[0].parts[0].tolist() == [[0, 0], [0, 0]]
    assert made[1].contents["shows"] == [first]
    assert (made[1].parts, made[1].frame) == ([], None)


def test_a_workflows_artifact_may_name_its_dataset(during):
    pixels = np.zeros((2, 2), "u1")
    makers = [
        lambda **named: artifacts.image("i", pixels, **named),
        lambda **named: artifacts.pyramid("p", [pixels], **named),
        lambda **named: artifacts.volume("v", [pixels], **named),
        lambda **named: artifacts.table("t", ["n"], [[1]], **named),
        lambda **named: artifacts.annotations("a", [], size=(2, 2), **named),
        lambda **named: artifacts.report("r", "", **named),
    ]
    for make in makers:
        during.asked.clear()
        make(dataset="d1")
        assert during.begun["dataset"] == "d1"
        # Without it, the host keeps it with the run's own dataset.
        during.asked.clear()
        make()
        assert "dataset" not in during.begun
    with artifacts.collected() as made:
        artifacts.table("t", ["n"], [[1]], dataset="d1")
    assert made[0].dataset == "d1"


def test_a_pyramid_by_regions_is_begun_by_its_size_and_given_a_region_at_a_time(during):
    tile = np.arange(4 * 5 * 3, dtype="u1").reshape(4, 5, 3)
    with artifacts.pyramid_by_regions(
        "mosaic", (300, 200), channels=3, pixel_size_um=0.5, dataset="d1"
    ) as mosaic:
        mosaic.region(10, 20, tile)
        mosaic.region(0, 0, tile[:, :2])
    assert mosaic.id == "a1"
    assert during.begun == {
        "name": "mosaic",
        "summary": "",
        "contents": {
            "kind": "pyramid",
            "size": [300, 200],
            "channels": 3,
            "sample": "u8",
            "pixel_size_um": 0.5,
        },
        "dataset": "d1",
    }
    assert during.calls == ["begin", "memory", "region", "memory", "region", "finish"]
    assert during.asked[1][1] == {"artifact": "a1", "at": [10, 20], "size": [5, 4]}
    region = during.asked[2][1]["request"]
    assert region == {"call": "region", "id": "a1", "at": [10, 20], "size": [5, 4]}
    # Each in memory made for it, row by row, its channels interleaved; a view's own pixels.
    assert during.pixels[0][: tile.size] == tile.tobytes()
    assert during.pixels[1][:24] == np.ascontiguousarray(tile[:, :2]).tobytes()
    with pytest.raises(ArtifactError, match="^pyramid 'mosaic' was finished already$"):
        mosaic.region(0, 0, tile)


def test_a_pyramid_by_regions_is_dropped_if_the_code_in_it_fails(during):
    with pytest.raises(ValueError, match="a tile went wrong"):
        with artifacts.pyramid_by_regions("mosaic", (300, 200)) as mosaic:
            mosaic.region(0, 0, np.zeros((2, 2), "u1"))
            raise ValueError("a tile went wrong")
    assert during.calls == ["begin", "memory", "region", "drop"]
    # A region refused is said, and the pyramid dropped; a drop refused too doesn't hide it.
    during.asked.clear()
    during.refuses = {"region": HostError("not inside"), "drop": HostError("no such artifact")}
    with pytest.raises(ArtifactError, match="^not inside$"):
        with artifacts.pyramid_by_regions("mosaic", (300, 200)) as mosaic:
            mosaic.region(299, 0, np.zeros((2, 2), "u1"))
    assert during.calls == ["begin", "memory", "region", "drop"]
    # One of another kind isn't asked for; nor one dropped already.
    during.asked.clear()
    during.refuses = {}
    mosaic = artifacts.pyramid_by_regions("mosaic", (300, 200), dtype=np.uint16)
    with pytest.raises(ArtifactError, match="1 channels of u8: pyramid 'mosaic' has 1 of u16"):
        mosaic.region(0, 0, np.zeros((2, 2), "u1"))
    with pytest.raises(ArtifactError, match="its top left is in the pyramid"):
        mosaic.region(-1, 0, np.zeros((2, 2), "<u2"))
    mosaic.drop()
    with pytest.raises(ArtifactError, match="was dropped already"):
        mosaic.finish()
    assert during.calls == ["begin", "drop"]
    with pytest.raises(ArtifactError, match="uint8, uint16 or float32, not float64"):
        artifacts.pyramid_by_regions("mosaic", (300, 200), dtype=np.float64)


def test_a_test_collects_a_pyramid_by_regions_whole():
    with artifacts.collected() as made:
        with artifacts.pyramid_by_regions("m", (4, 3), dtype=np.uint16) as mosaic:
            mosaic.region(2, 1, np.full((2, 2), 5, "<u2"))
            mosaic.region(0, 0, np.ones((1, 4), "<u2"))
            first = artifacts.report("r", "", shows=[mosaic.id])
        with pytest.raises(ArtifactError, match="a region of 2 × 1 at"):
            with artifacts.pyramid_by_regions("n", (4, 3)) as other:
                other.region(3, 0, np.zeros((1, 2), "u1"))
    assert [m.name for m in made] == ["r", "m"]
    assert made[1].id == mosaic.id != first
    assert made[1].contents["size"] == [4, 3]
    assert made[1].parts[0].tolist() == [[1, 1, 1, 1], [0, 0, 5, 5], [0, 0, 5, 5]]
