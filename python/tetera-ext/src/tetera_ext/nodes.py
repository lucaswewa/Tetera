"""Nodes, as functions (P2.04c, ADR-0028).

    from tetera_ext import Image, node

    @node("example.threshold", "Keeps the samples above a level.")
    def threshold(image: Image(channels=1, sample="u8"), *, level: int = 128) -> Image(like="image"):
        return np.where(image > level, image, 0).astype("uint8")

- **Its inputs** are the function's positional parameters. Each one's type hint says what it
  takes: an `Image`, a `Raw` frame, a `float` (a number) or a `dict` (named numbers).
- **Its parameters** are the keyword-only ones, after `*` ([`tetera_ext.schema`]).
- **Its outputs** are its return hint: one of the same, or a `dict` of them by their names, for a
  function that returns a tuple of them in that order.
"""

import inspect
import math
import re
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

from . import schema
from .schema import Parameter
from .values import Raw

_SAMPLES = ("u8", "u16", "f32")
_WORD = re.compile(r"[a-z0-9_]+")


@dataclass(frozen=True)
class Image:
    """An image: its channels, 1, 3 or 4, and its samples, `u8`, `u16` or `f32`. What is left
    out is any, on an input. On an output it is the same as input `like`'s."""

    channels: int | None = None
    sample: str | None = None
    like: str | None = None
    summary: str = ""

    def __post_init__(self) -> None:
        if self.channels not in (None, 1, 3, 4):
            raise ValueError(f"an image has 1, 3 or 4 channels, not {self.channels!r}")
        if self.sample not in (None, *_SAMPLES):
            these = ", ".join(_SAMPLES)
            raise ValueError(f"an image's samples are {these}, not {self.sample!r}")


def _port(name: str, hint: Any) -> dict[str, Any]:
    """The port `name`, as the pipeline describes it."""
    if hint is Image:
        hint = Image()
    if isinstance(hint, Image):
        kind: dict[str, Any] = {"kind": "image"}
        if hint.channels is not None:
            kind["channels"] = hint.channels
        if hint.sample is not None:
            kind["sample"] = hint.sample
        port = {"name": name, "type": kind, "summary": hint.summary or "An image."}
        if hint.like is not None:
            port["follows"] = hint.like
        return port
    for type, kind, summary in (
        (Raw, "raw", "A raw frame."),
        (float, "scalar", "A number."),
        (dict, "table", "Named numbers."),
    ):
        if hint is type:
            return {"name": name, "type": {"kind": kind}, "summary": summary}
    raise TypeError(f"`{name}` can't be {hint!r}: it is an Image, Raw, float or dict")


@dataclass(frozen=True)
class Node:
    """A function, as a node."""

    id: str
    summary: str
    version: int
    function: Callable[..., Any]
    inputs: list[dict[str, Any]]
    outputs: list[dict[str, Any]]
    parameters: list[Parameter] = field(default_factory=list)
    timeout_s: float | None = None
    """How long a run may take, if it has a limit of its own."""

    @classmethod
    def of(
        cls,
        id: str,
        summary: str,
        version: int,
        function: Callable[..., Any],
        timeout_s: float | None = None,
    ) -> "Node":
        """The node `id`, from the function's signature."""
        if timeout_s is not None and not (math.isfinite(timeout_s) and timeout_s > 0):
            raise TypeError(f"its limit is a time in seconds above 0, not {timeout_s!r}")
        signature = inspect.signature(function, eval_str=True)
        inputs, parameters = [], []
        for p in signature.parameters.values():
            if p.annotation is p.empty:
                raise TypeError(f"`{p.name}` has no type hint")
            if p.kind is p.KEYWORD_ONLY:
                default = schema.REQUIRED if p.default is p.empty else p.default
                parameters.append(Parameter.of(p.name, p.annotation, default))
            elif p.kind in (p.VAR_POSITIONAL, p.VAR_KEYWORD):
                raise TypeError(f"`{p}` takes any number of them: a node's are named")
            elif p.default is not p.empty:
                raise TypeError(f"input `{p.name}` has a default: put parameters after `*`")
            else:
                port = _port(p.name, p.annotation)
                if "follows" in port:
                    raise TypeError(f"input `{p.name}` is like another: only an output is")
                inputs.append(port)
        made = signature.return_annotation
        if made is signature.empty or made is None:
            raise TypeError("it has no hint of what it returns")
        if isinstance(made, dict):
            outputs = [_port(name, hint) for name, hint in made.items()]
        else:
            # One output: called `raw`, `image`, `number` or `table`.
            name = {"scalar": "number"}.get(k := _port("", made)["type"]["kind"], k)
            outputs = [_port(name, made)]
        if not outputs:
            raise TypeError("it returns nothing")
        names = [p["name"] for p in inputs]
        for port in outputs:
            if "follows" in port and port["follows"] not in names:
                raise TypeError(f"output `{port['name']}` is like `{port['follows']}`, no input")
        for port in inputs + outputs:
            if _WORD.fullmatch(port["name"]) is None:
                raise TypeError(f"`{port['name']}` isn't a lower-case word")
        return cls(id, summary, version, function, inputs, outputs, parameters, timeout_s)

    def describe(self) -> dict[str, Any]:
        """What the host is told of it."""
        told = {
            "id": self.id,
            "version": self.version,
            "summary": self.summary,
            "inputs": self.inputs,
            "outputs": self.outputs,
            "parameters": schema.schema(self.parameters),
            "backends": {"cpu": True, "cuda": False},
            "fusable": False,
            "stateful": False,
        }
        if self.timeout_s is not None:
            told["timeout_s"] = self.timeout_s
        return told

    def run(self, inputs: list[Any], given: Any) -> list[Any]:
        """Its outputs, from its inputs and the parameters given."""
        if len(inputs) != len(self.inputs):
            raise TypeError(f"`{self.id}` takes {len(self.inputs)} inputs, not {len(inputs)}")
        parameters = schema.check(self.parameters, given)
        made = self.function(*inputs, **parameters)
        outputs = list(made) if len(self.outputs) > 1 and isinstance(made, tuple) else [made]
        if len(outputs) != len(self.outputs):
            raise TypeError(
                f"`{self.id}` returns {len(self.outputs)} outputs, not {len(outputs)}"
            )
        return outputs


# Every node declared, by its ID.
_NODES: dict[str, Node] = {}


def node(
    id: str, summary: str, *, version: int = 1, timeout_s: float | None = None
) -> Callable[[Any], Any]:
    """Declares a function as node `id`. A run that takes longer than `timeout_s`, or than the
    server's limit if there is none, is stopped. The function itself isn't changed, so it can be
    called and tested as any other."""

    def declare(function: Callable[..., Any]) -> Callable[..., Any]:
        if id in _NODES:
            raise ValueError(f"node `{id}` is declared twice")
        try:
            _NODES[id] = Node.of(id, summary, version, function, timeout_s)
        except TypeError as e:
            raise TypeError(f"node `{id}`: {e}") from e
        return function

    return declare


def declared() -> dict[str, Node]:
    """Every node declared so far, by its ID."""
    return dict(_NODES)
