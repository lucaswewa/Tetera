# tetera-ext

Tetera's extensions, L3 (plan §6.12, [ADR-0025](../../docs/adr/0025-extension-packages.md)): packages, written by others and installed by Tetera's user, that add nodes, workflows and panels. This crate reads and checks them now; installing them comes in P2.01b, loading them in P2.02a.

## Packages

A `.tetx` is a zip with `manifest.toml` at its root:

```toml
id = "org.example.invert"            # reverse DNS, lower case, at most 100 characters
name = "Invert"
publisher = "Example"
version = "0.1.0"                    # semver 2.0
license = "MIT"                      # an SPDX expression, shown, not checked
description = "Inverts an image's samples."
extension-api = "^1"                 # the extension API it works with; this Tetera's is 1.0.0
kind = "rust"                        # or "python"
permissions = ["gpu"]                # "gpu" and "instrument", lent only if named

[provides]                           # dotted names, each once, one at least
nodes = ["example.invert"]
workflows = []
panels = []

[rust]
library = "lib/libinvert.so"         # a Linux x86-64 shared object, in the package

# or, for kind = "python", with `pyproject.toml` and `uv.lock` at the root:
# [python]
# requires-python = ">=3.12"
# entry = "invert.node"
```

- **`Manifest::parse`** reads the range first, so that a manifest for a newer API is refused by its versions, not for a field this Tetera doesn't know. Then every field, and none unknown, so that a typo is caught.
- **`Package::read`** checks a package and writes nothing. A refusal names its guard and says why:
  - **the zip**, read from its first byte;
  - **the directory**, before any data is read:
    - at most 10,000 entries and 4 GiB unpacked;
    - names that are relative, `/`-separated and UTF-8, with no `..`, `.` or empty parts, no backslashes and no control characters;
    - no two names the same, or differing only in case, and no file where another entry needs a folder;
    - files and folders only, no links;
    - nothing encrypted, and only stored or deflated entries;
  - **the manifest:** sound, for this extension API, and every path it needs in the package;
  - **the data:** each entry unpacked, to nowhere, to exactly the bytes it says, with its checksum right;
  - **the platform:** a Rust library is an ELF shared object for x86-64.
- **The package's SHA-256** is that of its bytes, so the same package installed twice is the same.
- **`Writer`** writes a package in memory. Every file is deflated and dated 1980-01-01, so the same files make the same bytes.

## How to try it

```bash
cargo run --release -p tetera-ext --example tetx
```

It writes a package in memory, reads it back, and prints its manifest, its entries and its SHA-256. It writes the same files again and gets the same SHA-256; with the README edited, it gets another. Then it reads eleven hostile packages and prints how each is refused: a name climbing out, an absolute path, a link, an encrypted entry, a bomb of 16 MiB that says 1 KiB, a bad checksum, names differing only in case, 10,001 entries, two entries that each say 3 GiB, a newer extension API, and a library built for AArch64. `-- --smoke` runs it the same way, as it is brief.
