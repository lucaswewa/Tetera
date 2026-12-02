# tetera_ext

Tetera's Python SDK ([ADR-0028](../../docs/adr/0028-the-python-extension-runtime.md)). Its first part maps the host's shared memory as NumPy arrays:

```python
from tetera_ext import shm

frame = shm.array("tetera-1234-0", "uint16", (3648, 5472))               # an input: read-only
out = shm.array("tetera-1234-1", "uint16", (3648, 5472), writable=True)  # an output
out[:] = 4095 - frame
```

- **Nothing is copied:** an array is the segment's own memory, for as long as it, or a view of it, is held.
- **An input can't be written,** and can't be made writable: the system maps it read-only.
- **The samples** are `uint8`, `uint16` or `float32`.
- **`shm.SegmentError`** says why a segment can't be mapped: a name that isn't one, a segment that is gone, or one too small for its array.

The host makes the segments ([`tetera-shm`](../../crates/tetera-shm/README.md)).

## Messages

A worker talks to the host over file descriptor 3, so it may print what it likes:

```python
from tetera_ext import protocol, values

def run(message):
    inputs = [values.read(v) for v in message["inputs"]]
    outputs = [255 - inputs[0]]
    return {"outputs": [values.write(channel, i, v) for i, v in enumerate(outputs)]}

channel = protocol.Channel.to_host()
channel.hello()
channel.serve({"run": run})   # until the host closes the channel
```

| In a message | In Python |
|---|---|
| an image | a NumPy array, rows by columns (by channels, if 3 or 4), of `uint8`, `uint16` or `float32` |
| a raw frame | `values.Raw(sites, tile, bits)` |
| a number | a `float` |
| named numbers | a `dict` |

- **An input** shares the host's memory and is read-only. **An output** is copied into memory the host makes for it.
- **A function that raises** answers with the error and its traceback, and the next question is served.

P2.04c puts `@node` on top of this, so an extension's author won't write it.

## How to try it

```bash
cd python/tetera-ext
uv run --locked pytest
```

The environment is made from `uv.lock` the first time: NumPy, and pytest for the tests. No version is newer than the date in `pyproject.toml`'s `exclude-newer`. To move them on, set that date to two weeks ago and run `uv lock --upgrade`.

`cargo run --release -p tetera-shm --example segment`, from the repository's root, shares a frame between Rust and Python.
