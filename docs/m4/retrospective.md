# Milestone 4: the retrospective

Milestone 4, the app in the browser, from 2026-12-09 to 2026-12-15. This is what was built, how the estimates went, and what comes next.

**Checkpoints E, F and G, and the owner's demo,** are still to come. Their steps are in the manual tests: [Checkpoint E](manual-tests.md#checkpoint-e-the-instrument-controlled-from-the-app), [Checkpoint F](manual-tests.md#checkpoint-f-the-gallery-from-capture-to-deletion), [Checkpoint G](manual-tests.md#checkpoint-g-settings-logging-about-and-power) and [Milestone 4's demo](manual-tests.md#milestone-4s-demo).

## What was built

Tetera now has an app: a Vue 3 page the server itself serves, from which the instrument is driven, its datasets seen and worked on, and Tetera set up. Its [user's guide](../user-guide/README.md) has a page for each tab.

| Tab | What it does |
|---|---|
| Control | The live view, with zoom and pan, a crosshair, an ROI, a histogram, saturation, profiles and µm; the camera, the stage with its steps, jogs and keys, the objective and the light; autofocus |
| Scan | A scan planned on a map, run as a job and followed tile by tile; an extension's workflow from its schema |
| Gallery | Projects and their datasets kept current; a dataset's details; frames in deep zoom, with what lies over them; volumes in 3D and depth maps as surfaces; import and export |
| Workspace | Recipes edited and run as jobs; results with their provenance and tables; annotations and measurements; object recognition's outlines; reports from templates |
| Settings | The system, the display, the camera and the stage; calibration's wizard; the simulator; extensions, and packages uploaded |
| Logging | The server's log, read and followed |
| About | What runs: the build, the computer, the crates and packages with their licences |
| Power | Restarting the service or WSL, and rebooting or shutting down the PC |

The server grew with it: an OpenAPI document the app's client is generated from, sockets for live properties, media routes, frames developed and tiled for the viewer, uploads, recipes and templates kept, annotations, reports, settings, and the log.

| | Milestone 3 | Now |
|---|---|---|
| Phases | 30 | 75 more |
| Crates | 17 | 18 |
| Tests in Rust | 1,679 | 1,909 |
| Tests in Python | 130 | 130 |
| The app's unit tests | — | 1,777 |
| The app's end-to-end tests | — | 401: 279 specs, 6 workflows, 4 in Firefox, 96 of axe, 16 baselines |
| Examples | 64 | 66 |
| Decision records (ADRs) | 34 | 44 |

Tests in Rust are counted as their `#[test]` and `#[tokio::test]` attributes, in the whole repository at each milestone's last merge; the app's, as Vitest and Playwright count them.

## Estimates against measurements

Each phase's second estimate, made before its code, against the lines that it added. These are the 74 phases before this one.

| | Estimated | Measured | Ratio |
|---|---|---|---|
| Code | 36,965 | 48,449 | ×1.31 |
| Tests | 48,500 | 69,135 | ×1.43 |
| Examples | 240 | 405 | ×1.69 |
| Docs-as-code | 248 | 271 | ×1.09 |
| Glue | 656 | 728 | ×1.11 |
| **Total** | **86,609** | **118,988** | **×1.37** |

- **Between Milestones 2 and 3,** at ×1.30 and ×1.42. The ×1.3 that estimates are read at was short again, by tests most.
- **6 phases came in under their estimate,** 31 up to ×1.3, 22 up to ×1.6, and 15 past that.
- **14 phases measured over 2,000 lines,** though each was estimated under it; P4.10d‴, templates edited, the most, at 3,306. Two reasons explain most:
  - **tests,** at ×1.43: each page's specs ran against a server of its own, and each page's states were checked with axe, in both themes;
  - **the server's part** of a page, found as the page was built: P4.08c's uploads, P4.10a′'s and P4.10b's drawing on the viewer, P4.10c's volume in 3D, P4.11b′'s simulator.
- **The plan's 12 phases became 75,** each split before its code, and recorded as it was made.

### Phase by phase

| Phase | Title | Estimated | Measured | Ratio | Code | Tests |
|---|---|---|---|---|---|---|
| P4.01a | The app's workspace | 920 | 1,087 | ×1.18 | 276 | 373 |
| P4.01a′ | The app's licences and advisories | 640 | 1,125 | ×1.76 | 669 | 391 |
| P4.01b | The app served, and tested end to end | 1,430 | 2,025 | ×1.42 | 909 | 1,035 |
| P4.02a | Tokens, and their contrast | 1,050 | 1,414 | ×1.35 | 752 | 637 |
| P4.02a′ | Themes, icons and the gallery | 1,060 | 1,143 | ×1.08 | 557 | 561 |
| P4.02b | The fields | 1,130 | 1,170 | ×1.04 | 525 | 634 |
| P4.02b′ | Buttons, checkboxes and switches | 790 | 814 | ×1.03 | 441 | 370 |
| P4.02c | Choosers and the tooltip | 900 | 1,197 | ×1.33 | 590 | 603 |
| P4.02c′ | Dialogs and notices | 1,255 | 1,372 | ×1.09 | 642 | 727 |
| P4.03a | The typed client | 1,265 | 1,727 | ×1.37 | 619 | 1,053 |
| P4.03a′ | The media routes, and the page of Things | 1,440 | 2,304 | ×1.60 | 873 | 1,424 |
| P4.03b | The sockets, and the connection | 1,090 | 1,288 | ×1.18 | 429 | 855 |
| P4.03b′ | Live properties | 1,145 | 1,639 | ×1.43 | 613 | 1,022 |
| P4.04a | The shell | 1,470 | 1,837 | ×1.25 | 814 | 1,010 |
| P4.04b | The status, and notices | 1,030 | 1,300 | ×1.26 | 565 | 725 |
| P4.04b′ | The jobs | 1,120 | 1,500 | ×1.34 | 475 | 1,022 |
| P4.05a | The preview client | 1,375 | 1,908 | ×1.39 | 866 | 1,032 |
| P4.05a′ | WebGL2, and Start and Stop | 976 | 1,161 | ×1.19 | 269 | 882 |
| P4.05b | Zoom and pan | 1,118 | 1,395 | ×1.25 | 490 | 900 |
| P4.05b′ | The crosshair and the ROI | 1,235 | 1,845 | ×1.49 | 715 | 1,127 |
| P4.05b″ | The histogram, saturation and the profiles | 1,320 | 1,298 | ×0.98 | 544 | 752 |
| P4.06a | The camera panel | 1,110 | 1,342 | ×1.21 | 489 | 853 |
| P4.06a′ | The camera's ROI | 690 | 1,071 | ×1.55 | 210 | 861 |
| P4.06b | The stage panel | 1,490 | 1,757 | ×1.18 | 590 | 1,167 |
| P4.06b′ | Stepping and jogging, by buttons and keys | 1,130 | 1,446 | ×1.28 | 487 | 958 |
| P4.06c | The objective and the light | 1,410 | 1,811 | ×1.28 | 527 | 1,284 |
| P4.06c′ | µm in the live view | 1,035 | 884 | ×0.85 | 288 | 596 |
| P4.06c″ | Centring, the arrows by the image, and Checkpoint E | 690 | 708 | ×1.03 | 211 | 497 |
| P4.07a | The scan's form | 1,480 | 1,766 | ×1.19 | 734 | 1,032 |
| P4.07a′ | The plan's map | 1,250 | 951 | ×0.76 | 513 | 438 |
| P4.07a″ | The project, and the plan's warnings | 860 | 918 | ×1.07 | 296 | 622 |
| P4.07b | A scan run | 1,260 | 1,614 | ×1.28 | 611 | 1,003 |
| P4.07b′ | Autofocus, and its curve | 1,150 | 1,210 | ×1.05 | 545 | 665 |
| P4.07b″ | Halt ends the job | 360 | 278 | ×0.77 | 72 | 206 |
| P4.07c | A form from a schema | 1,190 | 2,118 | ×1.78 | 1,087 | 1,031 |
| P4.07c′ | The extensions' workflows and panels | 1,320 | 1,420 | ×1.08 | 572 | 822 |
| P4.08a | The datasets, kept current | 830 | 1,352 | ×1.63 | 675 | 642 |
| P4.08a′ | Projects and their datasets | 1,430 | 1,749 | ×1.22 | 786 | 963 |
| P4.08a″ | A dataset's details | 1,760 | 1,764 | ×1.00 | 887 | 877 |
| P4.08b | Frames as deep zoom | 1,710 | 1,732 | ×1.01 | 912 | 813 |
| P4.08b′ | The viewer | 1,490 | 1,925 | ×1.29 | 936 | 976 |
| P4.08b″ | Over a frame | 645 | 788 | ×1.22 | 220 | 568 |
| P4.08c | Uploads and import | 1,420 | 2,890 | ×2.04 | 1,219 | 1,429 |
| P4.08c′ | Import and export on the page, and Checkpoint F | 1,225 | 1,687 | ×1.38 | 764 | 922 |
| P4.09a | Recipes, edited as a list: the server's part and the editor's model | 1,005 | 1,347 | ×1.34 | 608 | 737 |
| P4.09a′ | The library and the editor's list | 1,515 | 2,217 | ×1.46 | 1,329 | 888 |
| P4.09a″ | A step's inputs and parameters | 890 | 837 | ×0.94 | 409 | 428 |
| P4.09a‴ | The check, placed, and saving | 1,030 | 1,178 | ×1.14 | 518 | 660 |
| P4.09b | Runs and their results | 1,370 | 1,866 | ×1.36 | 953 | 913 |
| P4.09b′ | A result's tables, and two compared | 1,210 | 1,665 | ×1.38 | 752 | 913 |
| P4.10a | Annotations and measurements: the server's part, and the shapes' model | 1,180 | 1,929 | ×1.63 | 767 | 991 |
| P4.10a′ | Drawing on the viewer | 1,340 | 2,618 | ×1.95 | 891 | 1,727 |
| P4.10a″ | Kept, and the measurements' table | 1,450 | 1,935 | ×1.33 | 705 | 1,230 |
| P4.10b | Outlines over the frame | 970 | 2,300 | ×2.37 | 772 | 1,528 |
| P4.10b′ | Recognition's table, and its summary | 1,370 | 1,744 | ×1.27 | 753 | 991 |
| P4.10c | The volume in 3D | 1,280 | 2,514 | ×1.96 | 881 | 1,611 |
| P4.10c′ | Slices, and a clipping box | 1,375 | 1,704 | ×1.24 | 639 | 1,065 |
| P4.10c″ | A depth map as a surface | 1,230 | 2,310 | ×1.88 | 869 | 1,441 |
| P4.10c‴ | A depth map's profile | 1,190 | 1,414 | ×1.19 | 658 | 756 |
| P4.10d | A report's page, and Markdown | 1,185 | 1,614 | ×1.36 | 872 | 728 |
| P4.10d′ | Pictures and charts in a report | 1,355 | 2,083 | ×1.54 | 1,042 | 1,041 |
| P4.10d″ | Templates, and the job | 1,170 | 1,305 | ×1.12 | 722 | 559 |
| P4.10d‴ | Templates edited | 1,500 | 3,306 | ×2.20 | 1,318 | 1,987 |
| P4.10d⁗ | Reports made, seen and printed | 1,380 | 1,963 | ×1.42 | 675 | 1,288 |
| P4.11a | Settings: the server's part, and the system | 1,190 | 2,250 | ×1.89 | 950 | 1,298 |
| P4.11a′ | Settings: the display, the camera and the stage | 955 | 1,364 | ×1.43 | 522 | 841 |
| P4.11b | Calibration's wizard | 1,240 | 2,286 | ×1.84 | 762 | 1,524 |
| P4.11b′ | The simulator | 870 | 1,884 | ×2.17 | 551 | 1,333 |
| P4.11b″ | Extensions, and a package uploaded | 1,230 | 1,753 | ×1.43 | 603 | 1,150 |
| P4.11c | The log, read and followed | 1,450 | 2,103 | ×1.45 | 894 | 1,208 |
| P4.11c′ | About | 940 | 1,948 | ×2.07 | 944 | 1,000 |
| P4.11d | Power, and Checkpoint G | 1,290 | 1,613 | ×1.25 | 542 | 1,071 |
| P4.12a | Workflow tests, and the keyboard's paths | 1,190 | 1,173 | ×0.99 | 126 | 1,020 |
| P4.12a′ | axe on every route and dialog, and Firefox | 565 | 1,035 | ×1.83 | 158 | 848 |

## What worked

- **Each test with a server of its own** (P4.01b): the debug server on a port the system picks, with its own data root, scratch and configuration. The specs ran side by side with no order between them, and a failure was one test's.
- **The client generated from the server's document** (P4.03a), and checked against it at each phase gate: a route that changed broke the app's types, not a page in the owner's hands.
- **The checkpoints as workflows** (P4.12a): each of E, F and G walked by pointer and again by keyboard alone, on Chromium and, for the main paths, on Firefox. They found what the specs, each checking one page, didn't: a search kept across projects, notices over the switches they were raised for.
- **axe on every page's states and in both themes,** from the first page, and in the end on every route and every dialog (P4.12a′).
- **Tokens with their contrasts tested** (P4.02a), and the baselines (P4.12b): a colour can't be changed without a test saying where it shows.
- **Questions answered as they came,** Q74 to Q94, under the owner's standing approvals, each recorded with its reason, for the owner to change.

## What didn't

- **Estimates,** at ×1.37; see above.
- **Tests that fail by chance** stopped gates again, most under the stress runs' load: WSL's clock steps (R11) made the status *Degraded* mid-test, and its notice covered a control; a notice closed as another came; two latency tests and a clock test. Each was mended where found, or offered to the owner as a task.
- **The live view slows after a capture,** found at the close: after one burst, or after a page's Start and Stop, the server takes some 20 ms more for each preview frame, and the view draws 80% of the camera's frames, until the server is started again (P4.12b's notes). Offered as a task.
- **The soak's first raster failed** in two of the close's G3 runs: the simulated camera took 13.8 s to render the frame exposed during the stage's long move to it, past the scan's 10 s. M3's code does the same on this PC today, its GPU slower than a week ago. The soak now moves the stage there first; the simulator's cost is offered as a task.
- **What the page loads first is 128 kB,** over its budget of 100, as vue-i18n compiles the strings as the app runs. Precompiling them needs a build plugin, not yet put to the owner.
- **Advisories:** two on `glob` 7.2.3, under VTK.js's `shelljs`, are ignored until 2026-12-21 with the owner's word; it can't move with VTK.js as it is. Three on `serde_json` are ignored until the same day, when 1.0.157 is two weeks old.
- **The disk filled again:** a G2's fresh clone takes some 100 GB; each is removed after it.

## What was measured

**The app** ([the baseline](../performance/m4-baseline.md), Q94):

| What | Goal | Measured |
|---|---|---|
| What the page loads first, gzipped | ≤ 100 kB | 128 kB, explained |
| Its largest chunk, gzipped | ≤ 300 kB | 244 kB, VTK.js's |
| All of it, gzipped | ≤ 1,200 kB | 728 kB |
| The first frame after opening the Control tab | ≤ 2 s | 231 ms |
| A full-screen view never seen in deep zoom, sharp | ≤ 150 ms | 54 ms |
| The live view's share of the camera's frames | ≥ 95% | 98%; 84% after a capture, explained |
| Exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 50.5 ms |

The earlier milestones' 23 budgets still hold: 21 are met, and two missed and explained, the simulated camera's full frame on the GPU, still and while jogging. The still frame took 49 ms, against its 40, where M2 and M3 measured 32.9 and 26.9: M3's own example, built from its close, takes 48 ms on this PC today, so the GPU is slower, not the code; under load it held mostly at 780 MHz of its 2,100 ([P4.12b's notes](notes/P4.12b-the-close.md#design-notes-and-deviations-from-the-plan)). The camera keeps its rate. Nuclei at 20× took 16.9 s of its 20, against M3's 13.1.

**A long run:** in an hour, 122 cycles of a capture, a batch, a z-scan, an extension's workflow, and a raster scan of 2 × 2 tiles stitched ran, and none failed. 10,911 frames came through a Rust and a Python node; the Python worker was killed 29 times, and served again each time. The preview's client got 13,433 frames. Nothing grew, and the status, read 3,589 times, never reached Fault. Two runs before it failed their first cycle alone, on the simulated camera's slow frame across a long move ([P4.12b's notes](notes/P4.12b-the-close.md#gate)).

## What later milestones inherit

- **Before or with M5:**
  - the live view after a capture, or after the camera is stopped and started from a page, back to its rate;
  - the simulated camera's frame across a long move, some 14 s to render the first time; the soak moves its stage to its raster's place before its cycles meanwhile;
  - the GPU of this PC, slower than at M3's close, its clock mostly at 780 MHz of its 2,100 under load: Windows' power settings, the owner's to look at;
  - a frame's default look by its bits, so that a 12-bit frame kept in 16 bits isn't dark in the viewer or a report;
  - a halt during homing, which reports itself failed;
  - the crop's schema, whose minimum says 0 where it means 1;
  - a capture from a tab: a frame or a burst is captured from the page of Things, as Checkpoint F does, as no tab has it;
  - Escape, the Halt's key, does nothing while the focus is on the rail or in a field, by design; whether a safety key should, the owner's to say;
  - the tasks for tests that fail by chance.
- **For M5, real hardware:**
  - the real stage's jog, its stop and their timing over grblHAL's serial line; whether 300 ms between steps suits a hand on it;
  - the Tucsen's ROI and modes, and its timing;
  - the calibration's `camera_to_stage` as applied, `M · p`, against its doc comment's `p · R(θ)`, settled on real optics;
  - the budgets measured again on the instrument's own PC.
- **Left out, for the owner to ask for:** precompiled strings; a PDF made on the server; LZW TIFFs and OME-TIFF's metadata on import; a trash for deleted datasets; reports across datasets.
- **On 2026-12-21:** `serde_json` to 1.0.157, its three advisories no longer ignored; and `glob`'s two, put to the owner before then.
