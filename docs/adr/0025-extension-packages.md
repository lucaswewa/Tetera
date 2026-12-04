# ADR-0025: Extension packages

- Status: Accepted
- Date: 2026-12-01
- Phase: P2.01a (P2.01b adds the lifecycle)

## Context

- **Extensions are written by others** and installed by Tetera's user, over HTTP from a browser (plan §6.12, D16). They hold a Rust library, or a Python module and its environment, and they add nodes, workflows and panels.
- **They are trusted code** (Q34), unsigned in v1. But a package is still a file from somewhere else, unpacked into the data root by a service that runs as the user. A malformed or hostile archive must not write outside its folder, fill the disk or replace another file.
- **The extension API changes over M2** (Q56), and Tetera's version isn't the API's: a package must say which API it was built for, and be refused clearly by a Tetera that doesn't offer it.
- **Tetera runs only on Linux in WSL2, on x86-64** (ADR-0003). A Rust library built for another platform would fail only when it is loaded, and with a loader's message.
- **OScope's documents** describe packages as zips with a manifest, read against an API range (its ADR-0018, read for the idea under ADR-0002).

## Decision

1. **A package is a zip, `.tetx`,** with `manifest.toml` at its root. It is read through the `zip` crate, stored and deflated entries only (Q57).
2. **The manifest** holds:
   - `id`: reverse DNS, lower case, at most 100 characters;
   - `name`, `publisher`, `version` (semver 2.0), `license` (an SPDX expression, shown, not checked) and `description`;
   - `extension-api`: a semver range of the extension API, versioned apart from Tetera, 1.0.0 from M2;
   - `kind`: `rust` with a `[rust]` table naming its `library`, or `python` with a `[python]` table naming `requires-python` and `entry`, and `pyproject.toml` and `uv.lock` at the root;
   - `[provides]`: `nodes`, `workflows` and `panels`, as dotted names, each given once, and at least one in all;
   - `permissions`: `gpu` and `instrument`, lent by the host only to an extension that names them (Q60).

   Unknown fields are refused, so a typo is caught.
3. **The manifest is read in two steps.** First comes its `extension-api` alone, against this Tetera's. A manifest written for a newer API may have fields this one lacks, and is refused by its range, naming both versions. Then come the rest of its fields.
4. **Reading a package writes nothing.** The guards run in this order, and the first to fail refuses the package, naming itself and the reason:
   - **the zip**, from its first byte, with nothing before it;
   - **the directory**, before any data:
     - at most 10,000 entries and 4 GiB unpacked, by what the entries say;
     - names that are relative, `/`-separated and UTF-8, with no `..`, `.` or empty parts, no backslashes and no control characters;
     - no two names the same, or differing only in case, and no file where another entry needs a folder;
     - files and folders only, no links;
     - nothing encrypted, and only stored or deflated entries;
   - **the manifest:** sound and compatible, and every path it needs is a file in the package;
   - **the data:** every entry is unpacked, to nowhere, through a limit of one byte past its size, and must give exactly that size, with its checksum right;
   - **the platform:** a Rust library's ELF header says a 64-bit, little-endian shared object for x86-64.

   Installing (P2.01b) reads a package first, so a hostile package is refused before a byte of it is written.
5. **A package's identity is the SHA-256 of its bytes,** through `tetera-core`'s digest. The same package is the same however it arrives.
6. **The writer** deflates each file and dates it 1980-01-01, so the same files make the same package, byte for byte.

## Consequences

- **Gains:**
  - a hostile package is refused before anything is written, with a reason its author can act on;
  - a package for a newer API, or for another platform, is refused when installed, not when loaded;
  - a package's identity doesn't depend on its file name or where it came from.
- **Costs:**
  - every entry is unpacked twice: once to check it here, once to install it;
  - a new crate in the lock file: `zip` (MIT), with `flate2` and `zlib-rs` behind it, pure Rust.
- **To watch:**
  - the guards trust `zip` to read the central directory. The tests' hostile packages are written byte by byte, so they don't depend on its writer.
  - `zip` stops an overrun itself, saying so in words the reader matches to name the right guard; the reader's own limit holds whatever `zip` does.

## Alternatives considered

- **A reader of our own:** it would need an inflater too, and Q57 chose the crate.
- **Checking only the central directory:** a bomb says less than it unpacks, and a corrupt entry fails only when it is read. Both are caught only by unpacking.
- **A platform field in the manifest:** a field can be wrong, while the library's ELF header is what the loader will read.
- **Reading the whole manifest at once:** a newer manifest's new fields would be refused as unknown, and its author would never be told that the API was the reason.

## Amendment: P3.02a, the extension API 1.1

1. **The extension API is 1.1.0.** It adds reading saved datasets, and an artifact that names its dataset. Both are JSON messages sent through ABI 1's own functions, so ABI 1 doesn't change.
2. **An extension that uses them asks for `^1.1`** in its manifest. A Tetera of 1.0 refuses it at install, and says which version it needs and which it has. This is better than failing halfway through a run.
3. **An extension that asks for `^1` still works,** as 1.1 only adds to 1.0.

## Amendment: P3.02b, what 1.1 covers

1. **1.1 is M3's version.** M3's later additions go into it too, while M3 lasts: P3.02b adds a recipe to `read_frame`, and the geometry to `state` and `dataset_info`. Each is a new field that may be left out, so an extension built for 1.0 still works.
2. **Why not 1.2:** no Tetera of 1.1 without these fields was ever released. Each new minor version would make authors check which one they need, for no gain.
3. **After M3,** a new call or field raises the minor version again.
