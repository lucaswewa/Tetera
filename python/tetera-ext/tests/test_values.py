"""A step's inputs and outputs, between messages and Python. The host here is the test: it
makes the memory an output asks for."""

import itertools
import math
import os
from pathlib import Path

import numpy as np
import pytest

from tetera_ext import nodes, shm, values, worker
from tetera_ext.values import Raw

NUMBERS = itertools.count(2_000_000)


class Host:
    """A channel that answers `output` with new memory, and keeps what was asked."""

    def __init__(self) -> None:
        self.asked = []
        self.made = []

    def memory(self, data: bytes) -> str:
        name = f"tetera-{os.getpid()}-{next(NUMBERS)}"
        path = Path("/dev/shm") / name
        path.write_bytes(data)
        self.made.append(path)
        return name

    def ask(self, type: str, *, index: int, frame: dict) -> str:
        assert type == "output"
        self.asked.append((index, frame))
        size = {"u8": 1, "u16": 2, "f32": 4}[frame.get("sample", "u16")]
        channels = frame.get("channels", 1)
        return self.memory(bytes(frame["width"] * frame["height"] * channels * size))

    def held(self) -> bytes:
        return self.made[-1].read_bytes()


@pytest.fixture
def host():
    host = Host()
    yield host
    for path in host.made:
        path.unlink(missing_ok=True)


def image(width, height, channels, sample):
    return {
        "format": "image",
        "width": width,
        "height": height,
        "channels": channels,
        "sample": sample,
    }


IMAGES = [
    (np.arange(6, dtype="u1").reshape(2, 3), image(3, 2, 1, "u8")),
    (np.arange(24, dtype="u2").reshape(2, 4, 3), image(4, 2, 3, "u16")),
    (np.linspace(-1, 1, 8, dtype="f4").reshape(1, 2, 4), image(2, 1, 4, "f32")),
]


@pytest.mark.parametrize(("array", "frame"), IMAGES)
def test_an_image_is_read_where_it_is_and_cant_be_written(host, array, frame):
    segment = host.memory(array.tobytes())
    got = values.read({"kind": "frame", "segment": segment, "frame": frame})
    assert got.dtype == array.dtype and np.array_equal(got, array)
    with pytest.raises(ValueError, match="read-only"):
        got[0, 0] = 1


@pytest.mark.parametrize(("array", "frame"), IMAGES)
def test_an_image_is_written_into_memory_asked_of_the_host(host, array, frame):
    said = values.write(host, 2, array)
    assert host.asked == [(2, frame)]
    assert said == {"kind": "frame", "segment": host.made[0].name, "frame": frame}
    assert host.held() == array.tobytes()


def test_an_array_that_isnt_in_one_piece_is_written_in_order(host):
    whole = np.arange(24, dtype="u2").reshape(4, 6)
    for array in (whole[::2, ::-1], whole.T, np.asfortranarray(whole)):
        values.write(host, 0, array)
        assert host.held() == array.tobytes()


def test_a_third_axis_of_one_is_one_channel(host):
    array = np.arange(6, dtype="u1").reshape(2, 3, 1)
    said = values.write(host, 0, array)
    assert said["frame"] == image(3, 2, 1, "u8")
    assert host.held() == array.tobytes()


@pytest.mark.parametrize("tile", values.TILES)
def test_a_raw_frame_goes_both_ways(host, tile):
    sites = np.arange(8, dtype="u2").reshape(2, 4)
    frame = {"format": "raw", "width": 4, "height": 2, "tile": tile, "bits": 12}
    said = values.write(host, 0, Raw(sites, tile, 12))
    assert host.asked == [(0, frame)] and host.held() == sites.tobytes()
    got = values.read(said)
    assert (got.tile, got.bits) == (tile, 12)
    assert np.array_equal(got.sites, sites) and not got.sites.flags.writeable


@pytest.mark.parametrize(
    ("number", "sent"),
    [
        (1.5, 1.5),
        (3, 3.0),
        (np.float32(0.25), 0.25),
        (np.uint16(7), 7.0),
        (math.inf, "inf"),
        (-math.inf, "-inf"),
        (math.nan, "nan"),
    ],
)
def test_numbers_go_both_ways(number, sent):
    one = values.write(None, 0, number)
    assert one == {"kind": "scalar", "value": sent}
    named = values.write(None, 0, {"n": number})
    assert named == {"kind": "table", "values": {"n": sent}}
    for got in (values.read(one), values.read(named)["n"]):
        assert type(got) is float
        assert got == number or (math.isnan(got) and math.isnan(number))


@pytest.mark.parametrize(
    ("made", "why"),
    [
        (None, "not NoneType"),
        (True, "not bool"),
        (np.True_, "not bool"),
        ("text", "not str"),
        ([1, 2], "not list"),
        ({"n": "x"}, "a number is needed, not str"),
        ({"n": True}, "a number is needed, not bool"),
        (np.zeros((2, 2)), "not float64"),
        (np.zeros((2, 2), dtype=">u2"), "not >u2"),
        (np.zeros(4, dtype="u1"), "2 or 3 axes, not 1"),
        (np.zeros((1, 2, 3, 4), dtype="u1"), "2 or 3 axes, not 4"),
        (Raw(np.zeros((2, 2), dtype="u1"), "rggb", 8), "not uint8 in 2"),
        (Raw(np.zeros((2, 2, 1), dtype="u2"), "rggb", 8), "not uint16 in 3"),
        (Raw(np.zeros((2, 2), dtype="u2"), "rgb", 8), "not 'rgb'"),
    ],
)
def test_what_isnt_an_output_is_refused_before_the_host_is_asked(host, made, why):
    with pytest.raises((TypeError, ValueError), match=why):
        values.write(host, 0, made)
    assert host.asked == []


def test_a_whole_number_comes_as_a_float():
    assert type(values.read({"kind": "scalar", "value": 3})) is float
    assert type(values.read({"kind": "table", "values": {"n": 3}})["n"]) is float


def test_an_input_it_doesnt_know_is_refused():
    with pytest.raises(ValueError, match="kind 'video'"):
        values.read({"kind": "video"})
    with pytest.raises(ValueError, match="'NaN' isn't a number"):
        values.read({"kind": "scalar", "value": "NaN"})


class Once(Host):
    """A host that uses each output's memory again, and answers to a worker's calls."""

    def ask(self, type: str, *, index: int, frame: dict) -> str:
        if len(self.made) <= index:
            super().ask(type, index=index, frame=frame)
        return self.made[index].name

    def serve(self, answers: dict) -> None:
        self.answers = answers


@pytest.fixture
def once():
    host = Once()
    yield host
    for path in host.made:
        path.unlink(missing_ok=True)


@pytest.mark.parametrize(
    ("given", "frame"),
    [
        (np.arange(6, dtype="u1").reshape(2, 3), image(3, 2, 1, "u8")),
        (
            np.arange(6, dtype="u2").reshape(2, 3),
            {"format": "raw", "width": 3, "height": 2, "tile": "rggb", "bits": 12},
        ),
    ],
)
def test_a_worker_maps_memory_used_again_only_once(once, monkeypatch, given, frame):
    mapped = []
    real = shm._map
    monkeypatch.setattr(shm, "_map", lambda n, *rest: mapped.append(n) or real(n, *rest))
    node = nodes.Node.of("a.copy", "Copies it.", 1, _copy(frame["format"]))
    worker.serve(once, {"a.copy": node}, {})
    out = once.ask("output", index=0, frame=frame)
    name = once.memory(given.tobytes())
    inputs = [{"kind": "frame", "segment": name, "frame": frame}]
    for _ in range(3):
        once.answers["run"]({"node": "a.copy", "params": {}, "inputs": inputs})
    assert mapped == [name, out]
    assert once.made[0].read_bytes() == given.tobytes()


def _copy(format: str):
    def image(a: nodes.Image) -> nodes.Image:
        return a

    def raw(a: Raw) -> Raw:
        return a

    return raw if format == "raw" else image


def test_a_call_says_how_long_the_node_took_in_milliseconds(once, monkeypatch):
    clock = iter([10.0, 10.25])
    monkeypatch.setattr(worker.time, "perf_counter", lambda: next(clock))

    def one() -> float:
        return 1.0

    worker.serve(once, {"a.one": nodes.Node.of("a.one", "One.", 1, one)}, {})
    ran = once.answers["run"]({"node": "a.one", "params": {}, "inputs": []})
    assert ran["work_ms"] == 250.0
