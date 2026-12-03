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
from tetera_ext.instrument import Camera, Focused, Instrument, Light, Made, Objective, State
from tetera_ext.protocol import HostError

NUMBERS = itertools.count(2_000_000)

AT = {"x": 1.0, "y": 2.0, "z": 3.0}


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
        return {"answer": answer}

    def frame(self, number):
        """Frame `number`, 4 × 2 sites which are all its number."""
        name = f"tetera-{os.getpid()}-{next(NUMBERS)}"
        path = Path("/dev/shm") / name
        path.write_bytes(np.full(8, number, dtype="<u2").tobytes())
        self.segments.append(path)
        frame = {"format": "raw", "width": 4, "height": 2, "tile": "gbrg", "bits": 12}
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
        },
        "move": AT,
        "light": light,
        "camera": camera,
        "autofocus": {"z": 7.5, "why": None},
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
    )
    host.answers["state"]["objective"] = None
    assert instrument.state().objective is None
    # NumPy's numbers go as plain ones.
    assert instrument.move_to(*state.position._replace(x=np.float32(40))) == state.position
    assert instrument.light("white", on=np.bool_(True), intensity=1) == Light("white", True, 0.5)
    instrument.light("white", on=False, intensity=0.5, colour_temperature_k=3000)
    assert instrument.camera(exposure_ms=np.float32(4)) == Camera(4.0)
    instrument.camera(gain=2)
    assert instrument.autofocus() == Focused(7.5, None)
    instrument.dataset("p", "d", frames=np.int64(2))
    frame = instrument.snap()
    assert instrument.add(frame) == 1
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
        {"call": "autofocus"},
        {"call": "dataset", "project": "p", "name": "d", "frames": 2},
        {"call": "snap", "recipe": None, "settle_ms": None},
        {"call": "add", "frame": 1},
        {"call": "finish"},
        {"call": "progress", "done": 1.0, "message": "done"},
    ]
    assert [type(n) for n in host.asked[2]["to"].values()] == [float] * 3
    assert type(host.asked[3]["on"]) is bool
    assert type(host.asked[8]["frames"]) is int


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
