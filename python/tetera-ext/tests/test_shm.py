"""Segments mapped as NumPy arrays: shared, not copied; read-only unless asked; and refused,
with why, when a segment isn't one, or is too small. The segments here are the tests' own files
in /dev/shm, named as the host names its own; the host's are in `tetera-shm`'s tests."""

import itertools
import os
from pathlib import Path

import numpy as np
import pytest

from tetera_ext import shm

NUMBERS = itertools.count(1_000_000)


@pytest.fixture
def segment():
    """Makes segments holding the bytes given, and takes them away after the test."""
    made = []

    def make(data: bytes) -> str:
        name = f"tetera-{os.getpid()}-{next(NUMBERS)}"
        path = Path("/dev/shm") / name
        path.write_bytes(data)
        made.append(path)
        return name

    yield make
    for path in made:
        path.unlink(missing_ok=True)


def held(name: str) -> bytes:
    return (Path("/dev/shm") / name).read_bytes()


@pytest.mark.parametrize("dtype", ["uint8", "uint16", "float32"])
def test_each_kind_of_sample_is_read_where_it_is(segment, dtype):
    samples = np.arange(24, dtype=dtype)
    got = shm.array(segment(samples.tobytes()), dtype, (2, 4, 3))
    assert got.dtype == np.dtype(dtype) and got.shape == (2, 4, 3)
    assert np.array_equal(got, samples.reshape(2, 4, 3))


def test_samples_are_read_from_an_offset(segment):
    samples = np.arange(10, dtype="uint16")
    got = shm.array(segment(samples.tobytes()), "uint16", (3,), offset=8)
    assert got.tolist() == [4, 5, 6]


def test_an_output_written_is_the_segments_own_memory(segment):
    name = segment(bytes(8))
    out = shm.array(name, "uint16", (2, 2), writable=True)
    out[1, 0] = 0x0201
    assert held(name) == bytes([0, 0, 0, 0, 1, 2, 0, 0])
    # Two maps of one segment are one memory.
    again = shm.array(name, "uint16", (2, 2))
    out[0, 0] = 7
    assert again[0, 0] == 7


def test_an_input_is_read_only_and_cant_be_made_writable(segment):
    name = segment(bytes(4))
    image = shm.array(name, "uint8", (2, 2))
    assert not image.flags.writeable
    with pytest.raises(ValueError, match="read-only"):
        image[0, 0] = 1
    with pytest.raises(ValueError, match="WRITEABLE"):
        image.flags.writeable = True
    assert held(name) == bytes(4)


def test_an_input_can_be_mapped_from_a_segment_it_may_not_write(segment):
    name = segment(b"\x05")
    (Path("/dev/shm") / name).chmod(0o400)
    assert shm.array(name, "uint8", (1,)).tolist() == [5]
    with pytest.raises(shm.SegmentError, match="can't be opened: Permission denied"):
        shm.array(name, "uint8", (1,), writable=True)


def test_an_array_outlives_the_segments_name(segment):
    name = segment(b"\x01\x02\x03")
    image = shm.array(name, "uint8", (3,))
    (Path("/dev/shm") / name).unlink()
    assert image[1:].tolist() == [2, 3]
    with pytest.raises(shm.SegmentError, match="can't be opened: No such file"):
        shm.array(name, "uint8", (3,))


def test_no_descriptor_is_left_open(segment):
    name = segment(bytes(16))
    before = set(os.listdir("/proc/self/fd"))
    arrays = [shm.array(name, "uint8", (16,)) for _ in range(3)]
    with pytest.raises(shm.SegmentError):
        shm.array(name, "uint8", (17,))
    del arrays
    assert set(os.listdir("/proc/self/fd")) == before


@pytest.mark.parametrize(
    "name",
    [
        "",
        "tetera-1",
        "tetera-1-",
        "tetera--1-2",
        "tetera-1-2x",
        "tetera-1-2\n",
        "other-1-2",
        "../shm/tetera-1-2",
        "/dev/shm/tetera-1-2",
        "tetera-1-2/../../etc/passwd",
        "tetera-١-2",
    ],
)
def test_only_a_segments_name_is_opened(name):
    with pytest.raises(shm.SegmentError, match="isn't a segment's name"):
        shm.array(name, "uint8", (1,))


def test_a_link_isnt_followed(segment, tmp_path):
    secret = tmp_path / "secret"
    secret.write_bytes(b"secret")
    link = Path("/dev/shm") / segment(b"")
    link.unlink()
    link.symlink_to(secret)
    with pytest.raises(shm.SegmentError, match="can't be opened"):
        shm.array(link.name, "uint8", (6,))


@pytest.mark.parametrize(
    ("dtype", "shape", "offset", "why"),
    [
        ("uint16", (3, 3), 0, "holds 16 bytes, fewer than 18"),
        ("uint8", (8,), 9, "holds 16 bytes, fewer than 17"),
        ("uint8", (2**40, 2**40), 0, "fewer than 1208925819614629174706176"),
        ("uint8", (), 0, "holds nothing"),
        ("uint8", (4, 0), 0, "holds nothing"),
        ("uint8", (-1, -1), 0, "holds nothing"),
        ("uint16", (1,), 1, "byte 1 isn't where a sample"),
        ("uint8", (1,), -1, "byte -1 isn't where a sample"),
        ("float64", (1,), 0, "holds no samples of type float64"),
        (">u2", (1,), 0, "holds no samples of type >u2"),
        ("object", (1,), 0, "holds no samples of type object"),
    ],
)
def test_what_a_segment_cant_hold_is_refused(segment, dtype, shape, offset, why):
    with pytest.raises(shm.SegmentError, match=why):
        shm.array(segment(bytes(16)), dtype, shape, offset=offset)


def test_a_map_is_kept_and_used_again(segment):
    maps = shm.Maps(kept=2)
    name = segment(bytes(8))
    first = maps.get(name, 8, False)
    assert maps.get(name, 4, False) is first
    assert maps.get(name, 8, True) is not first, "one to write is another"
    assert not shm.array(name, "uint8", (8,), maps=maps).flags.writeable
    out = shm.array(name, "uint8", (8,), writable=True, maps=maps)
    out[3] = 9
    assert shm.array(name, "uint8", (8,), maps=maps)[3] == 9
    with pytest.raises(shm.SegmentError, match="holds 8 bytes, fewer than 9"):
        shm.array(name, "uint8", (9,), maps=maps)


def test_the_map_used_longest_ago_goes_and_its_arrays_stay(segment):
    maps = shm.Maps(kept=2)
    one, two, three = (segment(bytes([n])) for n in (1, 2, 3))
    array = shm.array(one, "uint8", (1,), maps=maps)
    kept = {n: maps.get(n, 1, False) for n in (one, two)}
    maps.get(one, 1, False)
    maps.get(three, 1, False)
    assert maps.get(one, 1, False) is kept[one]
    assert maps.get(two, 1, False) is not kept[two]
    del kept
    maps.get(three, 1, False)
    assert array.tolist() == [1]


def test_a_map_that_cant_be_made_isnt_kept(segment):
    maps = shm.Maps()
    name = segment(b"")
    with pytest.raises(shm.SegmentError):
        maps.get(name, 1, False)
    (Path("/dev/shm") / name).write_bytes(b"x")
    assert maps.get(name, 1, False)[:] == b"x"
