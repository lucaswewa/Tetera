"""The instrument's calls: what each one asks of the host, how its answer is read, and when a
frame is freed. The host here is the test's own."""

import gc
import itertools
import math
import os
from pathlib import Path

import numpy as np
import pytest

from tetera_ext import Cancelled, InstrumentError, Position, Raw
from tetera_ext.instrument import (
    Camera,
    DatasetAbout,
    Focused,
    Geometry,
    Instrument,
    Light,
    Made,
    Objective,
    Place,
    State,
    Travel,
)
from tetera_ext.protocol import HostError

NUMBERS = itertools.count(2_000_000)

AT = {"x": 1.0, "y": 2.0, "z": 3.0}

# How calibration 3 found the camera: turned 0.6° counterclockwise, 0.65 µm a pixel.
GEOMETRY = {
    "pixel_size_um": 0.65,
    "width": 2016,
    "height": 1344,
    "angle_deg": 0.6,
    "camera_to_stage": [[0.65, -0.0068], [0.0068, 0.65]],
    "calibration": 3,
}
MEASURED = Geometry(0.65, 2016, 1344, 0.6, ((0.65, -0.0068), (0.0068, 0.65)), 3)


class Host:
    """Answers the calls as it is told to, and keeps them."""

    def __init__(self) -> None:
        self.answers = {}
        self.asked = []
        self.segments = []

    def ask(self, type, request):
        assert type == "instrument"
        self.asked.append(request)
        answer = self.answers.get(request["call"])
        if isinstance(answer, BaseException):
            raise answer
        if request["call"] == "snap":
            return self.frame(len(self.segments) + 1)
        if request["call"] == "read_frame":
            # A saved frame has no numbers, unless it went through a recipe. The even ones'
            # places were recorded, the odd ones' weren't.
            number = len(self.segments) + 1
            at = AT if request["index"] % 2 == 0 else None
            answer = {"frame": number, "position": at}
            if "recipe" in request:
                answer["numbers"] = {"mean": 101.5}
            return self.frame(number, answer)
        return {"answer": answer}

    def frame(self, number, answer=None):
        """Frame `number`, 4 × 2 sites which are all its number: answered as a snap, unless
        `answer` is given."""
        name = f"tetera-{os.getpid()}-{next(NUMBERS)}"
        path = Path("/dev/shm") / name
        path.write_bytes(np.full(8, number, dtype="<u2").tobytes())
        self.segments.append(path)
        frame = {"format": "raw", "width": 4, "height": 2, "tile": "gbrg", "bits": 12}
        if answer is None:
            answer = {"frame": number, "position": AT, "numbers": {"mean": 2.5, "lost": None}}
        return {
            "answer": answer,
            "frame": {"kind": "frame", "segment": name, "frame": frame},
        }

    @property
    def freed(self):
        """The frames freed so far, in order."""
        return [r["frame"] for r in self.asked if r["call"] == "release"]


@pytest.fixture
def host():
    made = Host()
    yield made
    for path in made.segments:
        path.unlink(missing_ok=True)


@pytest.fixture
def instrument(host):
    return Instrument(host)


def test_each_call_and_its_answer(host, instrument):
    light = {"channel": "white", "on": True, "intensity": 0.5}
    camera = {"exposure_ms": 4.0}
    fitted = {"name": "10x", "magnification": 10.0, "numerical_aperture": 0.28}
    host.answers = {
        "state": {
            "position": AT,
            "objective": fitted,
            "lights": [light | {"colour_temperature_k": 5600.0}],
            "camera": camera,
            "field": [1310.0, 870.0],
            "geometry": GEOMETRY,
            "travel": {"x": [0.0, 100_000.0], "y": [0.0, 75_000.0], "z": [0.0, 10_000.0]},
            "depth_of_field_um": 7.87,
        },
        "move": AT,
        "light": light,
        "camera": camera,
        "autofocus": {"z": 7.5, "why": None, "sharpness": 0.4},
        "add": 1,
        "finish": {"id": "d1", "frames": 1},
    }
    state = instrument.state()
    assert state == State(
        position=Position(1.0, 2.0, 3.0),
        objective=Objective("10x", 10.0, 0.28),
        lights=[Light("white", True, 0.5, 5600.0)],
        camera=Camera(4.0, None),
        field=(1310.0, 870.0),
        geometry=MEASURED,
        travel=Travel((0.0, 100_000.0), (0.0, 75_000.0), (0.0, 10_000.0)),
        depth_of_field_um=7.87,
    )
    host.answers["state"]["objective"] = None
    host.answers["state"]["depth_of_field_um"] = None
    bare = instrument.state()
    assert (bare.objective, bare.depth_of_field_um) == (None, None)
    # NumPy's numbers go as plain ones.
    assert instrument.move_to(*state.position._replace(x=np.float32(40))) == state.position
    assert instrument.light("white", on=np.bool_(True), intensity=1) == Light("white", True, 0.5)
    instrument.light("white", on=False, intensity=0.5, colour_temperature_k=3000)
    assert instrument.camera(exposure_ms=np.float32(4)) == Camera(4.0)
    instrument.camera(gain=2)
    # A binning is sent only when given, as a whole number (P3.09a).
    host.answers["camera"] = camera | {"binning": 2}
    assert instrument.camera(binning=np.int64(2)) == Camera(4.0, None, 2)
    for wrong in [2.0, True, "2"]:
        with pytest.raises(TypeError, match="a binning is a whole number"):
            instrument.camera(binning=wrong)
    assert instrument.autofocus() == Focused(7.5, None, 0.4)
    instrument.autofocus(around=np.float32(1002.5), range=2, step=0.5, measure="brenner")
    instrument.dataset("p", "d", frames=np.int64(2))
    frame = instrument.snap()
    assert instrument.add(frame) == 1
    instrument.dataset("p", "d", frames=2, plan={"places": ["A1"]})
    instrument.add(frame, "A1")
    assert instrument.finish() == Made("d1", 1)
    instrument.progress(1, "done")
    assert host.asked == [
        {"call": "state"},
        {"call": "state"},
        {"call": "move", "to": {"x": 40.0, "y": 2.0, "z": 3.0}},
        {
            "call": "light",
            "channel": "white",
            "on": True,
            "intensity": 1.0,
            "colour_temperature_k": None,
        },
        {
            "call": "light",
            "channel": "white",
            "on": False,
            "intensity": 0.5,
            "colour_temperature_k": 3000.0,
        },
        {"call": "camera", "exposure_ms": 4.0, "gain": None},
        {"call": "camera", "exposure_ms": None, "gain": 2.0},
        {"call": "camera", "exposure_ms": None, "gain": None, "binning": 2},
        {"call": "autofocus"},
        {
            "call": "autofocus",
            "around": 1002.5,
            "range": 2.0,
            "step": 0.5,
            "measure": "brenner",
        },
        {"call": "dataset", "project": "p", "name": "d", "frames": 2},
        {"call": "snap", "recipe": None, "settle_ms": None},
        {"call": "add", "frame": 1},
        {"call": "dataset", "project": "p", "name": "d", "frames": 2, "plan": {"places": ["A1"]}},
        {"call": "add", "frame": 1, "name": "A1"},
        {"call": "finish"},
        {"call": "progress", "done": 1.0, "message": "done"},
    ]
    assert [type(n) for n in host.asked[2]["to"].values()] == [float] * 3
    assert type(host.asked[3]["on"]) is bool
    assert type(host.asked[10]["frames"]) is int
    assert type(host.asked[7]["binning"]) is int
    assert [type(host.asked[9][k]) for k in ("around", "range", "step")] == [float] * 3


def test_a_frame_is_its_samples_where_and_with_what_numbers(host, instrument):
    frame = instrument.snap("view", settle_ms=0)
    assert host.asked == [{"call": "snap", "recipe": "view", "settle_ms": 0.0}]
    assert isinstance(frame.image, Raw)
    assert (frame.image.tile, frame.image.bits) == ("gbrg", 12)
    assert frame.image.sites.tolist() == [[1] * 4] * 2
    with pytest.raises(ValueError, match="read-only"):
        frame.image.sites[0, 0] = 9
    assert frame.position == Position(1.0, 2.0, 3.0)
    assert frame.numbers["mean"] == 2.5
    assert math.isnan(frame.numbers["lost"])


def test_a_frame_is_freed_when_nothing_refers_to_it(host, instrument):
    kept = [instrument.snap() for _ in range(3)]
    image = kept[1].image
    del kept[1]
    gc.collect()
    # It is told at the next call, and before it.
    assert host.freed == []
    instrument.progress(0.5, "")
    assert host.freed == [2]
    assert host.asked[-1]["call"] == "progress"
    # What was kept of it is as it was, though its memory is gone.
    host.segments[1].unlink()
    assert image.sites.tolist() == [[2] * 4] * 2
    # A snap too frees first, so that there is room for its frame.
    del kept[0]
    gc.collect()
    instrument.snap()
    assert host.freed == [2, 1]
    assert host.asked[-1]["call"] == "snap"


def test_a_frame_is_freed_once_by_hand_or_at_its_withs_end(host, instrument):
    with instrument.snap() as one:
        assert host.freed == []
    assert host.freed == [1]
    one.release()
    two = instrument.snap()
    two.release()
    assert host.freed == [1, 2]
    del one, two
    gc.collect()
    instrument.progress(1, "")
    assert host.freed == [1, 2]


def test_a_call_that_fails_raises_why(host, instrument):
    host.answers["move"] = HostError("x is beyond its limit")
    with pytest.raises(InstrumentError, match="^x is beyond its limit$"):
        instrument.move_to(1e9, 0, 0)


def test_cancelled_every_call_says_so_and_except_exception_doesnt_stop_it(host, instrument):
    frame = instrument.snap()
    host.answers = {call: Cancelled() for call in ("state", "snap", "progress")}
    reached = []

    def work():
        with frame:
            try:
                instrument.progress(0.5, "")
            except Exception:
                reached.append("an except")
            reached.append("the next line")

    with pytest.raises(Cancelled):
        work()
    assert reached == []
    # Its frame is freed all the same.
    assert host.freed == [1]
    for call in (instrument.state, instrument.snap):
        with pytest.raises(Cancelled):
            call()


def test_a_saved_dataset_is_described(host, instrument):
    objective = {"name": "10x", "magnification": 10.0, "numerical_aperture": 0.25}
    host.answers["dataset_info"] = {
        "id": "d1",
        "name": "scan",
        "frames": 2,
        "width": 8,
        "height": 4,
        "bayer": "RGGB",
        "bits": 12,
        "pixel_size_um": 0.65,
        "objective": objective,
        "geometry": GEOMETRY | {"width": 8, "height": 4},
        "each": [
            {"position": AT, "time_ms": 0.0, "name": "A1"},
            {"position": None, "time_ms": 40.0},
        ],
        "plan": {"kind": "tiled_stack", "planes": 11},
    }
    about = instrument.dataset_info("d1")
    assert host.asked == [{"call": "dataset_info", "dataset": "d1"}]
    assert about == DatasetAbout(
        id="d1",
        name="scan",
        frames=2,
        width=8,
        height=4,
        bayer="RGGB",
        bits=12,
        pixel_size_um=0.65,
        objective=Objective("10x", 10.0, 0.25),
        geometry=Geometry(0.65, 8, 4, 0.6, ((0.65, -0.0068), (0.0068, 0.65)), 3),
        each=[Place(Position(1.0, 2.0, 3.0), 0.0, "A1"), Place(None, 40.0)],
        plan={"kind": "tiled_stack", "planes": 11},
    )
    # A grey dataset, with no objective recorded, and no plan.
    host.answers["dataset_info"].update(bayer=None, bits=16, objective=None)
    del host.answers["dataset_info"]["plan"]
    about = instrument.dataset_info("d1")
    assert (about.bayer, about.bits, about.objective, about.plan) == (None, 16, None, None)


def test_a_frame_read_is_lent_as_one_taken_and_a_place_not_recorded_is_nan(host, instrument):
    first = instrument.read_frame("d1", 0)
    assert host.asked == [{"call": "read_frame", "dataset": "d1", "index": 0}]
    assert isinstance(first.image, Raw)
    assert first.image.sites.tolist() == [[1] * 4] * 2
    assert first.position == Position(1.0, 2.0, 3.0)
    assert first.numbers == {}
    # Where the dataset didn't record it, each axis is NaN: never a made-up place.
    with instrument.read_frame("d1", 1) as second:
        assert all(math.isnan(v) for v in second.position)
    assert host.freed == [2]
    # A frame read is freed as one taken is, when nothing refers to it.
    del first
    gc.collect()
    instrument.read_frame("d1", 2)
    assert host.freed == [2, 1]
    assert host.asked[-1] == {"call": "read_frame", "dataset": "d1", "index": 2}


def test_a_frame_read_through_a_recipe_names_it_and_has_its_numbers(host, instrument):
    frame = instrument.read_frame("d1", 0, recipe="raw-to-colour")
    assert host.asked == [
        {"call": "read_frame", "dataset": "d1", "index": 0, "recipe": "raw-to-colour"}
    ]
    assert frame.numbers == {"mean": 101.5}


def test_a_geometry_puts_a_pixel_on_the_stage():
    # A pixel 100 columns right of the middle lies 65 µm along x, and turned 0.6° up.
    x, y = MEASURED.to_stage(100, 0)
    assert (x, y) == pytest.approx((65.0, 0.68))
    # And one 100 rows down lies 65 µm along y, turned 0.6° to the left.
    x, y = MEASURED.to_stage(0, 100)
    assert (x, y) == pytest.approx((-0.68, 65.0))
    nominal = Geometry(0.65, 8, 4, 0.0, ((0.65, 0.0), (0.0, 0.65)), None)
    assert nominal.to_stage(2, -1) == pytest.approx((1.3, -0.65))


def test_a_read_that_the_host_refuses_raises_why(host, instrument):
    host.answers["read_frame"] = HostError("dataset d1 has 3 frames: there is no frame 3")
    with pytest.raises(InstrumentError, match="^dataset d1 has 3 frames: there is no frame 3$"):
        instrument.read_frame("d1", 3)
    host.answers["dataset_info"] = HostError("there is no dataset d2")
    with pytest.raises(InstrumentError, match="^there is no dataset d2$"):
        instrument.dataset_info("d2")


def test_the_stages_travel_holds_a_place_or_says_which_coordinate_it_doesnt():
    travel = Travel((0.0, 100.0), (-50.0, 50.0), (0.0, 10.0))
    for inside in [Position(0, -50, 0), Position(100, 50, 10), Position(50, 0, 5)]:
        assert travel.check(inside) is None
    for outside, said in [
        (Position(-0.1, 0, 5), "x -0.1 µm is beyond the stage's travel, 0.0 to 100.0 µm"),
        (Position(0, 50.5, 5), "y 50.5 µm is beyond the stage's travel, -50.0 to 50.0 µm"),
        (Position(0, 0, 11), "z 11 µm is beyond the stage's travel, 0.0 to 10.0 µm"),
        (Position(math.nan, 0, 5), "x nan µm is beyond the stage's travel, 0.0 to 100.0 µm"),
    ]:
        assert travel.check(outside) == said
