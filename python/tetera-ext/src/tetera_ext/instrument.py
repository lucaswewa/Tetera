"""The instrument, lent to a workflow for its run (P2.06b, ADR-0029): the same calls as a Rust
workflow's.

- **The calls that use the microscope need the `instrument` permission** in the manifest.
  Reading saved datasets, `progress`, and freeing a frame don't (API 1.1). A workflow whose
  extension doesn't ask for the permission runs as a compute job, beside the microscope's
  jobs, and can only read.
- **A call that is refused, or fails,** raises `InstrumentError`.
- **Once the run is cancelled, every call raises `Cancelled`,** which ends the workflow. It
  isn't an `Exception`, so `except Exception` doesn't stop it.
- **At most 8 frames are held at once,** frames taken and frames read together. A frame is
  freed when nothing refers to it, at the end of its `with`, or by `release()`.
- **A frame added to a dataset is written behind the run** (P3.04a): `add` returns once the
  host has it, and the frame is written while the stage moves on. A write that fails is said at
  the next `add`, or at `finish`.

Positions are in µm, and times in ms.
"""

import math
import numbers
import weakref
from collections import deque
from dataclasses import dataclass
from typing import Any, NamedTuple

import numpy as np

from . import values
from .protocol import Channel, HostError
from .values import Raw


class InstrumentError(Exception):
    """A call that the instrument refused, or that failed: why."""


class Position(NamedTuple):
    """A position of the stage, µm. `instrument.move_to(*position)` goes there."""

    x: float
    y: float
    z: float


@dataclass(frozen=True)
class Objective:
    """An objective."""

    name: str
    magnification: float
    numerical_aperture: float


@dataclass(frozen=True)
class Light:
    """A light."""

    channel: str
    """Its name."""
    on: bool
    intensity: float
    """How bright, from 0 to 1."""
    colour_temperature_k: float | None = None
    """Its colour temperature, K, if it has one."""


@dataclass(frozen=True)
class Camera:
    """The camera, as a run's frames are taken."""

    exposure_ms: float | None = None
    gain: float | None = None
    binning: int | None = None
    """The binning (P3.09a): the camera's mode whose frame is the whole sensor's divided by this
    each way, the same field in fewer, larger pixels; none for 1, the whole sensor."""


@dataclass(frozen=True)
class Geometry:
    """How a frame's pixels lie on the stage (API 1.1): from the calibration, or else from the
    objective's nominal magnification, with the camera taken as square to the stage."""

    pixel_size_um: float
    """A pixel's size at the sample, µm."""
    width: int
    """A frame's width, pixels."""
    height: int
    """A frame's height, pixels."""
    angle_deg: float
    """How far the camera's rows are turned from the stage's x axis, degrees, counterclockwise."""
    camera_to_stage: tuple[tuple[float, float], tuple[float, float]]
    """From a pixel's place to the stage's, row by row. A pixel `dx` columns and `dy` rows from
    the frame's middle lies `(m[0][0] dx + m[0][1] dy, m[1][0] dx + m[1][1] dy)` µm from where
    the stage was. The angle and the pixel size are in it."""
    calibration: int | None
    """The calibration version it comes from: none if it is nominal."""

    def to_stage(self, dx: float, dy: float) -> tuple[float, float]:
        """Where a pixel `dx` columns and `dy` rows from the frame's middle lies, µm from where
        the stage was."""
        (a, b), (c, d) = self.camera_to_stage
        return (a * dx + b * dy, c * dx + d * dy)


@dataclass(frozen=True)
class Travel:
    """How far the stage goes along each axis, its least and its most, µm (P3.04a). A move
    beyond it is refused."""

    x: tuple[float, float]
    y: tuple[float, float]
    z: tuple[float, float]

    def check(self, position: Position) -> str | None:
        """Why `position` is beyond it, the first coordinate that is: none if it is within."""
        for axis, v, (lo, hi) in zip("xyz", position, (self.x, self.y, self.z), strict=True):
            if not lo <= v <= hi:
                return f"{axis} {v} µm is beyond the stage's travel, {lo} to {hi} µm"
        return None


@dataclass(frozen=True)
class State:
    """How the instrument is."""

    position: Position
    objective: Objective | None
    """The one fitted."""
    lights: list[Light]
    camera: Camera
    field: tuple[float, float]
    """A frame's width and height at the sample, µm."""
    geometry: Geometry
    """How a frame's pixels lie on the stage."""
    travel: Travel
    """How far the stage goes (P3.04a)."""
    depth_of_field_um: float | None = None
    """The fitted objective's depth of field, µm, as autofocus counts it (P3.05b): none with no
    objective fitted."""


@dataclass(frozen=True)
class Focused:
    """What autofocus found."""

    z: float | None
    """The focus's z, µm, where the stage is: none if it found none, and the stage is where it
    was."""
    why: str | None
    """Why it found none."""
    sharpness: float | None = None
    """How sharp it was (P3.05b): the measure at its sharpest position, as its measure counts,
    found or not; none if it measured nothing."""


@dataclass(frozen=True)
class Made:
    """A dataset, finished."""

    id: str
    frames: int


@dataclass(frozen=True)
class Place:
    """Where and when one of a saved dataset's frames was taken."""

    position: Position | None
    """Where the stage was: none if the dataset didn't record it."""
    time_ms: float
    """When its exposure started, ms after the first frame's."""
    name: str | None = None
    """Its name, if the workflow that added it gave one (P3.04a)."""


@dataclass(frozen=True)
class DatasetAbout:
    """What a saved dataset holds."""

    id: str
    name: str
    frames: int
    """How many frames it has."""
    width: int
    """A frame's width, pixels."""
    height: int
    """A frame's height, pixels."""
    bayer: str | None
    """The colour filter's layout, such as `"RGGB"`: none for a grey camera."""
    bits: int
    """How many bits of each sample the camera uses."""
    pixel_size_um: float
    """A pixel's size at the sample, µm."""
    objective: Objective | None
    """The objective it was taken with, if it is known."""
    geometry: Geometry
    """How its frames' pixels lie on the stage: as it recorded it, or from the calibration
    version it names, or else nominal."""
    each: list[Place]
    """Where and when each frame was taken, in order."""
    plan: Any = None
    """The plan the workflow that made it kept with it (P3.04a), as it was given, if it kept
    one (P3.05b)."""


# Where a frame was taken, when a saved dataset didn't record it: not a number, never a
# made-up place.
_NOWHERE = Position(math.nan, math.nan, math.nan)


class Frame:
    """A frame the instrument took, or one read from a saved dataset."""

    image: np.ndarray | Raw
    """Its samples: a `Raw`, or the array its recipe made. They are read-only, and stay as they
    are after the frame is freed."""
    position: Position
    """Where the stage was. A frame read from a dataset that didn't record it has NaN for x, y
    and z."""
    numbers: dict[str, float]
    """The numbers its recipe gave."""

    def __init__(self, instrument: "Instrument", reply: dict[str, Any]) -> None:
        answer = reply["answer"]
        self._instrument = instrument
        self._number = answer["frame"]
        # Only noted when the frame goes, which may be in the middle of another call.
        self._free = weakref.finalize(self, instrument._dropped.append, self._number)
        self._free.atexit = False
        self.image = values.read(reply["frame"])
        at = _position(answer.get("position"))
        self.position = _NOWHERE if at is None else at
        # JSON has no NaN: such a number comes as nothing.
        numbers = answer.get("numbers", {})
        self.numbers = {name: math.nan if n is None else n for name, n in numbers.items()}

    def release(self) -> None:
        """Frees it, now. A frame that is free can't be added to a dataset."""
        self._free()
        self._instrument._free_dropped()

    def __enter__(self) -> "Frame":
        return self

    def __exit__(self, *_: object) -> None:
        self.release()


class Instrument:
    """The instrument, during a workflow's run."""

    def __init__(self, channel: Channel) -> None:
        self._channel = channel
        # The numbers of the frames that went, and that the host isn't told of yet.
        self._dropped: deque[int] = deque()

    def _reply(self, call: str, **fields: Any) -> dict[str, Any]:
        try:
            return self._channel.ask("instrument", request={"call": call, **fields})
        except HostError as e:
            raise InstrumentError(str(e)) from None

    def _free_dropped(self) -> None:
        while self._dropped:
            self._reply("release", frame=self._dropped.popleft())

    def _ask(self, call: str, **fields: Any) -> Any:
        self._free_dropped()
        return self._reply(call, **fields)["answer"]

    def state(self) -> State:
        """How it is."""
        answer = self._ask("state")
        fitted = answer["objective"]
        return State(
            position=Position(**answer["position"]),
            objective=None if fitted is None else Objective(**fitted),
            lights=[Light(**light) for light in answer["lights"]],
            camera=Camera(**answer["camera"]),
            field=tuple(answer["field"]),
            geometry=_geometry(answer["geometry"]),
            travel=Travel(**{axis: tuple(answer["travel"][axis]) for axis in "xyz"}),
            depth_of_field_um=answer.get("depth_of_field_um"),
        )

    def move_to(self, x: float, y: float, z: float) -> Position:
        """Moves the stage, and waits until it is still: where it is."""
        to = {"x": float(x), "y": float(y), "z": float(z)}
        return Position(**self._ask("move", to=to))

    def light(
        self,
        channel: str,
        *,
        on: bool,
        intensity: float,
        colour_temperature_k: float | None = None,
    ) -> Light:
        """Sets a light: as it is then."""
        answer = self._ask(
            "light",
            channel=channel,
            on=bool(on),
            intensity=float(intensity),
            colour_temperature_k=_number(colour_temperature_k),
        )
        return Light(**answer)

    def camera(
        self,
        *,
        exposure_ms: float | None = None,
        gain: float | None = None,
        binning: int | None = None,
    ) -> Camera:
        """Sets the camera, for this run: as it is then. What is left out stays as it is.
        `binning` is a whole factor the camera has a mode for, 1 for the whole sensor."""
        fields = {"exposure_ms": _number(exposure_ms), "gain": _number(gain)}
        if binning is not None:
            if isinstance(binning, bool) or not isinstance(binning, numbers.Integral):
                raise TypeError(f"a binning is a whole number, not {binning!r}")
            fields["binning"] = int(binning)
        answer = self._ask("camera", **fields)
        return Camera(**answer)

    def snap(self, recipe: str | None = None, *, settle_ms: float | None = None) -> Frame:
        """Takes a frame: raw, or through `recipe`, which gives one frame or image, and may give
        numbers. A recipe's `dark` and `flat` come from the calibration in use, the dark taken
        at the frame's exposure and gain. Its exposure starts once the stage has been still for
        `settle_ms`, 50 when not given."""
        self._free_dropped()
        return Frame(self, self._reply("snap", recipe=recipe, settle_ms=_number(settle_ms)))

    def autofocus(
        self,
        *,
        around: float | None = None,
        range: float | None = None,  # noqa: A002, the call's own name
        step: float | None = None,
        measure: str | None = None,
    ) -> Focused:
        """Focuses, with the stock autofocus. Each option left out is its own (P3.05b): about
        `around`, µm, or where the stage is, the stage going there first; `range` depths of
        field either side, more than 0 and at most 20, or 8; by `step`, from 0.1 to the range,
        or 1, the fine sweep two steps either side of the coarse peak by half steps; measured
        by `measure`, `"brenner"`, `"laplacian_variance"`, `"normalised_variance"` or
        `"tenengrad"`, or normalised variance."""
        given = {
            "around": _number(around),
            "range": _number(range),
            "step": _number(step),
            "measure": measure,
        }
        asked = {name: value for name, value in given.items() if value is not None}
        return Focused(**self._ask("autofocus", **asked))

    def dataset(self, project: str, name: str, *, frames: int, plan: Any = None) -> None:
        """Makes dataset `name` in `project`, for this run to add `frames` frames to, at most.
        There is one at a time. `plan`, the workflow's plan, such as a scan's places, is kept in
        its metadata as it is given: anything JSON can hold (P3.04a)."""
        fields: dict[str, Any] = {"project": project, "name": name, "frames": int(frames)}
        if plan is not None:
            fields["plan"] = plan
        self._ask("dataset", **fields)

    def add(self, frame: Frame, name: str | None = None) -> int:
        """Adds `frame` to the dataset, as the camera took it, with its position, and `name` if
        it is given, such as a place's: up to 64 characters, not blank (P3.04a). How many it
        has. It is written behind the run: a write that fails is said at the next `add`, or at
        `finish`."""
        if name is None:
            return self._ask("add", frame=frame._number)
        return self._ask("add", frame=frame._number, name=name)

    def finish(self) -> Made:
        """Finishes the dataset, once its frames are written. One left open is finished when
        the run ends, if it has frames."""
        return Made(**self._ask("finish"))

    def progress(self, done: float, message: str) -> None:
        """Says how far the run has got: `done` from 0 to 1, and what it is doing."""
        self._ask("progress", done=float(done), message=message)

    def dataset_info(self, dataset: str) -> DatasetAbout:
        """What saved dataset `dataset`, its ID, holds. It needs no permission. A dataset
        still being written is refused."""
        answer = self._ask("dataset_info", dataset=dataset)
        fitted = answer["objective"]
        return DatasetAbout(
            id=answer["id"],
            name=answer["name"],
            frames=answer["frames"],
            width=answer["width"],
            height=answer["height"],
            bayer=answer["bayer"],
            bits=answer["bits"],
            pixel_size_um=answer["pixel_size_um"],
            objective=None if fitted is None else Objective(**fitted),
            geometry=_geometry(answer["geometry"]),
            each=[
                Place(_position(p["position"]), p["time_ms"], p.get("name"))
                for p in answer["each"]
            ],
            plan=answer.get("plan"),
        )

    def read_frame(self, dataset: str, index: int, recipe: str | None = None) -> Frame:
        """Reads frame `index`, from 0, of saved dataset `dataset`: raw, as the camera took it,
        or through `recipe`, as `snap` takes one. A recipe's `dark` and `flat` come from the
        calibration that the dataset names. The frame is lent as a frame taken is, and counts
        towards the 8. It needs no permission, and can't be added to a dataset."""
        self._free_dropped()
        fields: dict[str, Any] = {"dataset": dataset, "index": int(index)}
        if recipe is not None:
            fields["recipe"] = recipe
        return Frame(self, self._reply("read_frame", **fields))


def _geometry(given: dict[str, Any]) -> Geometry:
    """A geometry the host gave."""
    (a, b), (c, d) = given["camera_to_stage"]
    return Geometry(
        pixel_size_um=given["pixel_size_um"],
        width=given["width"],
        height=given["height"],
        angle_deg=given["angle_deg"],
        camera_to_stage=((a, b), (c, d)),
        calibration=given["calibration"],
    )


def _position(given: dict[str, float] | None) -> Position | None:
    """A position the host gave, if it gave one."""
    return None if given is None else Position(**given)


def _number(given: float | None) -> float | None:
    """`given`, as a plain number if it is one: NumPy's aren't all JSON's."""
    return None if given is None else float(given)
