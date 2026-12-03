"""Workflows, as functions (P2.06b, ADR-0029).

    from tetera_ext import Instrument, workflow

    @workflow("example.stack", "Takes frames at some heights.")
    def stack(instrument: Instrument, *, frames: int = 5, step_um: float = 2.0) -> dict:
        ...
        return {"frames": frames}

- **Its first parameter** is the instrument, which it drives ([`tetera_ext.instrument`]).
- **Its parameters** are the keyword-only ones, after `*`, as a node's ([`tetera_ext.schema`]).
  They are checked before a run is queued.
- **What it returns** is its run's result: anything JSON can hold.
"""

import inspect
from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

from . import schema
from .instrument import Instrument
from .schema import Parameter


@dataclass(frozen=True)
class Workflow:
    """A function, as a workflow."""

    id: str
    summary: str
    function: Callable[..., Any]
    parameters: list[Parameter] = field(default_factory=list)

    @classmethod
    def of(cls, id: str, summary: str, function: Callable[..., Any]) -> "Workflow":
        """The workflow `id`, from the function's signature."""
        signature = inspect.signature(function, eval_str=True)
        first, *rest = [*signature.parameters.values()] or [None]
        if first is None or first.kind not in (
            first.POSITIONAL_ONLY,
            first.POSITIONAL_OR_KEYWORD,
        ):
            raise TypeError("its first parameter isn't the instrument")
        if first.annotation not in (first.empty, Instrument):
            raise TypeError(f"`{first.name}`, the instrument, can't be {first.annotation!r}")
        parameters = []
        for p in rest:
            if p.kind in (p.VAR_POSITIONAL, p.VAR_KEYWORD):
                raise TypeError(f"`{p}` takes any number of them: a workflow's are named")
            if p.kind is not p.KEYWORD_ONLY:
                raise TypeError(f"`{p.name}` comes before `*`: put parameters after it")
            parameters.append(Parameter.of_function(p))
        return cls(id, summary, function, parameters)

    def describe(self) -> dict[str, Any]:
        """What the host is told of it."""
        return {
            "id": self.id,
            "summary": self.summary,
            "parameters": schema.schema(self.parameters),
        }

    def check(self, given: Any) -> None:
        """Whether it can run with the parameters given: or why not."""
        schema.check(self.parameters, given)

    def run(self, instrument: Instrument, given: Any) -> Any:
        """Runs it on `instrument` with the parameters given: its result."""
        return self.function(instrument, **schema.check(self.parameters, given))


# Every workflow declared, by its ID.
_WORKFLOWS: dict[str, Workflow] = {}


def workflow(id: str, summary: str) -> Callable[[Any], Any]:
    """Declares a function as workflow `id`. The function itself isn't changed, so it can be
    called and tested as any other, with an instrument of the test's own."""

    def declare(function: Callable[..., Any]) -> Callable[..., Any]:
        if id in _WORKFLOWS:
            raise ValueError(f"workflow `{id}` is declared twice")
        try:
            _WORKFLOWS[id] = Workflow.of(id, summary, function)
        except TypeError as e:
            raise TypeError(f"workflow `{id}`: {e}") from e
        return function

    return declare


def declared() -> dict[str, Workflow]:
    """Every workflow declared so far, by its ID."""
    return dict(_WORKFLOWS)
