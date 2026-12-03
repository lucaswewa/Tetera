"""Functions as workflows: what the host is told of one, what is refused, and how it is run."""

from typing import Annotated

import pytest

from tetera_ext import Between, Cancelled, Instrument, protocol, worker, workflow, workflows
from tetera_ext.workflows import Workflow


@pytest.fixture(autouse=True)
def none_declared(monkeypatch):
    """Each test declares its own."""
    monkeypatch.setattr(workflows, "_WORKFLOWS", {})


def test_a_function_describes_itself():
    @workflow("example.stack", "Takes frames at some heights.")
    def stack(
        instrument: Instrument,
        *,
        name: str,
        frames: Annotated[int, Between(1, 100), "How many."] = 5,
    ) -> dict:
        return {"frames": frames, "on": instrument}

    assert list(workflows.declared()) == ["example.stack"]
    assert workflows.declared()["example.stack"].describe() == {
        "id": "example.stack",
        "summary": "Takes frames at some heights.",
        "parameters": {
            "type": "object",
            "properties": {
                "name": {"type": "string"},
                "frames": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 100,
                    "description": "How many.",
                    "default": 5,
                },
            },
            "required": ["name"],
            "additionalProperties": False,
        },
    }
    # The function is as it was, so that its author can test it.
    assert stack("mine", name="x") == {"frames": 5, "on": "mine"}


def no_instrument(): ...
def named_instrument(*, instrument: Instrument): ...
def any_instruments(*instruments): ...
def another(instrument: str): ...
def before(instrument, frames: int = 2): ...
def unhinted(instrument, *, frames=2): ...
def anything(instrument, **more: int): ...
def odd(instrument, *, frames: list = ()): ...


@pytest.mark.parametrize(
    ("function", "why"),
    [
        (no_instrument, "its first parameter isn't the instrument"),
        (named_instrument, "its first parameter isn't the instrument"),
        (any_instruments, "its first parameter isn't the instrument"),
        (another, "`instrument`, the instrument, can't be <class 'str'>"),
        (before, r"`frames` comes before `\*`"),
        (unhinted, "`frames` has no type hint"),
        (anything, "takes any number of them"),
        (odd, "parameter `frames` can't be of type"),
    ],
)
def test_what_cant_be_a_workflow_says_why(function, why):
    with pytest.raises(TypeError, match=f"workflow `a.b`: .*{why}"):
        workflow("a.b", "Does it.")(function)
    assert workflows.declared() == {}


def test_a_workflow_is_declared_once():
    def f(instrument, /): ...

    workflow("a.b", "One.")(f)
    with pytest.raises(ValueError, match="workflow `a.b` is declared twice"):
        workflow("a.b", "Another.")(f)
    assert workflows.declared()["a.b"].summary == "One."


def test_its_parameters_are_checked_before_a_run_and_by_one():
    ran = []

    def f(instrument, *, times: Annotated[int, Between(1, 3)] = 2):
        ran.append(times)
        return [times]

    made = Workflow.of("a.b", "", f)
    assert made.check({"times": 3}) is None
    assert ran == []
    assert (made.run(None, {}), made.run(None, {"times": 3})) == ([2], [3])
    for act in (made.check, lambda given: made.run(None, given)):
        with pytest.raises(ValueError, match="`times` is between 1 and 3, not 4"):
            act({"times": 4})
    assert ran == [2, 3]


class Served:
    """A channel that keeps the answers it is given to serve with, and answers its own
    questions."""

    listens = 0

    def serve(self, answers):
        self.answers = answers

    def listen(self):
        self.listens += 1

    def ask(self, type, request):
        return {"answer": [type, request]}


def test_the_worker_describes_checks_and_runs_the_workflows_it_found():
    @workflow("a.adds", "Adds.")
    def adds(instrument: Instrument, *, frame: int = 3):
        return instrument._ask("add", frame=frame)

    channel = Served()
    worker.serve(channel, {}, workflows.declared())
    described = channel.answers["describe"]({})
    assert described["nodes"] == []
    assert [w["id"] for w in described["workflows"]] == ["a.adds"]
    check, work = channel.answers["check_workflow"], channel.answers["work"]
    message = {"workflow": "a.adds", "params": {"frame": 4}}
    assert check(message) is None
    assert channel.listens == 0
    assert work(message) == ["instrument", {"call": "add", "frame": 4}]
    # A run answers pings meanwhile.
    assert channel.listens == 1
    for act in (check, work):
        with pytest.raises(ValueError, match="no parameter `frames`"):
            act({"workflow": "a.adds", "params": {"frames": 4}})
        with pytest.raises(LookupError, match="there is no workflow `a.subtracts`"):
            act({"workflow": "a.subtracts", "params": {}})


def test_cancelled_isnt_an_exception_and_is_the_sdks():
    assert Cancelled is protocol.Cancelled
    assert not issubclass(Cancelled, Exception)
