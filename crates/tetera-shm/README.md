# tetera-shm

Shared memory between the server and its Python workers ([ADR-0028](../../docs/adr/0028-the-python-extension-runtime.md)). A `Segment` holds a frame's samples where both map them, so a frame isn't sent.

```rust
let mut segment = tetera_shm::Segment::create(width * height * 2)?;
segment.write(0, &samples)?;          // `u8`, `u16` or `f32`
send(segment.name());                 // the worker maps it by its name
segment.read(0, &mut samples)?;
```

- **The host makes and owns each one,** named `tetera-<pid>-<n>`, for its own user alone. Its memory is taken when it is made, so a machine without enough refuses then.
- **Its name goes when it drops.** A worker that still maps it keeps its memory until it lets go.
- **Samples are copied in and out,** never lent: another process maps the same bytes. A copy past the end is refused, and copies nothing.
- **Python maps it** with `tetera_ext.shm.array` ([the SDK](../../python/tetera-ext/README.md)): an input read-only, an output to write.

## How to try it

```bash
cargo run --release -p tetera-shm --example segment
```

It needs uv. A 20 MP frame is written to a segment. A Python script maps it, read-only, and inverts it into another, which is read back and checked. It prints how long each step takes. `-- --smoke` takes a small frame, and runs Python only with `TETERA_PYTHON=1`.

```bash
TETERA_PYTHON=1 cargo test -p tetera-shm
```

Without the switch, the tests that run Python are skipped, and say so.
