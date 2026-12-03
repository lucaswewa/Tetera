"""Functions as nodes: what the host is told of one, what is refused, and how it is run."""

import os
import socket
import subprocess
import sys
from typing import Annotated

import numpy as np
import pytest

from tetera_ext import Between, Image, Raw, node, nodes, protocol, worker
from tetera_ext.nodes import Node


@pytest.fixture(autouse=True)
def none_declared(monkeypatch):
    """Each test declares its own."""
    monkeypatch.setattr(nodes, "_NODES", {})


def described(function):
    return Node.of("a.b", "Does it.", 1, function).describe()


def image(name, **more):
    return {"name": name, "type": {"kind": "image", **more}, "summary": "An image."}


def test_a_function_describes_itself():
    @node("example.threshold", "Keeps the samples above a level.", version=3)
    def threshold(
        picture: Image(channels=1, sample="u8"), *, level: Annotated[int, Between(0, 255)] = 9
    ) -> Image(like="picture"):
        return picture

    assert list(nodes.declared()) == ["example.threshold"]
    assert nodes.declared()["example.threshold"].describe() == {
        "id": "example.threshold",
        "version": 3,
        "summary": "Keeps the samples above a level.",
        "inputs": [image("picture", channels=1, sample="u8")],
        "outputs": [image("image") | {"follows": "picture"}],
        "parameters": {
            "type": "object",
            "properties": {
                "level": {"type": "integer", "minimum": 0, "maximum": 255, "default": 9}
            },
            "required": [],
            "additionalProperties": False,
        },
        "backends": {"cpu": True, "cuda": False},
        "fusable": False,
        "stateful": False,
    }
    # The function is as it was, so that its author can test it.
    assert threshold("x") == "x"


def test_each_kind_of_port():
    def f(a: Image, b: Raw, c: float, d: dict, e: Image(summary="The dark.")) -> float: ...

    inputs = described(f)["inputs"]
    assert [p["type"]["kind"] for p in inputs] == ["image", "raw", "scalar", "table", "image"]
    assert [p["name"] for p in inputs] == list("abcde")
    assert inputs[0] == image("a")
    assert inputs[4]["summary"] == "The dark."
    assert all(p["summary"] for p in inputs)


def test_one_output_has_its_kinds_name_and_several_have_their_own():
    def to_image() -> Image: ...
    def to_raw() -> Raw: ...
    def to_number() -> float: ...
    def to_table() -> dict: ...
    def to_two() -> {"mask": Image(sample="u8"), "count": float}: ...

    names = [
        [p["name"] for p in described(f)["outputs"]]
        for f in (to_image, to_raw, to_number, to_table, to_two)
    ]
    assert names == [["image"], ["raw"], ["number"], ["table"], ["mask", "count"]]
    assert described(to_two)["outputs"][0] == image("mask", sample="u8")


def no_hint(a) -> float: ...
def no_output(a: Image): ...
def none_output(a: Image) -> None: ...
def empty_output(a: Image) -> {}: ...
def any_number(*a: Image) -> float: ...
def any_named(**a: int) -> float: ...
def input_default(a: Image = None) -> float: ...
def input_like(a: Image, b: Image(like="a")) -> float: ...
def like_nothing(a: Image) -> Image(like="b"): ...
def odd_input(a: int) -> float: ...
def odd_output(a: Image) -> list: ...
def capital(A: Image) -> float: ...
def capital_later(aB: Image) -> float: ...
def capital_output(a: Image) -> {"Out": float}: ...
def odd_parameter(a: Image, *, p: list) -> float: ...
def no_parameter_hint(a: Image, *, p=1) -> float: ...


@pytest.mark.parametrize(
    ("function", "why"),
    [
        (no_hint, "`a` has no type hint"),
        (no_output, "no hint of what it returns"),
        (none_output, "no hint of what it returns"),
        (empty_output, "it returns nothing"),
        (any_number, "takes any number of them"),
        (any_named, "takes any number of them"),
        (input_default, "input `a` has a default"),
        (input_like, "input `b` is like another"),
        (like_nothing, "output `image` is like `b`, no input"),
        (odd_input, "`a` can't be <class 'int'>"),
        (odd_output, "can't be <class 'list'>"),
        (capital, "`A` isn't a lower-case word"),
        (capital_later, "`aB` isn't a lower-case word"),
        (capital_output, "`Out` isn't a lower-case word"),
        (odd_parameter, "parameter `p` can't be of type"),
        (no_parameter_hint, "`p` has no type hint"),
    ],
)
def test_a_function_that_cant_be_a_node_is_refused_naming_it(function, why):
    with pytest.raises(TypeError) as caught:
        node("a.b", "Does it.")(function)
    assert str(caught.value).startswith("node `a.b`: ") and why in str(caught.value)
    assert nodes.declared() == {}


def test_hints_written_as_text_are_read():
    # As `from __future__ import annotations` makes every hint.
    def f(a: "Image(channels=3)", *, level: "int" = 1) -> "float": ...

    told = described(f)
    assert told["inputs"] == [image("a", channels=3)]
    assert told["parameters"]["properties"]["level"]["type"] == "integer"


def test_an_image_is_one_the_pipeline_has():
    for channels in (None, 1, 3, 4):
        Image(channels=channels)
    with pytest.raises(ValueError, match="1, 3 or 4 channels, not 2"):
        Image(channels=2)
    with pytest.raises(ValueError, match="u8, u16, f32, not 'f64'"):
        Image(sample="f64")


def test_a_node_is_declared_once():
    def f() -> float: ...

    node("a.b", "One.")(f)
    with pytest.raises(ValueError, match="node `a.b` is declared twice"):
        node("a.b", "Another.")(f)
    assert nodes.declared()["a.b"].summary == "One."


def test_it_is_run_with_its_inputs_and_parameters():
    def f(a: float, b: float, *, times: int = 2) -> float:
        return (a - b) * times

    made = Node.of("a.b", "", 1, f)
    assert made.run([5.0, 1.0], {}) == [8.0]
    assert made.run([5.0, 1.0], {"times": 3}) == [12.0]
    with pytest.raises(TypeError, match="`a.b` takes 2 inputs, not 1"):
        made.run([5.0], {})
    with pytest.raises(ValueError, match="no parameter `time`"):
        made.run([5.0, 1.0], {"time": 3})


def test_several_outputs_are_a_tuple_of_as_many():
    def two(a: float) -> {"x": float, "y": float}:
        return (a, 2 * a) if a > 0 else a

    made = Node.of("a.b", "", 1, two)
    assert made.run([1.0], {}) == [1.0, 2.0]
    with pytest.raises(TypeError, match="`a.b` returns 2 outputs, not 1"):
        made.run([-1.0], {})

    def three(a: float) -> {"x": float, "y": float}:
        return a, a, a

    with pytest.raises(TypeError, match="returns 2 outputs, not 3"):
        Node.of("a.b", "", 1, three).run([1.0], {})

    # One output is never taken apart: a tuple is then a mistake of its own.
    def one(a: float) -> float:
        return (a,)

    assert Node.of("a.b", "", 1, one).run([1.0], {}) == [(1.0,)]


class Served:
    """A channel that keeps the answers it is given to serve with."""

    def serve(self, answers):
        self.answers = answers


def test_the_worker_describes_and_runs_the_nodes_it_found():
    @node("a.twice", "Twice.")
    def twice(a: float, *, more: float = 0) -> float:
        return 2 * a + more

    channel = Served()
    worker.serve(channel, nodes.declared(), {})
    (only,) = channel.answers["describe"]({})["nodes"]
    assert only["id"] == "a.twice"
    run = channel.answers["run"]
    message = {
        "node": "a.twice",
        "params": {},
        "inputs": [{"kind": "scalar", "value": 4.0}],
    }
    made = run(message)
    assert made["outputs"] == [{"kind": "scalar", "value": 8.0}]
    assert 0 <= made["work_ms"] < 60_000
    check = channel.answers["check"]
    assert check({"node": "a.twice", "params": {"more": 1}}) is None
    with pytest.raises(ValueError, match="no parameter `less`"):
        check({"node": "a.twice", "params": {"less": 1}})
    with pytest.raises(LookupError, match="there is no node `a.thrice`"):
        check({"node": "a.thrice", "params": {}})
    (more,) = run(message | {"params": {"more": 1}})["outputs"]
    assert more["value"] == 9.0
    with pytest.raises(LookupError, match="there is no node `a.thrice`"):
        run(message | {"node": "a.thrice"})


def test_a_node_may_have_a_limit_of_its_own():
    def f() -> float: ...

    node("a.slow", "Slow.", timeout_s=90)(f)
    assert nodes.declared()["a.slow"].describe()["timeout_s"] == 90
    assert "timeout_s" not in described(f)
    for bad in (0, -1, float("nan"), float("inf")):
        with pytest.raises(TypeError, match="its limit is a time in seconds above 0"):
            node("a.bad", "Bad.", timeout_s=bad)(f)


def test_a_worker_ends_when_its_host_does_even_in_the_middle_of_a_node(tmp_path):
    (tmp_path / "slow.py").write_text(
        "import time\nfrom tetera_ext import node\n"
        "@node('a.slow', 'Slow.')\ndef slow() -> float:\n    time.sleep(600)\n"
    )
    ours, theirs = socket.socketpair()
    code = (
        f"import os; os.dup2({theirs.fileno()}, 3)\n"
        "import sys; sys.argv = ['worker', 'slow']\n"
        "from tetera_ext import worker; worker.main()\n"
    )
    env = {**os.environ, "PYTHONPATH": os.pathsep.join(sys.path)}
    process = subprocess.Popen(
        [sys.executable, "-c", code], pass_fds=[theirs.fileno()], env=env, cwd=tmp_path
    )
    try:
        theirs.close()
        ours.settimeout(60)
        host = protocol.Channel(ours)
        hello = host.receive()
        host.send(hello["id"], "done", value=None)
        host.send(1, "run", node="a.slow", params={}, inputs=[])
        # It takes the question, and is in the node: it says nothing more.
        host.send(2, "ping")
        ours.settimeout(0.5)
        with pytest.raises(TimeoutError):
            host.receive()
        ours.close()
        assert process.wait(timeout=30) == 0
    finally:
        process.kill()
        process.wait()


def test_a_numpy_function_is_a_node_too():
    @node("a.invert", "Inverted.")
    def invert(image: Image(sample="u8")) -> Image(like="image"):
        return 255 - image

    (made,) = nodes.declared()["a.invert"].run([np.array([[0, 255]], dtype="u1")], {})
    assert made.tolist() == [[255, 0]]
