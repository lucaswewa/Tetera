"""The messages: how they go over the socket, what is refused, questions and their answers.
The host here is the test, at the other end of the socket."""

import json
import os
import socket
import struct
import subprocess
import sys
import threading

import pytest

from tetera_ext import protocol
from tetera_ext.protocol import Channel, Closed, HostError, ProtocolError


class Host:
    """The other end of the socket."""

    def __init__(self, end: socket.socket) -> None:
        self.end = end

    def send(self, **message) -> None:
        self.raw(json.dumps(message).encode())

    def raw(self, data: bytes) -> None:
        self.end.sendall(struct.pack("<I", len(data)) + data)

    def said(self) -> list[dict]:
        """Every message so far."""
        self.end.setblocking(False)
        data = b""
        try:
            while more := self.end.recv(1 << 16):
                data += more
        except BlockingIOError:
            pass
        self.end.settimeout(60)
        messages = []
        while data:
            (length,) = struct.unpack("<I", data[:4])
            messages.append(json.loads(data[4 : 4 + length]))
            data = data[4 + length :]
        return messages


@pytest.fixture
def ends():
    """A worker's channel, and its host."""
    ours, theirs = socket.socketpair()
    for end in (ours, theirs):
        # So that a test that goes wrong fails, and doesn't hang.
        end.settimeout(60)
    with ours, theirs:
        yield Channel(ours), Host(theirs)


def test_a_message_goes_as_its_length_and_its_json(ends):
    channel, host = ends
    channel.send(3, "done", value=[1, "µ"])
    host.end.settimeout(60)
    data = host.end.recv(1 << 16)
    assert struct.unpack("<I", data[:4]) == (len(data) - 4,)
    assert json.loads(data[4:]) == {"id": 3, "type": "done", "value": [1, "µ"]}
    # One that comes a byte at a time is read whole, and no further.
    for byte in struct.pack("<I", 22) + b'{"id":4,"type":"ping"}':
        host.end.sendall(bytes([byte]))
    host.send(id=5, type="describe")
    assert channel.receive() == {"id": 4, "type": "ping"}
    assert channel.receive() == {"id": 5, "type": "describe"}


def test_a_number_json_hasnt_isnt_sent(ends):
    channel, host = ends
    with pytest.raises(ValueError):
        channel.send(1, "done", value=float("nan"))
    assert host.said() == []


def test_a_message_too_long_is_refused_on_both_sides(ends, monkeypatch):
    channel, host = ends
    longest = len(json.dumps({"id": 1, "type": "ping", "x": "1234"}))
    monkeypatch.setattr(protocol, "MAX_MESSAGE", longest)
    channel.send(1, "ping", x="1234")
    host.send(id=1, type="ping", x="1234")
    assert channel.receive()["x"] == "1234"
    why = f"of {longest + 1} bytes is longer than {longest}"
    with pytest.raises(ValueError, match=why):
        channel.send(1, "ping", x="12345")
    # Told of one, it doesn't wait for it.
    host.end.sendall(struct.pack("<I", longest + 1))
    with pytest.raises(ProtocolError, match=why):
        channel.receive()


def test_the_two_sides_agree():
    assert (protocol.PROTOCOL, protocol.MAX_MESSAGE) == (1, 16 * 1024 * 1024)


@pytest.mark.parametrize("cut", [1, 4, 10])
def test_a_message_cut_short_is_refused(ends, cut):
    channel, host = ends
    host.end.sendall((struct.pack("<I", 22) + b'{"id":4,"type":"ping"}')[:cut])
    host.end.close()
    with pytest.raises(ProtocolError, match="cut short"):
        channel.receive()


def test_a_channel_closed_between_messages_is_closed(ends):
    channel, host = ends
    host.end.close()
    with pytest.raises(Closed):
        channel.receive()


@pytest.mark.parametrize(
    "data",
    [
        b"",
        b"{",
        b"\xff\xfe",
        b"[]",
        b"{}",
        b'{"id":1}',
        b'{"type":"ping"}',
        b'{"id":"1","type":"ping"}',
        b'{"id":true,"type":"ping"}',
        b'{"id":1,"type":2}',
    ],
)
def test_what_isnt_a_message_is_refused(ends, data):
    channel, host = ends
    host.raw(data)
    with pytest.raises(ProtocolError, match="isn't"):
        channel.receive()


def test_the_first_message_says_what_the_worker_is(ends):
    channel, host = ends
    host.send(id=1, type="done")
    channel.hello()
    (hello,) = host.said()
    assert hello["type"] == "hello" and hello["protocol"] == 1
    assert hello["sdk"] == "0.1.0" and hello["python"].startswith("3.12")


def test_a_question_is_answered_after_the_hosts_pings(ends):
    channel, host = ends
    host.send(id=8, type="ping")
    host.send(id=1, type="done", value="one")
    host.send(id=2, type="done", value="two")
    assert channel.ask("output", index=0) == "one"
    assert channel.ask("output", index=1) == "two"
    assert host.said() == [
        {"id": 1, "type": "output", "index": 0},
        {"id": 8, "type": "done", "value": None},
        {"id": 2, "type": "output", "index": 1},
    ]


def test_the_hosts_error_is_raised(ends):
    channel, host = ends
    host.send(id=1, type="error", message="no room")
    with pytest.raises(HostError, match="no room"):
        channel.ask("output")


@pytest.mark.parametrize(
    "message",
    [
        {"id": 2, "type": "done"},
        {"id": 2, "type": "error", "message": "x"},
        {"id": 2, "type": "cancelled"},
        {"id": 1, "type": "run"},
    ],
)
def test_anything_but_the_answer_is_refused(ends, message):
    channel, host = ends
    host.send(**message)
    with pytest.raises(ProtocolError, match="when question 1 was asked"):
        channel.ask("output")


def test_questions_are_served_until_the_host_closes(ends):
    channel, host = ends

    def fail(message):
        raise KeyError("gone")

    host.send(id=1, type="ping")
    host.send(id=2, type="run", node="a")
    host.send(id=3, type="fail")
    host.send(id=4, type="dance")
    host.send(id=5, type="run", node="b")
    host.end.shutdown(socket.SHUT_WR)
    channel.serve({"run": lambda message: message["node"], "fail": fail})
    one, two, three, four, five = host.said()
    assert one == {"id": 1, "type": "done", "value": None}
    assert two == {"id": 2, "type": "done", "value": "a"}
    assert (three["id"], three["type"]) == (3, "error")
    assert three["message"] == "KeyError: 'gone'"
    assert "in fail" in three["trace"]
    assert four == {"id": 4, "type": "error", "message": "it answers no `dance`"}
    assert five == {"id": 5, "type": "done", "value": "b"}


def test_an_answer_that_cant_be_sent_is_an_error_and_the_next_is_served(ends):
    channel, host = ends
    host.send(id=1, type="run")
    host.send(id=2, type="ping")
    host.end.shutdown(socket.SHUT_WR)
    channel.serve({"run": lambda message: object()})
    error, pong = host.said()
    assert error["type"] == "error" and "not JSON serializable" in error["message"]
    assert pong["type"] == "done"


def test_cancelled_goes_both_ways_and_the_next_is_served(ends):
    channel, host = ends

    def work(message):
        return channel.ask("instrument", request=message["request"])

    host.send(id=1, type="work", request="move")
    # The answer to its question, and the next of the host's.
    host.send(id=1, type="cancelled")
    host.send(id=2, type="ping")
    host.end.shutdown(socket.SHUT_WR)
    channel.serve({"work": work})
    assert host.said() == [
        {"id": 1, "type": "instrument", "request": "move"},
        {"id": 1, "type": "cancelled"},
        {"id": 2, "type": "done", "value": None},
    ]


def answers(host, count):
    """The next `count` messages, waited for."""
    channel = Channel(host.end)
    return [channel.receive() for _ in range(count)]


def test_a_channel_that_listens_answers_pings_whatever_its_owner_does(ends):
    channel, host = ends
    channel.listen()
    host.send(id=7, type="ping")
    assert answers(host, 1) == [{"id": 7, "type": "done", "value": None}]
    # What else comes is kept for a question, and for the questions served.
    host.send(id=1, type="done", value="one")
    host.send(id=8, type="ping")
    assert answers(host, 1) == [{"id": 8, "type": "done", "value": None}]
    assert channel.ask("instrument") == "one"
    host.send(id=2, type="run")
    host.end.shutdown(socket.SHUT_WR)
    channel.serve({"run": lambda message: "ran"})
    assert answers(host, 2) == [
        {"id": 1, "type": "instrument"},
        {"id": 2, "type": "done", "value": "ran"},
    ]


def test_a_channel_that_listens_says_why_it_broke_to_each_question(ends):
    channel, host = ends
    channel.listen()
    host.raw(b"{")
    said = []

    def asks():
        for _ in range(2):
            try:
                channel.ask("instrument")
            except ProtocolError as e:
                said.append(str(e).split(":")[0])

    # A question that nothing answers would be waited for, for good.
    thread = threading.Thread(target=asks, daemon=True)
    thread.start()
    thread.join(60)
    assert said == ["what came isn't JSON"] * 2


def test_two_threads_messages_dont_mix(ends):
    channel, host = ends
    # Too long to be sent in one piece.
    text = "x" * 400_000

    def sends(n):
        for _ in range(20):
            channel.send(n, "done", value=text)

    threads = [threading.Thread(target=sends, args=(n,)) for n in (1, 2)]
    for thread in threads:
        thread.start()
    assert {m["value"] == text for m in answers(host, 40)} == {True}
    for thread in threads:
        thread.join()


@pytest.mark.parametrize("error", [Closed, ProtocolError, BrokenPipeError])
def test_a_channel_that_breaks_ends_the_worker(ends, error):
    channel, host = ends

    def run(message):
        raise error

    host.send(id=1, type="run")
    with pytest.raises(error):
        channel.serve({"run": run})
    assert host.said() == []


def test_the_channel_is_descriptor_3_and_isnt_handed_on():
    ours, theirs = socket.socketpair()
    number = theirs.fileno()
    code = (
        "import os, subprocess, sys\n"
        # As the host does before it starts a worker.
        f"os.dup2({number}, 3)\n"
        "from tetera_ext.protocol import Channel\n"
        "channel = Channel.to_host()\n"
        "print('a stray print')\n"
        "handed = subprocess.run([sys.executable, '-c',\n"
        "    'import os; os.fstat(3)'], close_fds=False, stderr=subprocess.DEVNULL)\n"
        "channel.send(1, 'done', value=handed.returncode != 0)\n"
    )
    with ours, theirs:
        env = {**os.environ, "PYTHONPATH": os.pathsep.join(sys.path)}
        done = subprocess.run(
            [sys.executable, "-c", code],
            pass_fds=[number],
            env=env,
            capture_output=True,
            timeout=60,
        )
        assert done.stdout == b"a stray print\n", done.stderr
        assert Host(ours).said() == [{"id": 1, "type": "done", "value": True}]
