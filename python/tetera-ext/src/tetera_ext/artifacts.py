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

    def make(self, artifact: dict[str, Any], parts: list[np.ndarray]) -> str:
        id = self._ask("artifact", request={"call": "begin", "artifact": artifact})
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
                self._ask("artifact", request={"call": "drop", "id": id})
            raise


class _Collector:
    """What stands for the host in a test."""

    def __init__(self) -> None:
        self.made: list[Collected] = []

    def make(self, artifact: dict[str, Any], parts: list[np.ndarray]) -> str:
        id = f"artifact-{len(self.made)}"
        kept = [samples.copy() for samples in parts]
        self.made.append(
            Collected(
                id,
                artifact["name"],
                artifact["contents"],
                kept,
                artifact["summary"],
                artifact.get("frame"),
                artifact.get("dataset"),
            )
        )
        return id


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
    """A volume: grey planes of one size and type, from the lowest z."""
    made = [_image(plane, f"plane {n}") for n, plane in enumerate(planes)]
    if not made:
        raise ArtifactError("a volume without a plane")
    kinds = [(samples.shape, kind) for samples, kind in made]
    _same(kinds, "planes")
    if made[0][1]["channels"] != 1:
        raise ArtifactError("a volume's planes are grey")
    height, width = made[0][0].shape
    contents = {
        "kind": "volume",
        "width": width,
        "height": height,
        "planes": len(made),
        "sample": made[0][1]["sample"],
        "pixel_size_um": _number(pixel_size_um),
        "z_step_um": _number(z_step_um),
    }
    return _make(name, contents, summary, frame, dataset, [samples for samples, _ in made])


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
    parts: list[np.ndarray],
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
