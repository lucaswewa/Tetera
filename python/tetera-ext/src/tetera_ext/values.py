"""A step's inputs and outputs, between messages and Python (P2.04b, ADR-0028).

- An image is a NumPy array, rows by columns, with a third axis for 3 or 4 channels, of
  `uint8`, `uint16` or `float32`.
- A raw frame is a `Raw`.
- A number is a `float`; named numbers are a `dict`.
"""

import math
import numbers
from dataclasses import dataclass
from typing import Any

import numpy as np

from . import shm
from .protocol import Channel

# Each sample's name in a message, and its type.
_SAMPLES = {"u8": np.dtype("u1"), "u16": np.dtype("<u2"), "f32": np.dtype("<f4")}

# The numbers JSON hasn't, as they are sent.
_TEXTS = {"nan": math.nan, "inf": math.inf, "-inf": -math.inf}

TILES = ("rggb", "bggr", "grbg", "gbrg")


@dataclass(frozen=True)
class Raw:
    """A raw frame: one 16-bit number a site, behind the colour filter."""

    sites: np.ndarray
    """Its sites, rows by columns, `uint16`."""
    tile: str
    """Its first 2 × 2 tile: `rggb`, `bggr`, `grbg` or `gbrg`."""
    bits: int
    """How many of the 16 bits count."""


def read(value: dict[str, Any], maps: shm.Maps | None = None) -> Any:
    """An input, as Python. A frame shares the host's memory and is read-only. The host uses the
    memory again, so what a step keeps of a frame after its call must be a copy."""
    match value["kind"]:
        case "scalar":
            return _number(value["value"])
        case "table":
            return {name: _number(n) for name, n in value["values"].items()}
        case "frame":
            return _frame(value["segment"], value["frame"], writable=False, maps=maps)
        case other:
            raise ValueError(f"an input of kind {other!r}")


def write(
    channel: Channel, index: int, made: Any, maps: shm.Maps | None = None
) -> dict[str, Any]:
    """Output `index`, as the message says it. A frame is copied into memory asked of the
    host."""
    if isinstance(made, numbers.Real):
        return {"kind": "scalar", "value": _sent(made)}
    if isinstance(made, dict):
        return {"kind": "table", "values": {str(k): _sent(n) for k, n in made.items()}}
    frame, samples = _described(made)
    segment = channel.ask("output", index=index, frame=frame)
    memory = _frame(segment, frame, writable=True, maps=maps)
    np.copyto(memory.sites if isinstance(memory, Raw) else memory, samples)
    return {"kind": "frame", "segment": segment, "frame": frame}


def _frame(
    segment: str, frame: dict[str, Any], *, writable: bool, maps: shm.Maps | None
) -> Any:
    """The frame in `segment`, sharing its memory."""
    shape = (frame["height"], frame["width"])
    if frame["format"] == "raw":
        sites = shm.array(segment, _SAMPLES["u16"], shape, writable=writable, maps=maps)
        return Raw(sites, frame["tile"], frame["bits"])
    if frame["channels"] != 1:
        shape = (*shape, frame["channels"])
    return shm.array(segment, _SAMPLES[frame["sample"]], shape, writable=writable, maps=maps)


def _described(made: Any) -> tuple[dict[str, Any], np.ndarray]:
    """A frame a step made: its shape and format, and its samples."""
    if isinstance(made, Raw):
        sites = np.asarray(made.sites)
        if sites.ndim != 2 or sites.dtype != _SAMPLES["u16"]:
            raise TypeError(
                f"a raw frame's sites are uint16 in 2 axes, not {sites.dtype} in {sites.ndim}"
            )
        if made.tile not in TILES:
            raise ValueError(f"a raw frame's tile is one of {', '.join(TILES)}, not {made.tile!r}")
        height, width = sites.shape
        frame = {
            "format": "raw",
            "width": width,
            "height": height,
            "tile": made.tile,
            "bits": int(made.bits),
        }
        return frame, sites
    if not isinstance(made, np.ndarray):
        raise TypeError(
            f"an output is an array, a Raw, a number or a dict, not {type(made).__name__}"
        )
    sample = next((name for name, t in _SAMPLES.items() if made.dtype == t), None)
    if sample is None:
        raise TypeError(f"an image's samples are uint8, uint16 or float32, not {made.dtype}")
    if made.ndim not in (2, 3):
        raise TypeError(f"an image has 2 or 3 axes, not {made.ndim}")
    if made.ndim == 3 and made.shape[2] == 1:
        made = made[:, :, 0]
    height, width = made.shape[:2]
    frame = {
        "format": "image",
        "width": width,
        "height": height,
        "channels": made.shape[2] if made.ndim == 3 else 1,
        "sample": sample,
    }
    return frame, made


def _number(sent: Any) -> float:
    """A number as it was sent."""
    if isinstance(sent, str):
        if sent not in _TEXTS:
            raise ValueError(f"{sent!r} isn't a number")
        return _TEXTS[sent]
    return float(sent)


def _sent(number: Any) -> float | str:
    """A number, as it is sent."""
    if not isinstance(number, numbers.Real) or isinstance(number, bool | np.bool_):
        raise TypeError(f"a number is needed, not {type(number).__name__}")
    n = float(number)
    if math.isnan(n):
        return "nan"
    if math.isinf(n):
        return "inf" if n > 0 else "-inf"
    return n
