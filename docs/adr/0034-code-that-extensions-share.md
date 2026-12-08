# ADR-0034: Code that extensions share

- Status: Accepted
- Date: 2026-12-08
- Phase: P3.09b

## Context

- **The histo scan stitches** (P3.09b′): one workflow, from a slide to a stitched picture of each region of its tissue. `stitch.mosaic` (P3.02e) stitches, and its code was `ext-stitch`'s.
- **A run can't call another extension's workflow.** The SDK lends a run the instrument, not the workflows of other extensions (ADR-0029).
- **One extension's library can't link another's.** Each extension's library exports one entry, `tetera_extension`, by that name (ADR-0026). An extension that depended on `ext-stitch` would hold two. Two small crates, each exporting the same symbol, one depending on the other, didn't link: the symbol was defined twice.
- **A Cargo feature can't leave the entry out for one dependent.** One build of the workspace builds each crate once, with every feature that any member asks for. So `ext-stitch` built for `ext-histo` is the one built as an extension, entry and all.
- **Stitching is an extension's** (R10, ADR-0031): it uses only the public SDK, as a stranger's code would.

## Decision

1. **Code that more than one first-party extension uses is a library beside them,** under `extensions/rust/`, without an extension's entry. It uses only the public SDK, as the extensions do (R10).
2. **Each extension that uses it links it,** so the extension's own library stays whole: installed alone, it needs nothing else.
3. **The first is `stitching`,** from `ext-stitch` (P3.09b), its code moved as it was. `ext-stitch` is the extension alone: its manifest, and the entry for the library's workflow, `Mosaic`.
4. **A library's workflow can run within another workflow's run.** `Mosaic::run_with` checks its parameters as the host would, and says its progress through its caller, which gives it a share of its own.
5. **A library's name has no `ext-` prefix,** as it isn't an extension; nor `tetera-`, as it isn't in the layers of §6.2. It sits beside them, with the extensions.

## Consequences

- **Gains:**
  - The histo scan stitches with `stitch.mosaic`'s own code, and shares its fixes and its tests.
  - Nothing changes for the host, the SDKs or the ABI: each extension's library is as it was.
- **Costs:**
  - The code is in the library of each extension that links it: `ext-histo`'s grows by the stitch.
  - Two extensions installed side by side, each with its own copy, can hold different versions of it, if one is updated and the other isn't.
- **To watch:**
  - **A third party's extension can't link these libraries:** they are the workspace's, and aren't published.
  - **A change to a library reaches every extension that links it,** in the gates, by `cargo metadata`'s edges, and in what is packaged.

## Alternatives considered

- **A call in the SDK that runs another extension's workflow.** Each extension's code would stay its own. But it is a new call in the ABI and in both SDKs, Rust's and Python's, and a run within a run for the host: its progress, its cancel, its artifacts and its permission. That is more than the histo scan needs, and it can come later.
- **The entry behind a Cargo feature,** on by default and off for `ext-histo`'s dependency. Features are unified across a build: building the workspace, or the extensions' libraries together for the tests (P2.02a), turns it back on, and the two entries collide.
- **The entry named after its crate,** such as `tetera_extension_ext_stitch`, the loader finding it by the library's file name. That changes the ABI (ADR-0026) and every extension, for one dependency.
- **`histo.scan` in `ext-stitch`, or `stitch.mosaic`'s code copied into `ext-histo`.** The first mixes two extensions' purposes; the second keeps two copies to fix.
- **The stitch left to the example,** which would run `stitch.mosaic` on each region's dataset after the scan. P3.09b′'s goal is one workflow, from the slide to its stitched picture.
