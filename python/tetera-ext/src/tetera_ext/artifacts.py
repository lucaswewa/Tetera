"""Artifacts: what a node or a workflow found or made, kept by Tetera (P2.07a″, ADR-0030).

    from tetera_ext import artifacts

    cells = artifacts.table("cells", [artifacts.Column("area", unit="µm²")], [[31.5], [28.0]])
    artifacts.image("mask", mask)
    artifacts.report("summary", "# Cells\\n\\nTwo were found.", shows=[cells])

- **Each function gives the artifact's id,** which a report names to show it.
- **It is checked.** One that is wrong raises `ArtifactError`, with why.
- **A node's** are kept with its batch's first result, if its run goes well. The live view keeps
  none.
- **A workflow's** are kept at once, with the dataset it is making, or the last one it finished.
  With `dataset=`, it names the dataset itself (API 1.1). A workflow without the `instrument`
  permission makes no dataset, so it must name one.
- **A pyramid larger than memory,** a workflow's, is written a region at a time (P3.02d′):

      with artifacts.pyramid_by_regions("mosaic", (40_000, 30_000), channels=3) as mosaic:
          for x, y, tile in tiles:
              mosaic.region(x, y, tile)

  Tetera writes each region as it comes, and makes the smaller levels at the end.
- **A volume,** grey or in colour, is given a plane at a time (P3.07a): `planes` may be a sequence
  that reads each plane as it is indexed. A workflow's is written to disk plane by plane, and
  Tetera makes its smaller levels at the end.
- **In a test,** `with collected() as made:` gives those that were made. They aren't checked.
"""

import contextlib
import contextvars
import math
from collections.abc import Iterable, Iterator, Sequence
from dataclasses import dataclass, field
from typing import Any

import numpy as np

from . import shm
from .protocol import Channel, HostError

# Each sample's name, and its type.
_SAMPLES = {"u8": np.dtype("u1"), "u16": np.dtype("<u2"), "f32": np.dtype("<f4")}


class ArtifactError(Exception):
    """An artifact that was refused: why."""


@dataclass(frozen=True)
class Column:
    """A table's column."""

    name: str
    type: str = "number"
    """What its cells hold: `number`, `integer`, `text` or `boolean`."""
    unit: str | None = None
    summary: str = ""


@dataclass(frozen=True)
class Shape:
    """A shape on a frame, in pixels from its top left corner. Made by `point`, `line`,
    `polygon` or `box`."""

    at: dict[str, Any]
    label: str = ""
    properties: dict[str, Any] = field(default_factory=dict)


def point(x: float, y: float, label: str = "", **properties: Any) -> Shape:
    """A point."""
    return Shape({"shape": "point", "x": float(x), "y": float(y)}, label, properties)


def line(points: Iterable[Any], label: str = "", **properties: Any) -> Shape:
    """A line along two points or more, each an x and a y."""
    return Shape({"shape": "line", "points": _points(points)}, label, properties)


def polygon(points: Iterable[Any], label: str = "", **properties: Any) -> Shape:
    """A polygon of three points or more, closed from the last to the first."""
    return Shape({"shape": "polygon", "points": _points(points)}, label, properties)


def box(
    x: float, y: float, width: float, height: float, label: str = "", **properties: Any
) -> Shape:
    """A box: its left side, its top, its width and its height."""
    at = {"x": float(x), "y": float(y), "width": float(width), "height": float(height)}
    return Shape({"shape": "box", **at}, label, properties)


@dataclass(frozen=True)
class Collected:
    """An artifact made in a test."""

    id: str
    name: str
    contents: dict[str, Any]
    parts: list[np.ndarray]
    summary: str
    frame: int | None
    dataset: str | None = None
    """The dataset it names, if it names one."""


class _Host:
    """The host, during a run."""

    def __init__(self, channel: Channel, maps: shm.Maps | None) -> None:
        self._channel = channel
        self._maps = maps

    def _ask(self, type: str, **fields: Any) -> Any:
        try:
            return self._channel.ask(type, **fields)
        except HostError as e:
            raise ArtifactError(str(e)) from None

    def make(self, artifact: dict[str, Any], parts: Iterable[np.ndarray]) -> str:
        id = self.begin(artifact)
        try:
            for n, samples in enumerate(parts):
                segment = self._ask("memory", artifact=id, part=n)
                memory = shm.array(
                    segment, samples.dtype, samples.shape, writable=True, maps=self._maps
                )
                np.copyto(memory, samples)
                self._ask("artifact", request={"call": "part", "id": id, "part": n})
            return self._ask("artifact", request={"call": "finish", "id": id})
        except BaseException:
            # The first error is the one to tell.
            with contextlib.suppress(Exception):
                self.drop(id)
            raise

    def begin(self, artifact: dict[str, Any]) -> str:
        return self._ask("artifact", request={"call": "begin", "artifact": artifact})

    def region(self, id: str, at: list[int], samples: np.ndarray) -> None:
        size = [samples.shape[1], samples.shape[0]]
        segment = self._ask("memory", artifact=id, at=at, size=size)
        # Mapped for this region alone, and let go once it is copied: the next has its own.
        memory = shm.array(segment, samples.dtype, samples.shape, writable=True)
        np.copyto(memory, samples)
        del memory
        self._ask("artifact", request={"call": "region", "id": id, "at": at, "size": size})

    def finish(self, id: str) -> str:
        return self._ask("artifact", request={"call": "finish", "id": id})

    def drop(self, id: str) -> None:
        self._ask("artifact", request={"call": "drop", "id": id})


class _Collector:
    """What stands for the host in a test."""

    def __init__(self) -> None:
        self.made: list[Collected] = []
        self._begun = 0
        # Pyramids written by regions, each whole.
        self._open: dict[str, tuple[dict[str, Any], np.ndarray]] = {}

    def make(self, artifact: dict[str, Any], parts: Iterable[np.ndarray]) -> str:
        id = self.begin(artifact)
        kept = [samples.copy() for samples in parts]
        self._keep(id, artifact, kept)
        return id

    def begin(self, artifact: dict[str, Any]) -> str:
        id = f"artifact-{self._begun}"
        self._begun += 1
        contents = artifact["contents"]
        if "size" in contents:
            width, height = contents["size"]
            channels = contents["channels"]
            shape = (height, width) if channels == 1 else (height, width, channels)
            self._open[id] = (artifact, np.zeros(shape, _SAMPLES[contents["sample"]]))
        return id

    def region(self, id: str, at: list[int], samples: np.ndarray) -> None:
        picture = self._open[id][1]
        (x, y), (height, width) = at, samples.shape[:2]
        if x + width > picture.shape[1] or y + height > picture.shape[0]:
            raise ArtifactError(
                f"a region of {width} × {height} at ({x}, {y}), not inside the pyramid's "
                f"{picture.shape[1]} × {picture.shape[0]}"
            )
        picture[y : y + height, x : x + width] = samples

    def finish(self, id: str) -> str:
        artifact, picture = self._open.pop(id)
        self._keep(id, artifact, [picture])
        return id

    def drop(self, id: str) -> None:
        self._open.pop(id, None)

    def _keep(self, id: str, artifact: dict[str, Any], parts: list[np.ndarray]) -> None:
        self.made.append(
            Collected(
                id,
                artifact["name"],
                artifact["contents"],
                parts,
                artifact["summary"],
                artifact.get("frame"),
                artifact.get("dataset"),
            )
        )


# A thread that a node starts has none, as it can't share the channel.
_MAKER: contextvars.ContextVar[_Host | _Collector | None] = contextvars.ContextVar(
    "maker", default=None
)


@contextlib.contextmanager
def _made_by(maker: Any) -> Iterator[None]:
    before = _MAKER.set(maker)
    try:
        yield
    finally:
        _MAKER.reset(before)


def during(channel: Channel, maps: shm.Maps | None = None) -> Any:
    """For a worker's run: artifacts go to the host through `channel`."""
    return _made_by(_Host(channel, maps))


@contextlib.contextmanager
def collected() -> Iterator[list[Collected]]:
    """For a test: the artifacts made inside, as they are made."""
    collector = _Collector()
    with _made_by(collector):
        yield collector.made


def image(
    name: str,
    pixels: np.ndarray,
    *,
    pixel_size_um: float | None = None,
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """An image: rows by columns, with a third axis for 3 channels, of `uint8`, `uint16` or
    `float32`."""
    samples, kind = _image(pixels, "an image")
    height, width = samples.shape[:2]
    contents = {"kind": "image", "width": width, "height": height, **kind}
    contents["pixel_size_um"] = _number(pixel_size_um)
    return _make(name, contents, summary, frame, dataset, [samples])


def pyramid(
    name: str,
    levels: Sequence[np.ndarray],
    *,
    pixel_size_um: float | None = None,
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """An image in levels, the largest first, each as `image`'s, and of one type."""
    made = [_image(level, f"level {n}") for n, level in enumerate(levels)]
    if not made:
        raise ArtifactError("a pyramid without a level")
    _same([kind for _, kind in made], "levels")
    sizes = [[samples.shape[1], samples.shape[0]] for samples, _ in made]
    contents = {"kind": "pyramid", "levels": sizes, **made[0][1]}
    contents["pixel_size_um"] = _number(pixel_size_um)
    return _make(name, contents, summary, frame, dataset, [samples for samples, _ in made])


class Regions:
    """A pyramid being written by regions, as `pyramid_by_regions` began it. Used with `with`,
    it is finished at the end, or dropped if the code in it fails."""

    def __init__(self, maker: "_Host | _Collector", id: str, name: str, kind: dict[str, Any]):
        self._maker = maker
        self.id = id
        """Its id, which a report names to show it."""
        self._name = name
        self._kind = kind
        self._done: str | None = None

    def region(self, x: int, y: int, pixels: np.ndarray) -> None:
        """Writes `pixels` with their top left at (`x`, `y`) on the largest level: rows by
        columns, with a third axis for 3 channels, of the pyramid's type. They take the place of
        what was written there before."""
        self._open()
        samples, kind = _image(pixels, "a region")
        if kind != self._kind:
            raise ArtifactError(
                f"a region of {kind['channels']} channels of {kind['sample']}: pyramid "
                f"{self._name!r} has {self._kind['channels']} of {self._kind['sample']}"
            )
        if x < 0 or y < 0:
            raise ArtifactError(f"a region at ({x}, {y}): its top left is in the pyramid")
        self._maker.region(self.id, [int(x), int(y)], samples)

    def finish(self) -> str:
        """Finishes it, once every pixel was written: Tetera then makes the smaller levels. Its
        id."""
        self._open()
        self._done = "finished"
        return self._maker.finish(self.id)

    def drop(self) -> None:
        """Drops it: nothing of it is kept."""
        self._open()
        self._done = "dropped"
        self._maker.drop(self.id)

    def _open(self) -> None:
        if self._done is not None:
            raise ArtifactError(f"pyramid {self._name!r} was {self._done} already")

    def __enter__(self) -> "Regions":
        return self

    def __exit__(self, kind: Any, error: Any, trace: Any) -> None:
        if self._done is not None:
            return
        if error is None:
            self.finish()
            return
        # The first error is the one to tell.
        with contextlib.suppress(Exception):
            self.drop()


def pyramid_by_regions(
    name: str,
    size: tuple[int, int],
    *,
    channels: int = 1,
    dtype: Any = np.uint8,
    pixel_size_um: float | None = None,
    summary: str = "",
    dataset: str | None = None,
) -> Regions:
    """A pyramid written a region at a time, a workflow's, which may be larger than memory: its
    largest level's width and height, its channels, 1 or 3, and its samples' type, `uint8`,
    `uint16` or `float32`. Tetera writes each region as it comes, and at the finish makes its
    smaller levels, each half the one before until one fits a tile of 256."""
    given = np.dtype(dtype)
    sample = next((n for n, t in _SAMPLES.items() if given == t), None)
    if sample is None:
        raise ArtifactError(f"a pyramid's samples are uint8, uint16 or float32, not {given}")
    width, height = size
    kind = {"channels": int(channels), "sample": sample}
    contents = {"kind": "pyramid", "size": [int(width), int(height)], **kind}
    contents["pixel_size_um"] = _number(pixel_size_um)
    artifact: dict[str, Any] = {"name": name, "summary": summary, "contents": contents}
    if dataset is not None:
        artifact["dataset"] = str(dataset)
    maker = _MAKER.get()
    if maker is None:
        raise ArtifactError("artifacts are made during a run, in its own thread")
    return Regions(maker, maker.begin(artifact), name, kind)


def volume(
    name: str,
    planes: Sequence[np.ndarray] | np.ndarray,
    *,
    pixel_size_um: float | None = None,
    z_step_um: float | None = None,
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """A volume: planes from the lowest z, each as `image`'s, grey or in colour, all of one size,
    channels and type. Each is taken from `planes` and given in turn."""
    count = len(planes)
    if count == 0:
        raise ArtifactError("a volume without a plane")
    first, kind = _image(planes[0], "plane 0")
    height, width = first.shape[:2]
    contents = {
        "kind": "volume",
        "width": width,
        "height": height,
        "planes": count,
        "sample": kind["sample"],
        "pixel_size_um": _number(pixel_size_um),
        "z_step_um": _number(z_step_um),
    }
    # A grey volume is described as a host of API 1.0 took it.
    if kind["channels"] != 1:
        contents["channels"] = kind["channels"]

    def each() -> Iterator[np.ndarray]:
        yield first
        for n in range(1, count):
            samples, its = _image(planes[n], f"plane {n}")
            if (samples.shape, its) != (first.shape, kind):
                raise ArtifactError(
                    f"its planes aren't all alike: {n} is {(samples.shape, its)}, not "
                    f"{(first.shape, kind)}"
                )
            yield samples

    return _make(name, contents, summary, frame, dataset, each())


def table(
    name: str,
    columns: Iterable[Column | str],
    rows: Iterable[Iterable[Any]],
    *,
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """A table: in each row, a cell for each column. A column given as text is one of numbers.
    `None` and NaN are no value."""
    described = []
    for column in columns:
        if isinstance(column, str):
            column = Column(column)
        one: dict[str, Any] = {"name": column.name, "type": column.type}
        if column.unit is not None:
            one["unit"] = column.unit
        if column.summary:
            one["summary"] = column.summary
        described.append(one)
    cells = [[_plain(cell) for cell in row] for row in rows]
    contents = {"kind": "table", "columns": described, "rows": cells}
    return _make(name, contents, summary, frame, dataset, [])


def annotations(
    name: str,
    shapes: Iterable[Shape],
    *,
    size: tuple[int, int],
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """Shapes on a frame of `size`, its width and height in pixels: none goes beyond it."""
    said = []
    for shape in shapes:
        one: dict[str, Any] = {"at": shape.at}
        if shape.label:
            one["label"] = shape.label
        if shape.properties:
            one["properties"] = {k: _plain(v) for k, v in shape.properties.items()}
        said.append(one)
    width, height = size
    contents = {"kind": "annotations", "width": int(width), "height": int(height), "shapes": said}
    return _make(name, contents, summary, frame, dataset, [])


def report(
    name: str,
    markdown: str,
    *,
    shows: Iterable[str] = (),
    summary: str = "",
    frame: int | None = None,
    dataset: str | None = None,
) -> str:
    """A section of a report, in Markdown, and the ids of the artifacts it shows."""
    contents = {"kind": "report", "markdown": markdown, "shows": list(shows)}
    return _make(name, contents, summary, frame, dataset, [])


def _make(
    name: str,
    contents: dict[str, Any],
    summary: str,
    frame: int | None,
    dataset: str | None,
    parts: Iterable[np.ndarray],
) -> str:
    maker = _MAKER.get()
    if maker is None:
        raise ArtifactError("artifacts are made during a run, in its own thread")
    artifact: dict[str, Any] = {"name": name, "summary": summary, "contents": contents}
    if frame is not None:
        artifact["frame"] = int(frame)
    if dataset is not None:
        artifact["dataset"] = str(dataset)
    return maker.make(artifact, parts)


def _image(pixels: Any, what: str) -> tuple[np.ndarray, dict[str, Any]]:
    """The samples of `what`, an image, and their channels and type."""
    samples = np.asarray(pixels)
    name = next((n for n, t in _SAMPLES.items() if samples.dtype == t), None)
    if name is None:
        raise ArtifactError(
            f"{what}'s samples are uint8, uint16 or float32, not {samples.dtype}"
        )
    if samples.ndim == 3 and samples.shape[2] == 1:
        samples = samples[:, :, 0]
    if samples.ndim not in (2, 3):
        raise ArtifactError(f"{what} has 2 or 3 axes, not {samples.ndim}")
    if 0 in samples.shape:
        raise ArtifactError(f"{what} of shape {samples.shape} holds nothing")
    channels = samples.shape[2] if samples.ndim == 3 else 1
    return samples, {"channels": channels, "sample": name}


def _same(kinds: list[Any], what: str) -> None:
    for n, kind in enumerate(kinds):
        if kind != kinds[0]:
            raise ArtifactError(f"its {what} aren't all alike: {n} is {kind}, not {kinds[0]}")


def _points(points: Iterable[Any]) -> list[list[float]]:
    return [[float(x), float(y)] for x, y in points]


def _number(given: float | None) -> float | None:
    return None if given is None else float(given)


def _plain(cell: Any) -> Any:
    """A cell, as JSON has it: NumPy's numbers as Python's, and NaN as no value."""
    if isinstance(cell, np.generic):
        cell = cell.item()
    if isinstance(cell, float) and math.isnan(cell):
        return None
    if cell is None or isinstance(cell, str | int | float | bool):
        return cell
    raise ArtifactError(f"a cell can't be {cell!r}: it is a number, text, true, false or None")
