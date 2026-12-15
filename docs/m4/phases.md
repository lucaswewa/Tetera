# Milestone 4 phase specifications

| | |
|---|---|
| Status | **Written under the owner's standing approvals:** P4.01 to P4.05 of 2026-12-09, with the owner's answers on merging, specs and npm packages, and the agent's to Q74–Q81; P4.06 to P4.12 of 2026-12-11, with the owner's answers on specs, checkpoints and three libraries (OpenSeadragon, VTK.js and Playwright's Firefox), and the agent's to Q82–Q94 |
| Covers | **The app's foundations, P4.01 to P4.05:** the plan's five phases split into eleven, and ten more from splits before their code, P4.01a′ to P4.05b″: twenty-one. **Its tabs and the close, P4.06 to P4.12:** the plan's seven phases split into twenty-one, written on 2026-12-11, and thirty-one more from splits before their code, P4.06a′, P4.06b′, P4.06c′, P4.06c″, P4.07a′, P4.07a″, P4.07b′, P4.07c′, P4.08a′, P4.08a″, P4.08b′, P4.08b″, P4.08c′, P4.09a′, P4.09a″, P4.09a‴, P4.09b′, P4.10a′, P4.10a″, P4.10b′, P4.10c′, P4.10c″, P4.10c‴, P4.10d′, P4.10d″, P4.10d‴, P4.10d⁗, P4.11a′, P4.11b′, P4.11b″ and P4.11c′, and one added for what a manual run found, P4.07b″: fifty-three. Seventy-four in all |
| Companion | [The implementation plan](../implementation-plan.md): its [§6.13](../implementation-plan.md#613-the-frontend-m4) gives the design, its [§9](../implementation-plan.md#milestone-4-frontend) the overview, its [§7](../implementation-plan.md#7-how-phases-work) the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates |
| Inputs | For P4.06 to P4.12: M4 as merged to P4.05b″ (`0e8dbaa`), the cancel race (`c55f83a`) and the scans on a debug server (`e501e45`), and surveys of the server for what the tabs need. For P4.01 to P4.05: M3 as merged (`5b45dc8`); [M3's retrospective](../m3/retrospective.md), how estimates went and what M4 inherits; [M1's](../m1/retrospective.md#what-later-milestones-inherit) and [M2's](../m2/retrospective.md) hand-offs to M4; OScope's documents on its app (its ADRs 0014, 0038–0049 and 0059, `look.md`, its M2 notes and retrospective), read for their ideas under ADR-0002 |

## How to read a spec

As [M3's](../m3/phases.md#how-to-read-a-spec). Each phase has a header table (what it changes, what it depends on, ADRs, gates, its **first estimate**), then its goal, scope and what is out of it, how to try it, when it is done, its tests and what is broken on purpose, and the questions it assumes an answer to.

**Estimates.**

- **Five parts,** in hand-written lines: code, tests, examples, docs-as-code and glue. Doc comments and blank lines count; Markdown docs don't.
- **In the app:** TypeScript, and a Vue file's script, template and style, are code. Vitest's and Playwright's files are tests. The configuration is glue: `package.json`, the `tsconfig`s, and Vite's, Vitest's, ESLint's, Prettier's and Playwright's. The generated API types and `package-lock.json` don't count. The size script learns `web/` in P4.01a.
- **Lessons in these figures:**
  - M3's estimates came to ×1.42, its tests to ×1.56;
  - OScope's app phases came to ×1.68 for its workspace and ×1.31 for its components, and keyboard tests in a real browser were the overrun.
  
  Tests here are about 1.1 to 1.2 times the code. Each figure is also given at ×1.3, and **none at ×1.3 is over 2,000.**
- **Before a phase's code,** its second estimate goes into the plan's change log, in a commit of its own. Over 2,000 at ×1.3, the agent splits it along its seams (the owner's standing approval).

**What every phase does,** as in M3: tests; notes from [the template](../m1/notes/template.md), in `docs/m4/notes/`; a manual-test entry in `docs/m4/manual-tests.md`; new ADRs, *Accepted*; the phase's status in [the notes' index](notes/README.md); G1 before the pull request, and G2 when the lock files or the gates' code change. And, from M4:

- **Screenshots in both themes** in its notes (plan §9): `npm run screenshots` (P4.01b) takes the pages the phase names, light and dark, at 1440 × 900, into `docs/m4/notes/img/`. They are pictures for the notes, not baselines (Q78).
- **The app is its example.** `cargo xtask app` serves the built app on the virtual instrument, and its `--smoke` builds, serves, loads the page and stops (P4.01b). A phase's *Try it* names the page and what to do there. A phase that changes the server keeps cargo examples for its Rust part, with their own `--smoke`.
- **G1w:** when a change reaches the app, the gates run the web steps ([below](#the-gates-web-steps)).
- **Each Playwright spec** starts its own server and has a `// Covers:` line naming the folders it covers (plan §6.13).

## What M4 builds on

Surveys of the server found what a browser app lacks, on 2026-12-09 for P4.01 to P4.05 and on 2026-12-11 for P4.06 to P4.12. **Each gap is closed in the phase that first needs it:**

| What is missing today | Why the app needs it | Closed in |
|---|---|---|
| No web app, and no web checks in the gates | Everything | P4.01a |
| The server serves no files: `/` answers 404 | The app on the API's own origin | P4.01b |
| The server doesn't say which port the system gave it | Tests that each start a server | P4.01b |
| The OpenAPI document is built only by a running server | Types generated, and checked in the gate | P4.03a |
| No health route, and the observation socket sends no pings | The connection's state | P4.03b, from the `status` Thing's updates, one a second |
| One observation socket per Thing; no unsubscribe; no first value on subscribing; a slow client's newest message is dropped when five wait | Live properties | P4.03b and P4.03b′, handled by the client |
| The media routes and the preview stream are not in the OpenAPI document | The Gallery, the viewers, the live view | P4.03a′ and P4.05a, typed by hand and checked against a real server |
| The live statistics' region, row and column are fixed when the server starts | An ROI's statistics and a profile where the user points | P4.05b′, and P4.05b″ for the profile |
| A frame's header doesn't say which region it shows, nor the whole frame's size | Frames placed while a zoom takes effect | P4.05b |
| The camera's configuration, the objective and the light are computed properties, read each second | Every page current at once | P4.06a and P4.06c |
| A configuration written while the camera streams fails, `busy` | The camera set while watching it | P4.06a |
| No way to make the view's ROI the camera's: sensor pixels before binning, its step | Crop to ROI | P4.06a |
| A jog runs to the end of its travel if its page goes; a move isn't refused during a scan | Jogging from keys, safely | P4.06b and P4.06b′ |
| No µm without a calibration; the sensor's pitch isn't known | A scale bar from the first start | P4.06a and P4.06c′ |
| A scan's progress is a sentence, `"tile i of n"` | The map filled tile by tile | P4.07a′ |
| No change events on datasets; no renaming; no deleting a project; a dataset sent with every frame's metadata | The Gallery current, and quick on long scans | P4.08a |
| Deep zoom only for pyramids that an extension's workflow makes | Any frame in the viewer | P4.08b, P4.08b′, P4.08b″ |
| No uploads, and nothing imports | Import | P4.08c, P4.08c′ |
| The node catalogue untyped in the OpenAPI document; a check's problems are text | The recipe editor | P4.09a, P4.09a′, P4.09a″, P4.09a‴ |
| No annotations kept for the user, no measurements of saved data | Measurements | P4.10a |
| No reports beyond an extension's Markdown | Reports | P4.10d to P4.10d⁗ |
| A restart needed is said in two places; the log filter can't go back to the configuration's; changing one root clears the other; the instrument's state is lost at a restart | Settings | P4.11a, P4.11a′ |
| The log's tail can lose records; About has neither the build nor the licences | Logging, About | P4.11c, P4.11c′ |
| Power isn't refused during a hardware job | Power | P4.11d |

**Three things the server does that the app relies on:**

- **CORS:** teta-wot answers any origin, mirroring it, so Vite's development server on 8380 can call the server on 8310 directly (Q75).
- **Hash routes** need no route on the server beyond the page and its files.
- **Latency is measured on the server's clock** (ADR-0019): the page shows the server's figure. The page's own part is a difference of one clock, never the wall clock against the server's: WSL2's wall clock is stepped by seconds at a time on this PC.

## The app's shape

Decided here and recorded in ADR-0035 (P4.01a). The ideas are OScope's ADR-0039 and ADR-0040, written fresh.

- **`web/`:** the app's own npm package, beside the cargo workspace (Q74).
  - It runs on Node 24, with npm and a `package-lock.json`.
  - It is installed with `npm ci`. Packages are added with `npm install --before=<two weeks ago>` (ADR-0002), each named in its phase's notes.
- **Five layers,** each a folder of `src/`. ESLint enforces which may import which, and what each may touch:
  - `ui/`: tokens, icons and components. The only folder that imports reka-ui.
  - `api/`: the typed client, the Things' sockets and the preview's. The only folder that uses the network.
  - `host/`: storage, the page's title and visibility, the clipboard. The only folder that uses the browser's platform.
  - `features/<name>/`: what each tab and panel does. A feature takes what it needs as arguments, so a test can hand it fakes.
  - `app/`: the shell, the router and the strings.
  
  Outside `api/`, ESLint refuses `fetch`, `WebSocket`, `EventSource`, `XMLHttpRequest` and absolute URLs. Outside `host/`, it refuses `localStorage`, `sessionStorage`, `window.open` and `document.title`.
- **Hash routes and a relative build base,** so the same build runs at a server's root or under a folder. Each tab is a chunk, loaded when first opened.
- **State:** a pinia store per Thing or concern; a component's own state stays in it.
- **Strings** go through vue-i18n, in English (Q50).
- **TypeScript strict,** with `exactOptionalPropertyTypes` off.
- **Test rules:**
  - a unit test fails on any console output, and unmounts what it mounts;
  - an end-to-end test fails on an uncaught page error, and asks for reduced motion.

## The gates' web steps

Built in P4.01a and P4.01b, from plan §8:

| Gate | Web steps, when the change reaches the app |
|---|---|
| G0 | `npm ci` if the lock changed since `node_modules` was made; ESLint and Prettier's check; the type check (vue-tsc); Vitest |
| G1 | G0's, and the build; the licence check; the advisories; the Playwright specs whose `Covers:` the change reaches; the API types' freshness (P4.03a); Vitest three times on 2 CPUs, with the stress runs |
| G2, G3 | Every spec, on a fresh clone. G3 adds axe on every route, the workflows and the screenshot baselines at P4.12 (Q49) |

- **What reaches the app:**
  - any file under `web/`;
  - its `package.json`, `package-lock.json` and configuration reach every web step;
  - a change to `tetera-server` or `tetera-api` reaches the specs and the API types.
  
  A change that reaches no Rust package but reaches the app still runs the web steps. One that reaches neither says why in the summary.
- **Licences, in two tiers:**
  - **What ships,** the packages in the built app's bundle, follows deny.toml's list: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0 and Unlicense. 0BSD and MIT-0 are read as public domain (Q80).
  - **The tools,** everything else in the lock, may also be MPL-2.0, unmodified; BlueOak-1.0.0, by the owner's word of 2026-12-09 at P4.01a′, for minimatch, glob and their helpers, which ESLint needs; and Python-2.0, by the owner's word of 2026-12-10 at P4.03a, for argparse, in openapi-typescript's tree.
  - Anything else stops the gate and goes to the owner.
- **Advisories:** `npm audit`.
  - None is allowed in what ships.
  - A tool's advisory is ignored only when listed in `web/advisories.toml` with a reason and the owner's date, as RUSTSEC's are in deny.toml.
  - A listed advisory that is no longer reported is said so, so the list shrinks.
- **Tools are run as `npx --no-install`** or through npm's scripts, never fetched on the fly (OScope's lesson).

## Summary

| ID | Phase | Depends on | First estimate | ×1.3 | Gates |
|---|---|---|---|---|---|
| [P4.01a](#p401a-the-apps-workspace) | The app's workspace | P3.10 | 920 | 1,200 | G1, G1w, G2 |
| [P4.01a′](#p401a-the-apps-licences-and-advisories) | The app's licences and advisories | P4.01a | 640 | 830 | G1, G1w, G2 |
| [P4.01b](#p401b-the-app-served-and-tested-end-to-end) | The app served, and tested end to end | P4.01a′ | 960 | 1,250 | G1, G1w, G2 |
| [P4.02a](#p402a-tokens-and-their-contrast) | Tokens, and their contrast | P4.01b | 1,050 | 1,370 | G1, G1w |
| [P4.02a′](#p402a-themes-icons-and-the-gallery) | Themes, icons and the gallery | P4.02a | 890 | 1,160 | G1, G1w |
| [P4.02b](#p402b-the-fields) | The fields | P4.02a′ | 1,130 | 1,470 | G1, G1w |
| [P4.02b′](#p402b-buttons-checkboxes-and-switches) | Buttons, checkboxes and switches | P4.02b | 720 | 940 | G1, G1w |
| [P4.02c](#p402c-choosers-and-the-tooltip) | Choosers and the tooltip | P4.02b′ | 900 | 1,170 | G1, G1w |
| [P4.02c′](#p402c-dialogs-and-notices) | Dialogs and notices | P4.02c | 820 | 1,070 | G1, G1w |
| [P4.03a](#p403a-the-typed-client) | The typed client | P4.02c′ | 1,265 | 1,645 | G1, G1w, G2 |
| [P4.03a′](#p403a-the-media-routes-and-the-page-of-things) | The media routes, and the page of Things | P4.03a | 625 | 815 | G1, G1w, G2 |
| [P4.03b](#p403b-the-sockets-and-the-connection) | The sockets, and the connection | P4.03a′ | 1,090 | 1,420 | G1, G1w |
| [P4.03b′](#p403b-live-properties) | Live properties | P4.03b | 1,005 | 1,310 | G1, G1w |
| [P4.04a](#p404a-the-shell) | The shell | P4.03b′ | 1,240 | 1,610 | G1, G1w |
| [P4.04b](#p404b-the-status-and-notices) | The status, and notices | P4.04a | 700 | 910 | G1, G1w |
| [P4.04b′](#p404b-the-jobs) | The jobs | P4.04b | 460 | 600 | G1, G1w |
| [P4.05a](#p405a-the-preview-client) | The preview client | P4.04b′ | 1,000 | 1,300 | G1, G1w |
| [P4.05a′](#p405a-webgl2-and-start-and-stop) | WebGL2, and Start and Stop | P4.05a | 280 | 365 | G1, G1w |
| [P4.05b](#p405b-zoom-and-pan) | Zoom and pan | P4.05a′ | 680 | 885 | G1, G1w |
| [P4.05b′](#p405b-the-crosshair-and-the-roi) | The crosshair and the ROI | P4.05b | 335 | 435 | G1, G1w |
| [P4.05b″](#p405b-the-histogram-saturation-and-the-profiles) | The histogram, saturation and the profiles | P4.05b′ | 385 | 500 | G1, G1w |
| | **P4.01 to P4.05** | | **15,470** | **20,130** | |
| [P4.06a](#p406a-the-camera-panel) | The camera panel | P4.05b″ | 1,110 | 1,445 | G1, G1w |
| [P4.06a′](#p406a-the-cameras-roi) | The camera's ROI | P4.06a | 570 | 740 | G1, G1w |
| [P4.06b](#p406b-the-stage-panel) | The stage panel | P4.06a′ | 1,490 | 1,935 | G1, G1w |
| [P4.06b′](#p406b-stepping-and-jogging-by-buttons-and-keys) | Stepping and jogging, by buttons and keys | P4.06b | 1,060 | 1,380 | G1, G1w |
| [P4.06c](#p406c-the-objective-and-the-light) | The objective and the light | P4.06b′ | 1,410 | 1,835 | G1, G1w |
| [P4.06c′](#p406c-µm-in-the-live-view) | µm in the live view | P4.06c | 1,035 | 1,345 | G1, G1w |
| [P4.06c″](#p406c-centring-the-arrows-by-the-image-and-checkpoint-e) | Centring, the arrows by the image, and Checkpoint E | P4.06c′ | 655 | 850 | G1, G1w |
| [P4.07a](#p407a-the-scans-form) | The scan's form | P4.06c″ | 1,480 | 1,925 | G1, G1w |
| [P4.07a′](#p407a-the-plans-map) | The plan's map | P4.07a | 1,060 | 1,380 | G1, G1w |
| [P4.07a″](#p407a-the-project-and-the-plans-warnings) | The project, and the plan's warnings | P4.07a′ | 730 | 950 | G1, G1w |
| [P4.07b](#p407b-a-scan-run) | A scan run | P4.07a″ | 1,260 | 1,640 | G1, G1w |
| [P4.07b′](#p407b-autofocus-and-its-curve) | Autofocus, and its curve | P4.07b | 670 | 870 | G1, G1w |
| [P4.07b″](#p407b-halt-ends-the-job) | Halt ends the job | P4.07b′ | 360 | 470 | G1, G1w |
| [P4.07c](#p407c-a-form-from-a-schema) | A form from a schema | P4.07b″ | 1,190 | 1,550 | G1, G1w |
| [P4.07c′](#p407c-the-extensions-workflows-and-panels) | The extensions' workflows and panels | P4.07c | 1,120 | 1,460 | G1, G1w, G2 |
| [P4.08a](#p408a-the-datasets-kept-current) | The datasets, kept current | P4.07c′ | 830 | 1,080 | G1, G1w |
| [P4.08a′](#p408a-projects-and-their-datasets) | Projects and their datasets | P4.08a | 1,170 | 1,520 | G1, G1w |
| [P4.08a″](#p408a-a-datasets-details) | A dataset's details | P4.08a′ | 1,250 | 1,625 | G1, G1w |
| [P4.08b](#p408b-frames-as-deep-zoom) | Frames as deep zoom | P4.08a″ | 1,710 | 2,220 | G1, G1w |
| [P4.08b′](#p408b-the-viewer) | The viewer | P4.08b | 1,490 | 1,940 | G1, G1w, G2 (the lock) |
| [P4.08b″](#p408b-over-a-frame) | Over a frame | P4.08b′ | 555 | 720 | G1, G1w |
| [P4.08c](#p408c-uploads-and-import) | Uploads and import | P4.08b″ | 1,420 | 1,850 | G1, G2 (the lock) |
| [P4.08c′](#p408c-import-and-export-on-the-page-and-checkpoint-f) | Import and export on the page, and Checkpoint F | P4.08c | 905 | 1,180 | G1, G1w |
| [P4.09a](#p409a-recipes-edited-as-a-list-the-servers-part-and-the-editors-model) | Recipes, edited as a list: the server's part and the editor's model | P4.08c′ | 1,005 | 1,310 | G1, G1w, G2 (the lock) |
| [P4.09a′](#p409a-the-library-and-the-editors-list) | The library and the editor's list | P4.09a | 1,515 | 1,970 | G1, G1w |
| [P4.09a″](#p409a-a-steps-inputs-and-parameters) | A step's inputs and parameters | P4.09a′ | 600 | 780 | G1, G1w |
| [P4.09a‴](#p409a-the-check-placed-and-saving) | The check, placed, and saving | P4.09a″ | 495 | 645 | G1, G1w |
| [P4.09b](#p409b-runs-and-their-results) | Runs and their results | P4.09a‴ | 1,370 | 1,780 | G1, G1w |
| [P4.09b′](#p409b-a-results-tables-and-two-compared) | A result's tables, and two compared | P4.09b | 870 | 1,130 | G1, G1w |
| [P4.10a](#p410a-annotations-and-measurements-the-servers-part-and-the-shapes-model) | Annotations and measurements: the server's part, and the shapes' model | P4.09b′ | 1,180 | 1,530 | G1, G1w |
| [P4.10a′](#p410a-drawing-on-the-viewer) | Drawing on the viewer | P4.10a | 1,340 | 1,740 | G1, G1w |
| [P4.10a″](#p410a-kept-and-the-measurements-table) | Kept, and the measurements' table | P4.10a′ | 880 | 1,140 | G1, G1w |
| [P4.10b](#p410b-outlines-over-the-frame) | Outlines over the frame | P4.10a″ | 970 | 1,260 | G1, G1w |
| [P4.10b′](#p410b-recognitions-table-and-its-summary) | Recognition's table, and its summary | P4.10b | 780 | 1,010 | G1, G1w |
| [P4.10c](#p410c-the-volume-in-3d) | The volume in 3D | P4.10b′ | 1,280 | 1,660 | G1, G1w, G2 (the lock) |
| [P4.10c′](#p410c-slices-and-a-clipping-box) | Slices, and a clipping box | P4.10c | 740 | 960 | G1, G1w |
| [P4.10c″](#p410c-a-depth-map-as-a-surface) | A depth map as a surface | P4.10c′ | 1,230 | 1,600 | G1, G1w |
| [P4.10c‴](#p410c-a-depth-maps-profile) | A depth map's profile | P4.10c″ | 720 | 940 | G1, G1w |
| [P4.10d](#p410d-a-reports-page-and-markdown) | A report's page, and Markdown | P4.10c‴ | 1,185 | 1,540 | G1, G1w |
| [P4.10d′](#p410d-pictures-and-charts-in-a-report) | Pictures and charts in a report | P4.10d | 1,250 | 1,625 | G1, G1w |
| [P4.10d″](#p410d-templates-and-the-job) | Templates, and the job | P4.10d′ | 970 | 1,260 | G1, G1w |
| [P4.10d‴](#p410d-templates-edited) | Templates edited | P4.10d″ | 1,500 | 1,950 | G1, G1w |
| [P4.10d⁗](#p410d-reports-made-seen-and-printed) | Reports made, seen and printed | P4.10d‴ | 1,380 | 1,795 | G1, G1w |
| [P4.11a](#p411a-settings-the-servers-part-and-the-system) | Settings: the server's part, and the system | P4.10d⁗ | 1,190 | 1,545 | G1, G1w |
| [P4.11a′](#p411a-settings-the-display-the-camera-and-the-stage) | Settings: the display, the camera and the stage | P4.11a | 730 | 950 | G1, G1w |
| [P4.11b](#p411b-calibrations-wizard) | Calibration's wizard | P4.11a′ | 1,240 | 1,610 | G1, G1w |
| [P4.11b′](#p411b-the-simulator) | The simulator | P4.11b | 870 | 1,130 | G1, G1w |
| [P4.11b″](#p411b-extensions-and-a-package-uploaded) | Extensions, and a package uploaded | P4.11b′ | 1,230 | 1,600 | G1, G1w |
| [P4.11c](#p411c-the-log-read-and-followed) | The log, read and followed | P4.11b″ | 1,450 | 1,885 | G1, G1w |
| [P4.11c′](#p411c-about) | About | P4.11c | 940 | 1,220 | G1, G1w |
| [P4.11d](#p411d-power-and-checkpoint-g) | Power, and Checkpoint G | P4.11c′ | 650 | 845 | G1, G1w |
| [P4.12a](#p412a-workflow-tests-and-the-keyboards-paths) | Workflow tests, and the keyboard's paths | P4.11d | 1,190 | 1,547 | G1, G1w, G2 (the gates' code) |
| [P4.12a′](#p412a-axe-on-every-route-and-dialog-and-firefox) | axe on every route and dialog, and Firefox | P4.12a | 565 | 735 | G1, G1w, G2 (the gates' code) |
| [P4.12b](#p412b-baselines-budgets-the-users-guide-and-the-close) | Baselines, budgets, the user's guide, and the close | P4.12a′ | 670 | 870 | G1, G1w, G2, **G3** |
| | **P4.06 to P4.12** | | **32,605** | **42,400** | |
| | **In all** | | **47,125** | **61,290** | |

**ADRs.** ADR-0034 went to M3's code that extensions share, so the plan's numbers for M4 and M5 move up by one, and P4.01b adds one:

| ADR | Title | Phase |
|---|---|---|
| 0035 | The web app: its layers, state, routing and checks | P4.01a, amended in P4.01a′ |
| 0036 | Serving the app, and testing it end to end | P4.01b, amended in P4.12a, P4.12a′ and P4.12b |
| 0037 | Design tokens and themes | P4.02a, amended in P4.02a′ |
| 0038 | Components on reka-ui | P4.02b, amended in P4.02b′, P4.02c, P4.02c′ and P4.07c |
| 0039 | The typed client and live properties | P4.03a, amended in P4.03a′, P4.03b and P4.03b′ |
| 0040 | The preview client | P4.05a, amended in P4.05a′, P4.05b, P4.05b′ and P4.05b″ |
| 0041 | Controlling the instrument from the app | P4.06a, amended in P4.06a′ |
| 0042 | The viewers: deep zoom and 3D | P4.08b, amended in P4.08b′, P4.10c, P4.10c′ and P4.10c″ |
| 0043 | Uploads and import | P4.08c |
| 0044 | The workspace and reports | P4.10a, amended in P4.10d, P4.10d′, P4.10d″, P4.10d‴ and P4.10d⁗ |

The plan's ADR for reports, 0041, becomes part of ADR-0044, the workspace's, and P4.08c adds one, uploads and import (2026-12-13), so M5's move up by three: 0045 (devices in WSL2, P5.01), 0046 (the Tucsen driver, P5.03) and 0047 (packaging and release, P5.07).

---

## P4.01a: The app's workspace

| | |
|---|---|
| Changes | `web/` (new); `xtask` (the web steps, their reach, `doctor`) |
| Depends on | P3.10 |
| ADRs | 0035 The web app: its layers, state, routing and checks |
| Gates | G1, G1w, G2 (the gates' own code) |
| First estimate | code 430 (the web steps, their reach and the runner 170; licences 110; advisories 70; `doctor` 20; the app's first page 60) · tests 400 (`xtask` 340; the app's 60) · examples 0 · docs-as-code 60 (`web/README.md`) · glue 250 (`package.json`, three `tsconfig`s, Vite, Vitest, ESLint with the layers' rules, Prettier, `.gitignore`, `advisories.toml`) = **1,140** (1,480 at ×1.3). **Second, the whole: 1,560 (2,030 at ×1.3); split before its code,** the licences and advisories becoming P4.01a′: P4.01a is 920 (code 340 · tests 235 · docs-as-code 60 · glue 285; 1,200 at ×1.3) |

**Goal.** The app's package, checked from its first commit by the same local gates as the Rust.

**Scope.**

- **The package:**
  - Vue 3, TypeScript strict, Vite, pinia, vue-router in hash mode, and vue-i18n;
  - the five layers as folders;
  - a first page, mounted from `index.html`: the app's name and a line saying the app is being built, both through vue-i18n, at `#/`.
- **npm's scripts:**
  - `typecheck`: vue-tsc, and tsc for the configuration and the tests;
  - `lint`: ESLint and Prettier's check;
  - `format`;
  - `test`: Vitest;
  - `build`. A small Vite plugin of the app's own records the packages in the bundle, in `dist/.packages.json`, for the licence check. **Moved to P4.01a′.**
- **ESLint's layer rules,** as [The app's shape](#the-apps-shape) lists them.
- **The gates' web steps,** at G0 and G1 ([above](#the-gates-web-steps)), less Playwright's, which P4.01b adds:
  - an `Npm` step, run in `web/`;
  - the app's reach;
  - `npm ci` when `node_modules`' record of the lock differs from the lock;
  - a line for the app in the summary's *What the change reaches*.
- **The licences and advisories,** moved to P4.01a′ when the phase was split before its code.
- **`cargo xtask doctor`:**
  - Node 24 or later is needed now, not "from M4";
  - npm is checked too.

**Ideas from OScope.** Its ADR-0039 (the layers, enforced by lint; hash routes; a relative base) and ADR-0040 (the checks as npm scripts; licences in two tiers, measured from the bundle; advisories listed with reasons). Its W0.1 notes: tools run with `npx --no-install`, after a bare `npx` fetched a newer Playwright and removed the pinned browser.

**Out of scope.** Serving the app, and Playwright (P4.01b). Tokens and components (P4.02a, P4.02b).

**Try it.** `cd web && npm ci && npm run dev`, then `http://localhost:8380/` in Windows' browser: the first page, from Vite. Then a change under `web/` and `cargo xtask gate quick`: the web steps run.

**Done when.**

- G0 and G1 run the web steps on a change to `web/`. On a change that doesn't reach the app, they say why the steps are skipped.
- G1 passes.

**Tests.**

- `xtask`:
  - the app's reach: from `web/`, from its lock, from the gates' code, and none;
  - the steps planned at each level, with and without the app reached;
  - when `npm ci` runs;
  - `doctor`'s Node check.
- The app: the first page mounts and its strings are translated; the router is in hash mode.
- **Broken on purpose:**
  - a `fetch` in a feature fails lint;
  - an import of `api/` from `ui/` fails lint.

**Open questions.** Q74.

---

## P4.01a′: The app's licences and advisories

| | |
|---|---|
| Changes | `web/` (the bundle's packages recorded, `advisories.toml`); `xtask` (`web licences`, `web advisories`, their steps, Vitest's stress runs) |
| Depends on | P4.01a |
| ADRs | 0035, amended |
| Gates | G1, G1w, G2 (the gates' own code) |
| First estimate | From P4.01a's split: code 320 (licences, with SPDX expressions, 130; advisories 90; the commands 15; their steps and Vitest's stress runs 40; the bundle's packages recorded 45) · tests 300 (SPDX 70; the tiers 50; `npm audit`'s output 80; the list of ignores 40; the record 30; the steps 30) · examples 0 · docs-as-code 0 · glue 20 = **640** (830 at ×1.3) |

**Goal.** What the app ships, and the tools that build it, under licences the owner allows and without known advisories, checked by the gate.

**Scope.**

- **The bundle's packages:** `npm run build` records them in `dist/.packages.json`, by a small Vite plugin of the app's own: each package one of the bundle's modules came from, with its version.
- **`cargo xtask web licences`:**
  - each package's licence is read from its `package.json` in `node_modules`. An SPDX `OR` is met by any allowed licence, an `AND` by all;
  - the bundle's list makes the two tiers ([above](#the-gates-web-steps));
  - a package outside the list is named, with its licence and its tier, and the step fails.
- **`cargo xtask web advisories`:**
  - advisories come from `npm audit --json`;
  - none is allowed in what ships;
  - a tool's advisory is ignored only when `web/advisories.toml` lists it, with a reason and the owner's date;
  - a listed advisory no longer reported is said so.
- **The gate's steps:**
  - at G1 and above, after the build: the licences and the advisories;
  - at G1, Vitest three times side by side, each on 2 CPUs, with the stress runs.

**Ideas from OScope.** Its ADR-0040 §5–6: licences in two tiers, measured from the bundle rather than from the lock's dev flag, since Vue Router brought a build plugin with 60 packages as a production dependency, none of them in the bundle.

**Try it.** `cargo xtask web licences`: each tier's packages, by licence. `cargo xtask web advisories`: none in what ships.

**Done when.**

- The bundle's packages are Vue's own, pinia, vue-router and vue-i18n, each under an allowed licence.
- Every tool's licence is allowed, or named for the owner.
- G1 passes.

**Tests.**

- SPDX expressions: a single licence, `OR`, `AND`, brackets, `WITH`, `LicenseRef-`, none given, an unknown licence.
- The two tiers.
- `npm audit`'s output read: an advisory listed, one listed but no longer reported, one in what ships refused.
- The list of ignores read, and refused when it lacks a reason or a date.
- The bundle's record.
- **Broken on purpose:**
  - a lock with a GPL package fails the licence step;
  - an advisory in a package that ships fails the advisories' step.

**Open questions.** Q80.

---

## P4.01b: The app served, and tested end to end

| | |
|---|---|
| Changes | `tetera-api` (serving the app); `tetera-server` (`[web] root`, `--web`, the listening line); `web/` (Playwright, its server fixture, the first specs, the screenshots' script); `xtask` (`app`, the specs' step, `doctor`) |
| Depends on | P4.01a′ |
| ADRs | 0036 Serving the app, and testing it end to end |
| Gates | G1, G1w, G2 (the gates' own code) |
| First estimate | code 360 (serving 170; the configuration and the flag 50; `cargo xtask app` 140) · tests 470 (serving 190; the configuration 40; `app` 60; the fixture 120; the first specs 60) · examples 0 · docs-as-code 40 · glue 90 (Playwright's configuration, the scripts) = **960** (1,250 at ×1.3) |

**Goal.** The app, served by the server on the API's own origin, and a way to test it end to end in which each test has a server of its own.

**Scope.**

- **The server serves the built app:**
  - `[web] root` in the configuration, a folder relative to the configuration's file; `--web <folder>` over it.
  - The folder must hold `index.html`, or the server won't start, and says why.
  - `/` and `/index.html` answer the page, with `Cache-Control: no-cache`.
  - `/assets/{*path}` answers the build's hashed files, with `Cache-Control: max-age=31536000, immutable`.
  - GET and HEAD only. The content type comes from the extension. Nothing lists a folder.
  - A path that leaves the folder is refused: `..`, an encoded slash or dot, an absolute path, or a link out of it.
  - Without a root, `/` answers 404, as now.
  - The build puts everything but `index.html` under `assets/`, with Vite's public folder off, so no other route is needed and none can hide a Thing.
- **The listening line:** once it serves, `tetera-server` prints `tetera-server: listening on http://<address>` on its standard output, so a test that asked for port 0 can read where it is.
- **`cargo xtask app`:**
  - it builds the app;
  - it builds and runs the release `tetera-server`, with `configs/tetera.toml` and `--web web/dist`, on 8310, or `--port`;
  - `--dev` runs the server, then Vite on 8380, which calls the server directly (Q75);
  - `--smoke` runs the debug server on a port the system picks, with the simulator on the CPU and the small sensor. It loads `/`, and each file `index.html` names, checks each one's type, then stops the server by its id.
- **Playwright 1.64.1, with Chromium.** Its fixture starts a server for each test:
  - with its own configuration (the simulator on the CPU, the small sensor, power as dry runs), data root and scratch;
  - on port 0, waiting for the listening line;
  - stopped by its process id after the test, its log kept when the test failed.
  
  Each run has its own results folder (OScope's W0.1).
- **The specs' step,** in G1:
  - the specs whose `Covers:` the change reaches;
  - every spec when the change reaches the server's crates, the fixture or the configuration.
  
  G2 runs every spec. The step builds the debug server and the app first.
- **`npm run screenshots -- <phase>`:** the pages a phase names, light and dark, at 1440 × 900, into `docs/m4/notes/img/`.
- **`doctor`:** Playwright's Chromium, the build that the lock's Playwright asks for.

**Ideas from OScope.** Its ADR-0039 §7, the server serving the app at its root from a folder it is given, refusing a folder that isn't one. Its ADR-0040's isolated tests, and its W0.1 notes: five copies of the suite side by side failed, until each run had its own results folder and each server its own scratch.

**Out of scope.** Anything on the page beyond P4.01a's.

**Try it.** `cargo xtask app`, then `http://localhost:8310/` in Windows' browser: the first page, from the server.

**Done when.**

- The page and its files come from the server.
- A spec loads the page from a server of its own, and ten copies side by side all pass.
- The server refuses each kind of path that leaves the folder, and a folder without `index.html`.
- `cargo xtask app --smoke` passes.

**Tests.**

- Serving:
  - the page, and an asset with its type;
  - HEAD, and the cache headers;
  - each kind of path that leaves the folder, a missing file, and no root at all: all 404.
- The configuration: the root relative to the file, the flag over it, a folder refused.
- The listening line.
- `app`: the commands it runs.
- The fixture: two servers side by side, each with its own data.
- **Broken on purpose:**
  - with the check on a path's parts removed, its test fails;
  - with the fixture's data root shared, the side-by-side spec fails.

**Open questions.** Q75, Q76, Q78.

---

## P4.02a: Tokens, and their contrast

| | |
|---|---|
| Changes | `web/`: `ui/tokens.css`, `ui/base.css`, `ui/css.ts` (the stylesheet's reader and WCAG's contrast), `ui/pairs.ts`, the first page on the tokens; the specs' fixture |
| Depends on | P4.01b |
| ADRs | 0037 Design tokens and themes |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02a, split before its code: code 580 (the tokens 240; the base styles 70; the stylesheet's reader and the contrast 170, in `ui/`, as P4.02a′'s gallery reads the stylesheet too; the pairs 70; the first page on the tokens 30) · tests 450 (the reader 140; every pair in each scheme with each accent, and the tokens' rules 110; no colour outside the tokens 60; the fixture, a page error failing a spec and reduced motion, 40; a spec, Chromium's values against the reader's, 100) · examples 0 · docs-as-code 0 · glue 20 = **1,050** (1,370 at ×1.3) |

**Goal.** OScope's look, written fresh as tokens: two schemes and the computer's own, nine accents, compact sizes, and every pair of colours the app uses readable, proven from the stylesheet itself.

**Scope.** From OScope's `look.md` and ADR-0041, its values taken as facts and written fresh:

- **The roles,** each with a light and a dark value, as CSS custom properties written with `light-dark()`:
  - surfaces: page, pane, rail, raised, field, open header, under the pointer, tooltip;
  - text: plain, muted, on a tooltip;
  - lines: hairline, a list's border, a field's border;
  - success and danger.
- **The accent,** set by `data-accent` on the root:
  - nine, magenta (`#ce2283`) by default;
  - each gives its fill, the text on its fill, and its colour as text in each scheme;
  - the rest is mixed from the fill with `color-mix(in srgb, …)`: under the pointer, held down, and a tint.
- **Compact density:** type, spacing and control sizes in rem; hairlines, corners and the focus ring in px. A target is never under 24 px.
- **Type:** the system's typeface, its sizes and weights.
- **Motion:** two durations and one curve, all zero when the reader asks for less.
- **The scheme:** `color-scheme: light dark` on the root, which follows the computer with no script; `data-theme` names one scheme. Choosing and keeping it is P4.02a′'s.
- **The base styles:** a reset; the body's surface and type; the focus ring, 2 px of the accent's text colour 2 px away; the selection's tint; thin scrollbars; no animation or transition for a reader who asks for less.
- **The contrast test:**
  - a list of allowed pairs: text at 4.5:1, a line that marks a control at 3:1;
  - each pair checked in both schemes with all nine accents;
  - read from the stylesheet itself, `var()`, `light-dark()` and `color-mix()` resolved.
  
  A colour written anywhere but `tokens.css` fails a test.
- **The first page** takes its colours and type from the tokens.
- **The specs' fixture,** as the app's shape asks: an uncaught page error fails a spec, and every spec asks for reduced motion.

**Literature.** WCAG 2.2, success criteria 1.4.3 (contrast, minimum) and 1.4.11 (non-text contrast), with its relative luminance; 2.4.7 and 2.4.13 for the focus ring; 2.5.8 for targets. IEC 61966-2-1, sRGB's transfer function. CSS Color 5, `light-dark()` and `color-mix()`.

**Ideas from OScope.** Its `look.md` (roles, values, accents, sizes) and ADR-0041 (colours in one file; roles, not shades; the theme as `color-scheme`; the accent as an attribute; pairs listed and tested). Its W0.2 notes: the pairs test found no fault in the look, and the rule on colours found one outside the tokens at once.

**Out of scope.** Choosing and keeping the theme and the accent, icons, and the gallery (P4.02a′). Components (P4.02b, P4.02c). Densities other than compact. Screenshot baselines (P4.12).

**Try it.** `cargo xtask app`, then the first page; switch the computer's own scheme in Windows' settings, and the page follows. In the browser's developer tools, set `data-theme` or `data-accent` on the root.

**Done when.**

- Every listed pair passes, in both schemes, with each accent.
- A colour in a component fails the test.
- Chromium's values for the tokens are the reader's.
- The page follows the computer's scheme.

**Tests.**

- The stylesheet's reader: chains of `var()`, `light-dark()`, `color-mix()` with its percentages, and hex and `rgb()` colours; which rules reach the root.
- Contrast: the luminance maths against known pairs; every role that is text in at least one listed pair.
- The tokens' rules: the accents styled are those named; no target under 24 px; no motion for a reader who asks for less.
- A spec: each colour token's value in Chromium, in both schemes and with each accent, against the reader's; the computer's scheme emulated.
- **Broken on purpose:**
  - muted text lightened below 4.5:1: the test names the pair, the scheme and the accent;
  - `color-mix()`'s weights swapped in the reader: its unit test fails.

**Open questions.** None.

---

## P4.02a′: Themes, icons and the gallery

| | |
|---|---|
| Changes | `web/`: `features/theme/`, `host/` (storage, the computer's scheme), `index.html`, `ui/icons.ts`, `ui/Icon.vue`, `features/dev/` |
| Depends on | P4.02a |
| ADRs | 0037, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02a, split before its code: code 480 (the theme's store 80; `host/`'s storage and the computer's scheme 50; the lines in `index.html` 20; the chooser 50; the icons' registry and `Icon` 80; the gallery 170; its route and strings 30) · tests 400 (the store 110; the lines in `index.html` 40; `Icon` 60; the gallery 40; a spec 150) · examples 0 · docs-as-code 0 · glue 10 = **890** (1,160 at ×1.3) |

**Goal.** The theme and the accent chosen and kept, and the first frame in them; icons drawn inline; and a page that shows every token.

**Scope.**

- **The theme:**
  - System, Light or Dark; System follows the computer while the page is open;
  - the theme and the accent chosen in a store and kept through `host/`; the store knows the scheme in use, for what the app draws itself;
  - a few lines in `index.html` apply them before the first paint. OScope's first frame showed the computer's theme until its store had read storage.
- **Icons:**
  - Material Symbols, outlined, weight 300, from `@material-symbols/svg-300`;
  - each one the app uses is imported as text into a registry, under the app's name for it;
  - `Icon` draws it inline in the text's colour, and fetches nothing;
  - a name not in the registry fails the type check;
  - an icon beside text is hidden from screen readers, and one alone is labelled.
- **The developer's gallery** at `#/dev/gallery`, not in the rail:
  - every token, found by reading the stylesheet, as swatches;
  - the accents, the type's sizes, and the icons;
  - a theme and accent switch.

**Literature.** WAI-ARIA 1.2, the `img` role and `aria-hidden`; Media Queries 5, `prefers-color-scheme`; CSSOM View, `matchMedia()` and its `change` event.

**Ideas from OScope.** Its ADR-0041: the theme and the accent as a store the browser keeps; icons as a registry; the gallery reading the stylesheet. Its first frame, which showed the computer's scheme.

**Out of scope.** The theme kept with an account. Components (P4.02b, P4.02c).

**Try it.** `cargo xtask app`, then `#/dev/gallery`: switch the theme and the accent, and the computer's own scheme in Windows' settings; reload.

**Done when.**

- System follows the computer's scheme while the page is open.
- A chosen theme is the first frame's.
- A name not in the icons' registry fails the type check.
- The gallery shows every token in the stylesheet, and fetches no icon.

**Tests.**

- The store: kept, restored, a kept value not offered, storage that fails, and System.
- The lines in `index.html`: what they apply for each kept value.
- `Icon`'s attributes for screen readers; a file in another form refused.
- A spec: the theme and accent switched in the gallery, and kept over a reload; the computer's scheme emulated; the first frame, with the app's script held back; nothing fetched but the app's own files.
- **Broken on purpose:**
  - the store's change not kept: its test fails;
  - the lines in `index.html` removed: the spec's first frame is the computer's scheme.

**Open questions.** Q77.

---

## P4.02b: The fields

| | |
|---|---|
| Changes | `web/`: `ui/` (the five props, `Field`, `TextField`, `NumberField`), `features/dev/` (the gallery's controls page), `e2e/` (axe, the console rule) |
| Depends on | P4.02a′ |
| ADRs | 0038 Components on reka-ui |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02b, split before its code: code 520 (the five props and the field's context 50; `Field` 80; `TextField` 70; `NumberField` 190, its reading, commits, refusals and steps; the gallery's controls page, its frame and the fields in each state, 90; its route and strings 40) · tests 590 (`Field`'s wiring 70; `TextField` 60; `NumberField`'s commits and refusals 160; the five props, for each control, 40; the page 30; in Chromium, the fields by keyboard 90, and axe in both themes with its helper 100; the console rule 40) · examples 0 · docs-as-code 10 · glue 10 = **1,130** (1,470 at ×1.3) |

**Goal.** The controls a form's values are typed into, and what every control shares: the same five props, and a field that labels and describes it.

**Scope.**

- **Every control takes the same five props,** `id`, `label`, `disabled`, `readonly` and `invalid`, with its value as `v-model`. A read-only control stays reachable by keyboard, and says it is read-only.
- **`Field`:** a label, a hint and an error, wired to its control by provide and inject, so the control is described by them.
- **`TextField`.**
- **`NumberField`,** the app's own:
  - it commits on Enter or when it loses focus;
  - it refuses a value out of range, or not a number, and says why;
  - a point is the only decimal separator;
  - the arrows step it.
- **The focus ring and sizes** come from P4.02a's tokens.
- **The gallery's controls page,** each field in each state: enabled, disabled, read-only, invalid.
- **The specs:** axe-core run in the page, in both themes; a console error or warning in the page fails a spec, as an uncaught error already does.

**Ideas from OScope.** Its ADR-0042:

- reka-ui only where the pattern is intricate;
- the five props;
- a number field of its own, since reka-ui's clamped a value silently and read numbers by locale.

**Out of scope.** Buttons, checkboxes and switches (P4.02b′). Selects, toggle groups and tooltips (P4.02c); dialogs and notices (P4.02c′). Sliders, radio groups and text areas, in the phase that first needs one (Q77).

**Try it.** `#/dev/gallery`, its controls page: each field, by mouse and by keyboard alone.

**Done when.**

- Every field passes axe in both themes.
- Every field can be reached and used by keyboard alone.
- `NumberField` refuses what it should, and says why.

**Tests.**

- Each field: its value, its five props, its events.
- `NumberField`'s commits and refusals.
- `Field`'s wiring.
- In Chromium: each field by keyboard alone, and axe in both themes; a console warning failing a spec.
- **Broken on purpose:**
  - with `NumberField`'s range check removed, a test fails;
  - with `Field`'s description wiring removed, axe and a unit test fail.

**Open questions.** Q77.

---

## P4.02b′: Buttons, checkboxes and switches

| | |
|---|---|
| Changes | `web/`: `ui/` (`Button`, `IconButton`, `Checkbox`, `Switch`), `features/dev/` (the controls page) |
| Depends on | P4.02b |
| ADRs | 0038, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02b, split before its code: code 365 (`Button` and its four kinds 100; `IconButton` 50; `Checkbox` 80 and `Switch` 80, on reka-ui; their icons 5; the controls page's buttons, checkboxes and switches in each state 50) · tests 340 (`Button` 60; `IconButton` 40; `Checkbox` 55; `Switch` 55; the five props' table for them 20; in Chromium, each by keyboard 90, and axe 20) · examples 0 · docs-as-code 5 · glue 10 = **720** (940 at ×1.3) |

**Goal.** The controls a form acts and toggles with, on the same five props.

**Scope.**

- **`Button`,** in four kinds:
  - primary, one to a task;
  - outlined;
  - dangerous;
  - bare.
- **`IconButton`,** labelled.
- **`Checkbox` and `Switch`,** on reka-ui, each on the five props.
- **The controls page:** each of them in each state.

**Out of scope.** As P4.02b's.

**Try it.** `#/dev/gallery`, its controls page: every control, by mouse and by keyboard alone.

**Done when.**

- Every control passes axe in both themes.
- Every control can be reached and used by keyboard alone.

**Tests.**

- Each control: its value, its five props, its events.
- In Chromium: each control by keyboard alone, and axe in both themes.
- **Broken on purpose:** an `IconButton` without its label: axe and a unit test fail.

**Open questions.** Q77.

---

## P4.02c: Choosers and the tooltip

| | |
|---|---|
| Changes | `web/`: `ui/` (`Select`, `ToggleGroup`, `Tooltip`, the stylesheet for what is drawn at the page's root), `features/dev/` (the choosers' page) |
| Depends on | P4.02b′ |
| ADRs | 0038, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02c, split before its code: code 480 (`Select` 150, with its list; `ToggleGroup` 100; `Tooltip` 90, and `IconButton`'s label shown in one 20; the stylesheet for what is drawn at the page's root 50; the choosers' page, its route and strings 70) · tests 410 (`Select` 60; `ToggleGroup` 50; `Tooltip` 40; the five props' table for them 20; the page 30; in Chromium, each by keyboard, each workaround, and axe with each open 210) · examples 0 · docs-as-code 5 · glue 5 = **900** (1,170 at ×1.3) |

**Goal.** The components that choose among options, and the tooltip.

**Scope.**

- **`Select`** on reka-ui, on the five props. Its label is written from its own options, so it never flashes its placeholder. Read-only, it is reached and doesn't open.
- **`ToggleGroup`** on reka-ui: one of a few, as buttons, on the five props.
- **`Tooltip`:** it stays while its control has the keyboard's focus, until Escape. `IconButton` shows its label in one.
- **One stylesheet for what is drawn at the page's root,** since a component's scoped styles don't reach it.
- **The choosers' page** in the gallery.
- **Each of reka-ui's quirks that is worked around** has a test that fails without the workaround.

**Ideas from OScope.** Its ADR-0042 and W0.3 notes:

- the tooltip that vanished when Tab scrolled its control into view;
- the select's placeholder flashing after each choice;
- the stylesheet for what is drawn at the page's root, as its first tooltip had no background.

**Out of scope.** Dialogs and notices (P4.02c′). Comboboxes and menus, in the phase that first needs one.

**Try it.** `#/dev/gallery`, its page of choosers: open each, by mouse and by keyboard alone.

**Done when.** Each passes axe in both themes, open and closed, and is used by keyboard alone.

**Tests.**

- Each component's behaviour, as above.
- Keyboard and axe in Chromium, with each open.
- **Broken on purpose:**
  - the tooltip's hold while focused removed;
  - the select's label read from reka-ui's items again.

**Open questions.** Q77.

---

## P4.02c′: Dialogs and notices

| | |
|---|---|
| Changes | `web/`: `ui/` (`Dialog`, `AlertDialog`, the notices and their store), `features/dev/` |
| Depends on | P4.02c |
| ADRs | 0038, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.02c, split before its code: code 415 (`Dialog` 90 and `AlertDialog` 60; the notices' store 60 and their region 100; their looks in the stylesheet for the page's root 60; the page's dialogs and notices, and their strings 40; the states' icons 5) · tests 400 (the dialogs 60; the store 60; the region 60; the page 20; in Chromium, the focus held and given back, Escape, the notices by keyboard, and axe with each open 200) · examples 0 · docs-as-code 5 · glue 0 = **820** (1,070 at ×1.3) |

**Goal.** What floats over the page: dialogs, and notices.

**Scope.**

- **`Dialog` and `AlertDialog`:**
  - their buttons at the bottom right, the primary last;
  - focus held inside them, and given back when they close.
- **Notices,** the app's own:
  - at the bottom right, three at once, the rest waiting their turn;
  - a stripe of the state's colour, its icon, the text, and a bare close button; four states, information, success, warning and failure, the warning's a colour of its own;
  - information and success go after a while, which stops while a notice is under the pointer or holds the focus; a warning and a failure stay until closed (WCAG 2.2.1);
  - F8 takes the focus to them; Escape closes only the one with the focus, and the focus passes to the next, or back where it was;
  - a store of notices, which P4.04b's history reads.

**Ideas from OScope.** Its W0.4 notes: notices of its own, since reka-ui's closed every notice on any Escape, and let the focus fall to the page when a notice that held it went.

**Out of scope.** Menus and popovers, in the phase that first needs one.

**Try it.** `#/dev/gallery`, its page of what floats: open each dialog, by mouse and by keyboard alone, and raise a notice of each state.

**Done when.** Each passes axe in both themes, open and closed, and is used by keyboard alone.

**Tests.**

- Each component's behaviour, as above.
- Keyboard and axe in Chromium.
- **Broken on purpose:**
  - the dialog's return of focus removed;
  - a notice's Escape answered by every notice.

**Open questions.** Q77.

---

## P4.03a: The typed client

| | |
|---|---|
| Changes | `tetera-api` (the document, without serving); `tetera-server` (`--openapi`); `web/` (`api/`, the types' script); `xtask` (the types' freshness step) |
| Depends on | P4.02c′ |
| ADRs | 0039 The typed client and live properties |
| Gates | G1, G1w, G2 |
| First estimate | code 530 (`--openapi` 30; the client and its errors 170; actions followed 130; the media routes' types 60; the freshness check 80; the developer's page of Things 60) · tests 560 (the client against recorded answers 200; actions 150; against a real server 150; freshness 60) · examples 0 · docs-as-code 0 · glue 50 (the scripts) = **1,140** (1,480 at ×1.3). **Second, the whole: 1,890 (2,460 at ×1.3); split before its code,** the media routes and the developer's page of Things becoming P4.03a′: P4.03a is 1,265 (code 450 · tests 690 · docs-as-code 5 · glue 120; 1,645 at ×1.3) |

**Goal.** Every call the app makes, typed from the server's own description, and checked against it in the gate.

**Scope.**

- **`tetera-server --openapi`** prints the OpenAPI document and exits, without serving. It uses the virtual instrument, on the CPU with the small sensor, and a data root of its own, removed after: the document is the same on every computer, and no extension installed on one adds its Things.
- **The types:**
  - generated by openapi-typescript into `web/src/api/schema.d.ts`, with `npm run api:generate`;
  - committed, so the app builds without a server and an API change shows as a diff;
  - left out of lint and of the sizes;
  - the gate's freshness step generates them again in memory and names the first line that differs.
- **The client:** openapi-fetch, wrapped:
  - each call has a 10 s time limit by default, merged with the caller's abort signal;
  - one error, `ApiError`: its kind (the network, the time limit, refused, invalid with the fields a 422 named, or the server's fault), its status, the server's message, and the body.
- **Properties** are read and written by their paths.
- **Actions:**
  - posted, answered with an invocation (201);
  - followed at its address, first after 50 ms, each wait 1.5 times longer, up to 1 s;
  - the caller's abort cancels it on the server;
  - its output read when it ends; a failure becomes an `ApiError`.
- **The API's version** is recorded when the types are generated, for P4.03b's check.
- **The media routes and the developer's page of Things,** moved to P4.03a′ when the phase was split before its code.

**Ideas from OScope.** Its ADR-0043:

- the types generated and committed, with a stale check;
- a wrapper with a time limit and one error model;
- actions followed by polling with a growing wait.

**Out of scope.** The media routes and the page of Things (P4.03a′). Sockets, observed properties and the connection (P4.03b and P4.03b′).

**Try it.** `npm run api:check`: in step. A property's description changed in the server, and the server built again: the check fails, and names the line. `npm run e2e -- e2e/contract.spec.ts`: the camera's properties read, `start_streaming` followed to its end, a refused write with the fields the server named, and a move cancelled on the server when its caller gives up.

**Done when.**

- The freshness check passes, and fails when the server's API changes.
- Against a real server: an action is followed to its end; a refused write gives the fields the server named; an abort cancels an action on the server.

**Tests.**

- The client against recorded answers: each kind of error, the time limit, the merged abort.
- Actions: the waits, the output, a failure, a cancel.
- Against a real server: the contract tests above, and the recorded answers still the server's.
- Freshness: in step, and a document changed.
- `--openapi`: the document the server serves.
- **Broken on purpose:**
  - with the freshness check comparing nothing, its test fails;
  - with an abort that doesn't cancel on the server, the contract test fails.

**Open questions.** None.

---

## P4.03a′: The media routes, and the page of Things

| | |
|---|---|
| Changes | `web/` (`api/`, `features/dev/`, `app/`, `e2e/`); `xtask/`, the gate's `web server` step building the fixture extension the media spec installs |
| Depends on | P4.03a |
| ADRs | 0039, amended |
| Gates | G1, G1w, G2 (the gates' own code) |
| First estimate | From the spec's P4.03a, split before its code: code 320 (the media routes typed by hand 90; the developer's page of Things, its route and strings 230) · tests 300 (the media routes 50; against a real server, each media route from a dataset and a volume the test makes 90; the page 70; in Chromium, the page by keyboard, and axe in both themes 70; the screenshots 20) · examples 0 · docs-as-code 5 · glue 0 = **625** (815 at ×1.3). **Second: 1,440** (1,870 at ×1.3): code 670 · tests 750 · docs-as-code 10 · glue 10; not split |

**Goal.** The routes the server's description leaves out, typed by hand and checked against it; and a developer's page to see the client at work.

**Scope.**

- **The media routes,** typed by hand and checked against a real server: datasets' thumbnails and files, deep-zoom descriptors and tiles, volumes' metadata, slices and bricks, with their binary header read, and log files.
- **The Thing Descriptions,** which the document leaves untyped, typed by hand as far as the page reads them: each Thing's properties and actions, and their paths.
- **A developer's page,** `#/dev/things`: the Things, and each one's, at `#/dev/things/<name>`, properties, as the client reads them, and its actions to run, and to cancel while they run; a writable property written, and an action's input given, as JSON. The client is given to the app's features by `app/`.
- **Against a real server,** the media routes reach what only an extension makes, a pyramid and a volume: the spec's server has the fixture extension `ext-fixture-artifacts` installed, as the Rust examples do, and keeps its log in files. The gate's `web server` step builds the extension with the server.

**Ideas from OScope.** Its ADR-0043: the media routes wrapped by hand, and kept honest by contract tests.

**Out of scope.** Sockets and live properties (P4.03b and P4.03b′); a viewer for tiles or volumes.

**Try it.** `#/dev/things`: the camera's properties read; `start_streaming` run and followed to its end, then `stop_streaming`; a write the server refuses, with its reason.

**Done when.**

- Against a real server, each media route answers as typed.
- The page reads every Thing's properties, runs an action to its end, and shows a refused write's reason.

**Tests.**

- The media routes: their addresses, and a volume's header read.
- Against a real server: each media route.
- The page; and in Chromium, by keyboard, an action run, a refused write, and axe in both themes.
- **Broken on purpose:** a volume's header read a byte off: its test fails.

**Open questions.** None.

---

## P4.03b: The sockets, and the connection

| | |
|---|---|
| Changes | `web/`: `api/` (the Things' sockets, the connection), `features/dev/`, `app/`, `e2e/` (a server started again on its port) |
| Depends on | P4.03a′ |
| ADRs | 0039, amended |
| Gates | G1, G1w |
| First estimate | code 560 (the sockets 200; a Thing's store 230; the connection 80; the developer's page, live 50) · tests 660 (the sockets against a fake 260; the store 240; against a real server 160) · examples 0 · docs-as-code 0 · glue 0 = **1,220** (1,590 at ×1.3). **Second, the whole: 2,095 (2,725 at ×1.3); split before its code,** the Things' stores and the page's live values becoming P4.03b′: P4.03b is 1,090 (code 370 · tests 710 · docs-as-code 10; 1,420 at ×1.3) |

**Goal.** The Things' sockets, shared and kept open, and the connection's state known.

**Scope.**

- **The sockets:**
  - one WebSocket per Thing in use, `/{thing}/ws`, opened with its first listener and closed after its last;
  - it subscribes again each time it opens, each name once, and only to what can be observed: the server skips the rest of a message after a name it refuses;
  - it reconnects after 250 ms, each wait twice the last, up to 10 s, and starts again from 250 ms once it has stayed open 5 s;
  - it tells its listeners when it opens, so that what they keep can be read again, as the server sends no first value.

  The server has no unsubscribe, so a listener that leaves is dropped by the app.
- **The connection's state:**
  - **Online:** the `status` Thing's socket brings its status each second;
  - **Lost:** after 3 s without a message, or when the socket closes. Online again at the next message;
  - **Waiting:** before the first message;
  - **Mismatch:** when the server's API version (`/openapi.json`, read once when connecting) isn't the one the app's types were made from.
- **The server's slow-client rule:** when five messages wait, the newest is dropped, so the app reads its sockets at once.
- **`#/dev/things`** shows the connection's state.

**Ideas from OScope.** Its ADR-0044: one shared socket per Thing, opened with its first listener, asking again for all it was asked each time it opens, and its waits.

**Out of scope.** The Things' stores and live values (P4.03b′). Where the app shows the connection's state (P4.04a), and the status (P4.04b).

**Try it.** `#/dev/things`:

- Online, within a second;
- stop the server: Lost;
- start it again: Online, without a reload.

**Done when.**

- The connection reads Lost within 3 s of the server stopping, and Online when it is back, its subscriptions made again without a reload.
- A server whose API version isn't the app's reads Mismatch.

**Tests.**

- The sockets against a fake: subscribing, reconnecting and its waits, resubscribing, closing after the last listener.
- The connection: Waiting, Online, Lost by silence and by a close, Online again, Mismatch.
- Against a real server: the server stopped and started on its port, Lost and Online, an observed value after the restart; the version.
- **Broken on purpose:** with the resubscribe removed, the test of the restarted server fails.

**Open questions.** Q79.

---

## P4.03b′: Live properties

| | |
|---|---|
| Changes | `web/`: `api/` (the Things' stores: one feature never imports another, ADR-0035, and every tab reads the Things), `features/dev/`, `app/` |
| Depends on | P4.03b |
| ADRs | 0039, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.03b, split before its code: code 440 (a Thing's store 300; its composables 60; the developer's page, live 80) · tests 560 (the store on a hand-turned clock 360; the page 60; against a real server 140) · examples 0 · docs-as-code 5 · glue 0 = **1,005** (1,310 at ×1.3). **Second: 1,145** (1,490 at ×1.3): code 480 · tests 660 · docs-as-code 5; not split |

**Goal.** A Thing's state in the app as the server has it, kept up by its socket.

**Scope.**

- **A Thing's store,** made from its description:
  - **observable properties** are kept by the socket;
  - **the others** are read at the quickest interval anyone asks for, 1 s by default, and read again after any event from the Thing, at most once every 250 ms, with a last read after a burst (OScope's W4.1);
  - **every property is read again** when the socket opens, or starts observing it, as the server sends no first value: OScope's W2.2 lost a write made 18 ms after its socket opened;
  - **a write shows at once,** and goes back, with the server's reason, if it is refused;
  - **events** go to their listeners, with their time.
- **The server's slow-client rule:** teta-wot's broker drops a value, and keeps the socket, when five wait to be sent, so a property is read again 250 ms after a burst of its values ends, in case the last was the one dropped.
- **`#/dev/things`** shows each value live.

**Ideas from OScope.** Its ADR-0044:

- a store per Thing;
- writes shown at once and rolled back;
- the read-again rules its W2.2 and W4.1 notes found.

**Out of scope.** Where the app shows the connection's state (P4.04a), and the status (P4.04b).

**Try it.** `#/dev/things`:

- set the exposure from another client, `curl -X PUT localhost:8310/camera/exposure -d 12`, and watch it change;
- stop the server, then start it: the values back without a reload.

**Done when.**

- A value set by another client shows within a second.
- A refused write goes back, with the server's reason.

**Tests.**

- The store: observed, read, read again (throttled), written and rolled back, stale.
- Against a real server: a value changed by another client; a refused write.
- **Broken on purpose:** with the read when a socket opens removed, the test of a write just after it opens fails.

---

## P4.04a: The shell

| | |
|---|---|
| Changes | `web/`: `app/` (the shell, the routes), `features/shell/` |
| Depends on | P4.03b′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 620 (the rail and its items 160; the layout 90; the routes and their placeholders 90; the keyboard and focus 100; the no-server page 70; each tab's error boundary 50; the connection's word 60) · tests 620 (units 280; specs in Chromium 340) · examples 0 · docs-as-code 0 · glue 0 = **1,240** (1,610 at ×1.3). **Second: 1,470** (1,910 at ×1.3): code 710 · tests 750 · docs-as-code 10; not split |

**Goal.** The app's frame: the navRail of the spec's tabs, the rail → control pane → view layout, and the connection's state, so every later tab has a place.

**Scope.**

- **The navRail** (goal.md, Q7):
  - Control and Live View, Scan workflow, Gallery and Workspace at the top;
  - Settings, Logging, About and Power at the bottom;
  - then the Status Indicator's place, which P4.04b fills, and the connection's word: Waiting, Online, Lost or Mismatch;
  - 84 px wide, its items 64 px tall, an icon over a short label; the chosen one filled with the accent.
- **The routes:**
  - `#/control`, `#/scan`, `#/gallery`, `#/workspace`, `#/settings`, `#/logging`, `#/about` and `#/power`; `#/` opens Control;
  - each tab a chunk, loaded when first opened, for now with a placeholder that says which phase brings it.
- **The layout:** rail, then a control pane 400 px wide, then the view; each tab says whether it has a pane.
- **The keyboard:**
  - the rail is one Tab stop, moved along with the arrows, Home and End;
  - digits 1 to 8 open the tabs, except in a field;
  - after a route changes, focus goes to the tab's heading;
  - a skip button leads to the content.
- **When the server is lost** for 2 s:
  - a page says so, over the tab, which stays mounted and hidden, so its state survives;
  - a tab whose chunk failed to load while the server was away is loaded again when it returns.
- **Each tab has an error boundary:** what went wrong, and *Load it again*.
- **Height:** the rail fits a window 720 px tall, and scrolls in a shorter one.

**Ideas from OScope.** Its ADR-0048 and W2.1–W2.2 notes:

- the rail as one toolbar;
- focus to the heading;
- the skip control as a button, since a link to `#content` would be a route;
- the no-server page over a tab kept mounted, after a 2 s wait so it doesn't flash at start;
- one short word for the connection, since "Connected" didn't fit at 84 px in Linux's typeface.

**Out of scope.**

- What the tabs do (P4.05, P4.06 and later).
- The Status Indicator and notifications (P4.04b).
- OScope's read-only mode, as Tetera has no lease (Q5).

**Try it.** `cargo xtask app`:

- each tab, by mouse, by digits, and with Tab and the arrows;
- stop the server: the page says so after 2 s;
- start it again: the tab comes back as it was.

**Done when.**

- Every tab is reached by keyboard alone.
- axe passes on each tab in both themes.
- The no-server page comes and goes with the server, and the tab's state survives it.

**Tests.**

- Units: the rail's keys; the routes; the connection's word; the error boundary.
- Specs in Chromium:
  - the keyboard paths;
  - the server stopped and started, and the tab's state kept;
  - a chunk that failed to load, loaded again when the server returns;
  - axe on each tab.
- **Broken on purpose:**
  - with the 2 s wait removed, the start-up spec sees the page flash;
  - with the rail's roving focus removed, the keyboard spec fails.

**Open questions.** None.

---

## P4.04b: The status, and notices

| | |
|---|---|
| Changes | `web/`: `features/status/`, `features/notices/`, `app/` (the panel beside the rail), `ui/` (a refusal raised in one call; the levels' colours on the rail) |
| Depends on | P4.04a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | From the spec's P4.04b, split before its code: code 370 (the Status Indicator 90; its panel and the subsystems 120; notices from the status and refusals 80; their history 80) · tests 330 (units 170; specs against a server 160) · examples 0 · docs-as-code 0 · glue 0 = **700** (910 at ×1.3). **Second, the whole: 1,835 (2,385 at ×1.3); split before its code,** the jobs becoming P4.04b′: P4.04b is 1,030 (code 500 · tests 520 · docs-as-code 10; 1,340 at ×1.3) |

**Goal.** The instrument's health always in sight; and what happens, said once, where the user will see it.

**Scope.**

- **The Status Indicator,** at the rail's foot:
  - OK, Degraded, Fault or Unknown, as the `status` Thing rolls it up. The app doesn't weigh the subsystems again; without a server, it is Unknown;
  - each level with an icon and a word, never colour alone.
- **Its panel,** opened beside the rail: each subsystem, with its level and its reasons; and the notices' history. P4.04b′ adds the jobs.
- **Notices,** through P4.02c′'s:
  - the roll-up going to Degraded or Fault, and back to OK;
  - a server's refusal, which any feature raises through one call.
- **The notices' history,** in the panel: newest first, 100 kept, and an unread count on the indicator.

**Ideas from OScope.** Its W2.2 notes: the server's roll-up as it is, an icon and a word for each level, the panel beside the rail.

**Out of scope.**

- The jobs (P4.04b′).
- The Logging tab (P4.11).
- The browser's own notifications when the page is hidden; they need the user's leave.

**Try it.** `cargo xtask app`:

- open the indicator's panel: each subsystem, its level and its reasons;
- `simulation.inject` a stage alarm, then move the stage: Fault, and a notice; home it: back, and a notice.

**Done when.**

- The indicator follows the server's roll-up within a second.
- Each kind of notice is raised once, and kept in the history.
- axe passes on the panel in both themes.

**Tests.**

- Units: the levels and their words; the notices' rules and history.
- Specs against a server: a status that changes; a refusal raised; axe on the panel.
- **Broken on purpose:** a level shown by its colour alone: the screen reader's test fails.

**Open questions.** None.

---

## P4.04b′: The jobs

| | |
|---|---|
| Changes | `web/`: `features/jobs/`, `app/` |
| Depends on | P4.04b |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | From the spec's P4.04b, split before its code: code 190 (the jobs 150; their ends as notices 40) · tests 270 (units 130; specs against a server 140) · examples 0 · docs-as-code 0 · glue 0 = **460** (600 at ×1.3). Second, at the split: 805 (code 370 · tests 430 · docs-as-code 5; 1,050 at ×1.3). **Second: 1,120** (1,460 at ×1.3): code 430 · tests 680 · docs-as-code 10; not split |

**Goal.** The instrument's jobs in sight, and each one's end said once.

**Scope.**

- **The jobs (Q6),** in the status panel:
  - those running or queued, with their name, kind, progress and message, and a Cancel;
  - the last ten that ended, with how;
  - a job's log, on asking.

  The jobs come from `jobs.active` and its `changed` event. The list is read again after each event, rather than patched, since one missed event would leave it wrong (OScope's W4.1).
- **Notices,** through P4.02c′'s: a job that ends, succeeded, failed or cancelled, once.

**Ideas from OScope.** Its W4.1 notes: jobs read again, not patched, and their ends as notices.

**Out of scope.** Pausing, resuming and reordering jobs: the server's `jobs` Thing has none of them.

**Try it.** `cargo xtask app`:

- start a z-scan from `#/dev/things`: it shows with its progress; cancel it; a notice says so;
- run one to its end: a notice, and the job among the last ten.

**Done when.**

- A job's progress shows as it goes, and Cancel cancels it on the server.
- Each job's end is raised once, and kept in the history.
- axe passes on the panel with jobs in both themes.

**Tests.**

- Units: the jobs' list read again; each end told once.
- Specs against a server: a job run, followed and cancelled.
- **Broken on purpose:** the jobs' list patched from events instead of read again, with an event dropped by the fake: the test fails.

**Open questions.** None.

---

## P4.05a: The preview client

| | |
|---|---|
| Changes | `web/`: `api/preview/` (the worker), `host/`, `features/live/`, `app/` |
| Depends on | P4.04b′ |
| ADRs | 0040 The preview client |
| Gates | G1, G1w |
| First estimate | From the spec's P4.05a, split before its code: code 440 (the worker: its socket, the header, decoding 200; the page's side: one frame waiting, the acknowledgements, the whole state 120; a 2D canvas 40; the live view 80) · tests 560 (the header and acknowledgements 200; the page's side 160; specs: frames drawn, acknowledged, a hidden page, stale 200) · examples 0 · docs-as-code 0 · glue 0 = **1,000** (1,300 at ×1.3). **Second, the whole: 2,095 (2,725 at ×1.3); split before its code,** WebGL2 and Start and Stop becoming P4.05a′: P4.05a is 1,375 (code 575 · tests 790 · docs-as-code 10; 1,790 at ×1.3) |

**Goal.** The live view in the Control and Live View tab: the camera's frames, drawn as they come, each acknowledged once it is on the screen.

**Scope.**

- **A worker owns the socket,** `/preview/stream` (ADR-0019):
  - it sends the client's whole state with each message: viewport, quality and most frames a second;
  - it reads each frame's 72-byte header (`tetera-acquire`'s `protocol.rs`; a 64-byte one too);
  - it decodes the JPEG with `createImageBitmap`, and hands the bitmap to the page.
- **The page:**
  - holds at most one frame not yet drawn. A newer one replaces it, the old one closed and counted;
  - draws at the next animation frame;
  - acknowledges a frame once it has drawn it.
- **Drawing** on a 2D canvas, the frame fitted to the view; WebGL2 comes with P4.05a′.
- **The viewport** asked for is the view's size in device pixels.
- **What the view shows:**
  - the rate;
  - the server's latency, from the header: exposure to acknowledgement, on its clock alone;
  - the page's own part, from receipt to paint. It is a sum of two durations, each on one clock, the worker's and the page's, never a time from one clock less one from another.
- **Stale:** no frame for three frame gaps, and at least 2 s, and the view says so. A long exposure looks slow, not broken.
- **A hidden page rests:** the worker closes the socket, and opens it again when the page shows. Stopping the live view lets the socket's close go before the worker ends.
- **The tab's view:** the live view and its numbers. Until P4.05a′'s Start, the camera is started from `#/dev/things/camera`.

**Ideas from OScope.** Its ADR-0047:

- the worker owning the socket and decoding;
- one frame waiting, acknowledged after drawing;
- the hidden page resting;
- the worker's end delayed until the socket's close was sent, since a session left open stayed on the server for 15 s.

**Out of scope.**

- WebGL2, a lost context, Start and Stop, and the latency measured (P4.05a′).
- Zoom and pan (P4.05b), and the overlays (P4.05b′ and P4.05b″).
- The camera's and stage's panels (P4.06).

**Try it.** `cargo xtask app`: start the camera from `#/dev/things/camera`, then `#/control`: the simulator's slide at the camera's rate; hide the browser's tab and show it again; stop the camera, and the view says it is stale.

**Done when.**

- In Chromium, on the simulator, frames are drawn at the camera's rate, all but two of them drawn and acknowledged.
- A hidden page closes its session on the server.
- The view says it is stale once the stream stops.

**Tests.**

- The header: each field, both lengths, a wrong magic or format refused.
- The page's side: one frame waiting, replaced and closed; the acknowledgement after drawing; the whole state each time.
- Specs:
  - frames drawn and acknowledged;
  - a hidden page closes the session (the server's `sessions`);
  - stale after the stream stops.
- **Broken on purpose:**
  - acknowledging before drawing: the test of the order fails;
  - the JPEG's length read 4 bytes off: the header's test fails.

**Open questions.** None.

---

## P4.05a′: WebGL2, and Start and Stop

| | |
|---|---|
| Changes | `web/`: `features/live/` |
| Depends on | P4.05a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | From the spec's P4.05a, split before its code: code 200 (drawing with WebGL2 160; the live view's start and stop 40) · tests 80 (specs: a lost context, the latency) · examples 0 · docs-as-code 0 · glue 0 = **280** (365 at ×1.3). Second, at the split: 720 (code 315 · tests 400 · docs-as-code 5; 935 at ×1.3); **again before its code: 976** (code 330 · tests 640 · docs-as-code 5 · glue 1; 1,269 at ×1.3) |

**Goal.** The live view drawn with WebGL2, and the camera started and stopped from its tab.

**Scope.**

- **Drawing:**
  - WebGL2, one textured quad;
  - P4.05a's 2D canvas where WebGL2 isn't there;
  - a lost context made again.
- **Start and Stop** (`camera.start_streaming`, `stop_streaming`), as the camera's `streaming` says.
- **The latency measured** on localhost against the plan's 100 ms (§6.15), outside the specs, as timings under the gate's load are noise.

**Ideas from OScope.** Its ADR-0047: WebGL2 with a canvas fallback, and a lost context made again.

**Out of scope.** Zoom and pan (P4.05b), and the overlays (P4.05b′ and P4.05b″).

**Try it.** `cargo xtask app`, `#/control`: Start, and the simulator's slide at the camera's rate; Stop.

**Done when.**

- WebGL2 draws in Chromium, and the 2D canvas where it is refused.
- A lost context is made again, and the next frame drawn.
- Start and Stop start and stop the camera.
- The latency is under 100 ms on localhost.

**Tests.**

- Units: the renderer chosen; Start and Stop as the camera says.
- Specs: a lost context made again; Start and Stop; axe on the view in both themes.
- **Broken on purpose:** the context's restoring not handled: the spec of the lost context fails.

**Open questions.** None.

---

## P4.05b: Zoom and pan

| | |
|---|---|
| Changes | `tetera-acquire` (each frame's region and the whole frame's size in its header); `tetera-api` (the header filled); `web/`: `api/preview/`, `features/live/` |
| Depends on | P4.05a′ |
| ADRs | 0019 and 0040, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.05b, split before its code: code 350 (the transform 90; zoom and pan, by pointer, wheel and keys 150; the region asked for 90; nearest past one to one 20) · tests 330 (the transform and the region 200; specs 130) · examples 0 · docs-as-code 0 · glue 0 = **680** (885 at ×1.3). **Second, the whole: 2,493 (3,240 at ×1.3); split before its code,** the overlays becoming P4.05b′: P4.05b is 1,118 (code 385 · tests 725 · docs-as-code 8; 1,453 at ×1.3) |

**Goal.** Looking closely at the live view: zoom and pan that ask the camera's stream for just what is shown, at the resolution the screen needs.

**Scope.**

- **Each frame says what it shows:** its header gains the region of the frame it was made from, and the whole frame's size, in the frame's pixels (ADR-0019, amended). A frame made before a zoom took effect is then placed where its region is, not where the view is now. A header without them is read as the whole frame, its size unknown.
- **One transform,** from CSS pixels to device pixels to the frame's. What is drawn over the frame later (P4.05b′) is placed in the frame's pixels.
- **Zoom and pan:**
  - the wheel zooms about the pointer, 1.25 a notch;
  - dragging pans;
  - on the focused view, `+` and `−` zoom about the middle, `0` fits, and `1` shows one frame pixel on one device pixel;
  - the arrows are left for the stage (P4.06);
  - the zoom shown with the view's numbers, 100 % at one to one.
- **The region asked for:** zoomed in, the client asks for the region shown (its state's `roi`), in whole pixels within the frame, at least 16 each way, so it comes at the resolution the screen needs. Fitted, it asks for the whole frame.
- **Past one to one,** pixels are drawn nearest, not smoothed, by WebGL2 and the 2D canvas alike.

**Ideas from OScope.** Its ADR-0049:

- one transform;
- zoom about the pointer;
- the region asked for at native resolution;
- nearest-neighbour past one to one;
- the arrows left for the stage.

**Out of scope.**

- The overlays (P4.05b′ and P4.05b″).
- The region made the camera's own (P4.06).
- False colour; saving a picture.

**Try it.** `#/control`, the camera started:

- zoom into a nucleus with the wheel, and pan;
- `1`, then `0`.

**Done when.**

- Zoomed in, the frames come at the resolution of the region shown.
- A frame is drawn where its region is, while a zoom or pan takes effect.
- Past one to one, the frame's pixels are squares.
- axe passes on the zoomed view.

**Tests.**

- The server: the header's region and the frame's size, written and read; a preview's region, cropped or whole; a header without them.
- The transform: round trips, zoom about a point, fit and one to one, pan held to the frame.
- The region asked for, rounded to whole pixels within the frame.
- Specs: zoom and pan by wheel, drag and keys; the frames' resolution, zoomed; nearest past one to one.
- **Broken on purpose:**
  - zoom about the origin instead of the pointer: the transform's test fails;
  - the region left at the whole frame when zoomed: the spec of the resolution fails.

**Open questions.** None.

---

## P4.05b′: The crosshair and the ROI

| | |
|---|---|
| Changes | `tetera-acquire` (the region the statistics were worked out for); `tetera-api` (the live statistics' region, row and column); `web/`: `features/live/` |
| Depends on | P4.05b |
| ADRs | 0040, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.05b, split before its code: code 170 (the statistics' region on the server 40; the crosshair 40; the ROI 90) · tests 165 (the server's part 60; the ROI's maths 40; specs 65) · examples 0 · docs-as-code 0 · glue 0 = **335** (435 at ×1.3). Second, at P4.05b's split, for all five overlays: 1,375 (code 635 · tests 710 · docs-as-code 8 · glue 22; 1,790 at ×1.3). **Again before its code, the whole: 2,035 (2,646 at ×1.3); split,** the histogram, saturation and the profiles becoming P4.05b″: P4.05b′ is 1,235 (code 570 · tests 660 · docs-as-code 5; 1,606 at ×1.3) |

**Goal.** The overlays' layer and its toolbar over the zoomed and panned view, with the crosshair, and an ROI whose statistics the server works out.

**Scope.**

- **The server's part:**
  - the `preview` Thing gets a writable `statistics_region`: the region whose statistics are worked out, and the row and column of the profiles, in the frame's pixels, each `null` for the server's own: the whole frame, the middle row and column;
  - the server checks it against the camera's frame: the region not empty and inside it, the row and column within it;
  - it applies from the next frame (`LiveStats::set_params`);
  - **the statistics say the region, row and column they were worked out for.** A correction to the spec, made before the code: without it, the app would show the last region's statistics as the new one's for a frame or two. A region set before the frame shrank, as the camera's binning or its own region changes, is clipped to the frame, rather than failing every frame.
- **The overlays' layer:** elements over the canvas, placed in the frame's pixels by P4.05b's transform, so each follows the frame zoomed and panned. The wheel over them still zooms.
- **The toolbar:** a switch for each overlay, under the view. P4.05b″ adds its three.
- **The crosshair** at the frame's centre.
- **The ROI:**
  - switched on, placed in the middle of what is shown, half of it each way;
  - drawn afresh by a drag with Shift held, moved by dragging it, and resized by its corners;
  - by keyboard, the ROI and each of its corners are handles that Tab reaches: the arrows move them a frame pixel, ten with Shift;
  - held inside the frame, and at least 2 × 2 frame pixels, so each colour has a site;
  - written to the server as `statistics_region`, at most every 100 ms;
  - its statistics shown beside the view, each colour's mean, standard deviation, least and greatest, once the server's statistics say they are for it.

**Ideas from OScope.** Its ADR-0049: geometry drawn over the canvas as elements, its handles reached by the keyboard.

**Out of scope.**

- The histogram, saturation and the profiles (P4.05b″).
- The ROI made the camera's own region (P4.06).
- More than one ROI, or one kept when the page reloads.
- False colour.

**Try it.** `#/control`, the camera started:

- switch the crosshair on, and zoom and pan;
- switch the ROI on, move it over the background by its handles, and read its statistics.

**Done when.**

- The ROI's statistics are the server's for that region.
- The crosshair and the ROI follow the frame, zoomed and panned.
- axe passes on the view, its handles and its toolbar.

**Tests.**

- The server: the region set; refused when empty or outside the frame, or with a row or column past it; applied from the next frame; the statistics saying their region; a region clipped to a smaller frame.
- The ROI's maths: drawn, moved and resized, by pointer and keys, and held in the frame.
- Specs: an ROI moved by keyboard, and its statistics the server's; the crosshair and the ROI following a zoom and a pan; axe on the toolbar and the handles in both themes.
- **Broken on purpose:** the ROI not sent to the server: the spec of its statistics fails.

**Open questions.** None.

---

## P4.05b″: The histogram, saturation and the profiles

| | |
|---|---|
| Changes | `web/`: `features/live/` |
| Depends on | P4.05b′ |
| ADRs | 0040, amended |
| Gates | G1, G1w |
| First estimate | From the spec's P4.05b, split before its code: code 220 (the histogram 110, saturation 60, the profiles 50) · tests 165 (the overlays' maths 100; specs 65) · examples 0 · docs-as-code 0 · glue 0 = **385** (500 at ×1.3). Second, at the split: 800 (code 365 · tests 430 · docs-as-code 5; 1,040 at ×1.3). **Again before its code: 1,320** (code 500 · tests 815 · docs-as-code 5; 1,716 at ×1.3), its tests taken at P4.05b′'s measure |

**Goal.** The overlays that read the rest of the live statistics, over the zoomed and panned view.

**Scope.** Each switched from the view's toolbar:

- **The histogram** of three channels, from `preview.statistics`, linear or logarithmic, in a panel over the view's corner.
- **Saturation,** from its 48 × 32 mask, drawn over the frame.
- **The profiles** through a row and a column, drawn along the view's edges, and their lines over the frame:
  - through the crosshair, the frame's middle, until the user picks a point: a click on the frame, or the point's handle moved by the arrows;
  - the point written as `statistics_region`'s row and column, beside the ROI.

**Ideas from OScope.** Its ADR-0049 draws the saturated pixels in the renderer's shader; here, the server's mask is drawn as elements, as the rest of the overlays are.

**Out of scope.**

- False colour.
- Saturation drawn pixel by pixel.

**Try it.** `#/control`, the camera started: switch on each overlay, zoom and pan, and pick a point for the profiles.

**Done when.**

- Each overlay follows the frame, zoomed and panned.
- The profiles are the server's, through the point picked.
- axe passes on the view and its toolbar.

**Tests.**

- The overlays' maths: the histogram's scales, the mask's cells, the profiles.
- Specs: each overlay switched; the profiles' point the server's; axe on the toolbar in both themes.
- **Broken on purpose:** the point not sent to the server: the spec of the profiles fails.

**Open questions.** None.

---

## P4.06a: The camera panel

| | |
|---|---|
| Changes | `tetera-api` (`camera.rs`); `web/`: `features/camera/`, `app/ControlTab.vue` |
| Depends on | P4.05b″ |
| ADRs | 0041, new: controlling the instrument from the app |
| Gates | G1, G1w |
| First estimate | At the split before its code: code 540 (the server's part 140: the configuration observable, a change while streaming, refused during a hardware job; the panel and its fields 400) · tests 570 (the server's 200; units 220; specs 150) · examples 0 · docs-as-code 0 · glue 0 = **1,110** (1,445 at ×1.3) |

**Goal.** The camera set from the Control tab, while it streams, and every page told of a change wherever it was made.

**Scope.**

- **The configuration observable (Q83).** A read-only data property, `configured`, holds the configuration as the camera last took it, kept from the HAL's `Configured` event. A change made by another page, a scan or a workflow reaches every page at once. `config` and its parts still read and write it; teta-wot observes data properties only, so today the app reads them each second.
- **A change while streaming (Q82).**
  - A write to the configuration, or to one of its parts, while the camera streams stops the stream, configures the camera and starts it again into the sink it was streaming to, as a scan's `restore` does. So one write changes a live camera. The page sees a gap of a frame or two.
  - A write while a hardware job runs (the jobs' one-at-a-time kind: a scan, an autofocus, a calibration, a capture, a hardware workflow) is refused, naming the job.
  - Today a write while streaming fails as `busy`, a 500, and one during a job fails the same way or, between its frames, changes the job's own.
- **The camera panel,** in the Control tab's pane:
  - the mode, from the capabilities, each with its size and rate;
  - the bit depth, from the mode's;
  - the binning, from those the camera offers;
  - the exposure, in ms, and the gain, within the capabilities' ranges;
  - the trigger;
  - the white balance, with its reset.

  A refusal shows at its field, in the camera's words, through `useProperty`'s refusal.

**Ideas from OScope.** Its W3.2: the fields' ranges from the camera's capabilities, and a refusal at its field in the camera's words.

**Out of scope.**

- The camera's ROI (P4.06a′).
- Auto exposure and auto white balance: the server has no routine for them yet.
- The preview's look (black, white, gamma), which stays the preview's defaults (P4.11a′).

**Try it.** `cargo xtask app`, the Control tab, streaming: set the exposure; the frames brighten within a second, and a second browser shows the new exposure.

**Done when.**

- A change made on one page, or by a job, shows on every page within a second, with no reading each second.
- A write while streaming takes effect without the user stopping the camera; the stream goes on.
- axe passes on the pane in both themes.

**Tests.**

- **The server's:**
  - a configure tells every observer once;
  - a write while streaming restarts the stream, and a frame with the new exposure follows;
  - a write while a hardware job runs is refused, naming it.
- **Units:** the panel's fields from capabilities; a refusal at its field.
- **Specs against a server:** the exposure changed while streaming, and seen by a second page.
- **Broken on purpose:** the restart around a write taken out: the spec that writes while streaming fails, `busy`.

**Open questions.** None.

---

## P4.06a′: The camera's ROI

| | |
|---|---|
| Changes | `tetera-hal` (a mode's pixel size), `tetera-sim` (the virtual camera's ROI); `web/`: `features/live/` |
| Depends on | P4.06a |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At P4.06a's split: code 200 (the virtual camera's ROI and a mode's pixel size 90; the frame's region made the sensor's 50; *Crop to ROI* and *Whole sensor* 60) · tests 370 (the simulator's 100; units 150; specs 120) · examples 0 · docs-as-code 0 · glue 0 = **570** (740 at ×1.3) |

**Goal.** The live view's ROI made the camera's own, so the camera reads out only that region.

**Scope.**

- **The virtual camera takes an ROI,** in steps of 2 so each region keeps the mosaic's phase: it renders only that part of the sensor, its frames' time shortened with their rows. Today it takes none (`roi_step` is `None`).
- **A mode's pixel size,** µm on the sensor, in the camera's capabilities, for the µm shown without a calibration (Q86, P4.06c′). The virtual camera knows it; the Tucsen's driver gives it in M5.
- **The ROI made the camera's own,** from the live view's ROI (P4.05b′):
  - *Crop to ROI* turns the view's region, in frame pixels, into the camera's, in the mode's pixels before binning. It is offset by the region already set and widened outward to the camera's `roi_step`.
  - *Whole sensor* clears it.
  - The view fits the new frame.

  Both are hidden for a camera that takes no ROI.

**Ideas from OScope.** Its W3.5: an ROI that is the camera's or the statistics', chosen by the user.

**Out of scope.** An ROI drawn on the sensor's own map.

**Try it.** `cargo xtask app`, the Control tab, streaming: draw an ROI, then *Crop to ROI*: the frame becomes that region; then *Whole sensor*.

**Done when.**

- The ROI cropped gives the frame its snapped size, over the pixels the view's ROI covered.
- A cropped frame shows the sample the whole frame showed there.

**Tests.**

- **The simulator's:** a cropped frame against the same region of the whole one, in a frame without noise; ROIs refused off the step or past the sensor.
- **Units:** the frame-to-sensor conversion, across binnings, steps and offsets, as properties.
- **Specs against a server:** a crop and *Whole sensor*.
- **Broken on purpose:** the region's offset left out of the conversion: a second crop, inside the first, lands in the wrong place, and its spec fails.

**Open questions.** None.

---

## P4.06b: The stage panel

| | |
|---|---|
| Changes | `tetera-api` (`stage.rs`, the jobs' hold on the stage); `web/`: `features/stage/`, `app/ControlTab.vue` |
| Depends on | P4.06a′ |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At the split before its code: code 490 (the server's part 120: a jog held by its page, the stage refused during a hardware job; the panel 370) · tests 1,000 (the server's 260; units 460, a stage by hand among them; specs and pictures 195; the mutants' 80) · examples 0 · docs-as-code 0 · glue 0 = **1,490** (1,935 at ×1.3) |

**Goal.** The stage moved to a place, homed and halted from the Control tab, never refused a halt, refused anything else while a job holds it, and never left jogging by a page that has gone.

**Scope.**

- **A jog held by its page (Q84).**
  - `jog{axis, speed, hold_ms}` (500 ms by default). The stage Thing stops a jog not renewed within `hold_ms`.
  - A renewal is `jog` again with the same axis and direction while jogging, no longer refused as busy. Another axis or direction while jogging is still refused: the page stops first.
  - The watchdog is the Thing's, so every stage driver has it. Today a page lost mid-jog leaves the stage running to the end of its travel.
- **The stage refused during a hardware job (Q85).** Moves, jogs and homing are refused while a hardware job runs, naming the job, as the camera's writes are (P4.06a). Halt and the end of a jog are never refused. The camera's check is shared, not copied.
- **The stage panel,** in the Control tab's pane, below the camera's:
  - the position, x, y and z in µm, live from `stage.position`, with the stage's state;
  - an alarm with its reason, and *Home* to clear it;
  - *Move to*: x, y and z, each checked against the axis's travel before anything is sent, saying the range;
  - the speed, with its reset;
  - *Halt*, pinned so that it never scrolls away.

**Ideas from OScope.** Its W3.3: Halt pinned, moves past the limits refused before they are sent, an alarm's reason with a way to clear it. Its tests at real distances, with halt proven by taking its call out.

**Out of scope.**

- Stepping and jogging, by the pad and the keys, and Escape (P4.06b′).
- A diagonal jog, a joystick or a gamepad.
- A list of places, which is a workflow's (`scans.positions`, P4.07c′).

**Try it.** `cargo xtask app`, the Control tab:

- *Move to* 2,500, 2,000: the position counts to it;
- start a long move, then *Halt*: it stops;
- `curl` a jog with a `hold_ms` of 500 and renew it no more: the stage stops within half a second.

**Done when.**

- A move arrives, and Halt stops a move.
- A jog not renewed leaves the stage still within `hold_ms` and a report.
- A move during a scan is refused, naming the scan; a halt is taken.
- axe passes on the pane in both themes.

**Tests.**

- **The server's:**
  - a jog not renewed stops within `hold_ms` and a report period;
  - renewals keep it going, the position still changing; another axis is refused;
  - a move, a jog and homing during a scan are refused, naming it; a halt is taken.

  Each waits for a condition.
- **Units:** the travel's check; the panel from a stage by hand: the position as told, the alarm and Home, *Move to* checked and sent, the speed and its reset, Halt.
- **Specs against a server, at real distances on the real-time simulator:**
  - *Move to* arrives;
  - Halt stops a move;
  - a move during a scan is refused at the panel, naming it.
- **Broken on purpose:**
  - the watchdog taken out: the test of a jog not renewed fails, the stage still jogging;
  - Halt's call taken out: the halt spec fails.

**Open questions.** None.

---

## P4.06b′: Stepping and jogging, by buttons and keys

| | |
|---|---|
| Changes | `web/`: `features/stage/`, `app/ControlTab.vue` |
| Depends on | P4.06b |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At P4.06b's split: code 320 (a press and a hold told apart 90; the step pad 130; the keys 70; strings and icons 30) · tests 740 (units 470; specs and pictures 210; the mutants' 60) · examples 0 · docs-as-code 0 · glue 0 = **1,060** (1,380 at ×1.3) |

**Goal.** The stage stepped and jogged from the Control tab by buttons and keys, and stopped on release or Escape.

**Scope.**

- **A step pad** for x, y and z, with a step chosen from 1, 10, 100 and 1,000 µm (0.5, 5 and 50 µm for z).
- **Pressed and held:**
  - a button or key pressed steps (`move_by`);
  - held past 300 ms, it jogs at the speed, renewed every 200 ms (P4.06b's hold), and stops on release (`stop_jog`).
- **Keys,** in the Control tab, outside a field:
  - the arrows for x and y, and Page Up and Page Down for z;
  - Escape halts.

  The arrows move the stage's axes; with a calibration, as the image shows them (P4.06c″). The live view's own keys (P4.05b) are unchanged.

**Ideas from OScope.** Its W3.3: hold-to-jog, and Halt on Escape.

**Out of scope.** A diagonal jog, a joystick or a gamepad.

**Try it.** `cargo xtask app`, the Control tab:

- hold the right arrow: the stage jogs, the frames move, and it stops on release;
- press it: the stage steps by the step chosen;
- start a long move, then Escape: it halts;
- close the page mid-jog: the stage stops within half a second.

**Done when.**

- A held key jogs and stops on release; a press steps.
- Escape stops a move.
- The pad is reached by keyboard, and axe passes on it in both themes.

**Tests.**

- **Units:** a press and a hold told apart, on a clock by hand; the renewals while held; the steps; the keys, and none inside a field.
- **Specs against a server, at real distances on the real-time simulator:**
  - a pressed button steps;
  - a held arrow jogs and stops on release;
  - Escape halts a move;
  - a page closed mid-jog leaves the stage still within half a second.
- **Broken on purpose:** the renewals taken out: the held arrow's jog stops while held, and its spec fails.

**Open questions.** None.

---

## P4.06c: The objective and the light

| | |
|---|---|
| Changes | `tetera-api` (`objective.rs`, `illumination.rs`); `web/`: `features/optics/`, `features/camera/`, `features/stage/`, `app/ControlTab.vue` |
| Depends on | P4.06b′ |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At the split before its code: code 470 (the server's part 100: the objective and the light observable, and refused during a hardware job; the panels 270; the controls greyed during a job 60; strings 40) · tests 940 (the server's 200; units 480; specs and pictures 200; the mutants' 60) · examples 0 · docs-as-code 0 · glue 0 = **1,410** (1,835 at ×1.3) |

**Goal.** The objective and the light set from the Control tab, every page told of a change at once, and every control greyed, naming the job, while a hardware job holds the instrument.

**Scope.**

- **Observable (Q83):** read-only data properties, `objective.current` and `illumination.state`, kept from the HAL's events, so every page sees a change at once. The functional properties still read and write them.
- **Refused during a hardware job (Q85),** as the stage is, naming the job, by the check the camera and the stage share.
- **The objective panel:** the catalogue, each with its magnification and numerical aperture; the one fitted, chosen by the user, who swaps objectives by hand; and *None fitted*.
- **The light panel:** on and off; the intensity, 0 to 100 %; and the colour temperature within the channel's range, when it has one.
- **Controls greyed while a hardware job runs,** with its name, from `jobs.active`: the camera's, the stage's, the objective's and the light's. *Halt* never is.

**Ideas from OScope.** P4.06a's, from its W3.2: each control writes its own property, and a refusal shows at it, in the server's words.

**Out of scope.** µm in the live view, the scale bar and the cursor's place (P4.06c′); centring by double-click (P4.06c″).

**Try it.** `cargo xtask app`, the Control tab:

- fit 10× instead of 20×: another page shows it at once;
- turn the light down: the frames darken;
- start a scan from `#/dev/things`: the controls grey, naming it, and come back as it ends.

**Done when.**

- The objective and the light reach every page at once.
- Their writes are refused during a hardware job, naming it.
- The controls are greyed, named, while a scan runs.

**Tests.**

- **The server's:** a change made through the HAL told on the sockets; each write refused while a hardware job runs, naming it, and taken after.
- **Units:** the panels over a server by hand: the catalogue, *None fitted*, the light's fields by the channel's capabilities, a refusal at its control; the controls greyed, named.
- **Specs against a server:**
  - the objective fitted on one page shown on another;
  - the light changed during a scan refused, naming it;
  - the controls greyed during a scan.
- **Broken on purpose:** the server's refusal during a job taken out: the spec that changes the light during a scan fails, the change accepted.

**Open questions.** None.

---

## P4.06c′: µm in the live view

| | |
|---|---|
| Changes | `web/`: `features/live/`, `app/ControlTab.vue` |
| Depends on | P4.06c |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At P4.06c′'s split before its code: code 335 (a frame pixel's size, the calibration's or nominal and said so, read again as the objective changes, 120; the scale bar 110; the cursor's place 80; strings 25) · tests 700 (units 330; the camera's world with the objective and the calibration, and the calibration's description recorded, 180; specs and pictures 150; the mutants' 40) · examples 0 · docs-as-code 0 · glue 0 = **1,035** (1,345 at ×1.3) |

**Goal.** The live view in µm: a scale bar, and the cursor's place.

**Scope.**

- **A frame pixel's size (Q86):**
  - the calibration's when there is one for the objective fitted (`calibration.current.geometry`), its sensor pixel, unbinned, times the first mode's width over the mode's and times the binning, as the workflows take it;
  - otherwise nominal, the first mode's pitch over the objective's magnification, the same way, and marked *nominal*;
  - none without an objective, or without the sensor's pitch.

  `calibration.current` is read, not observed: it is read again when the objective changes and when a hardware job, a calibration among them, ends.
- **A scale bar** over the view, its length 1, 2 or 5 × 10ⁿ µm, the shortest at least 60 px on the screen, following the zoom.
- **The cursor's place,** among the view's readings: in frame pixels, and in µm from the frame's middle.
- **A change of objective,** or of the mode or the binning, rescales every µm shown.

**Ideas from OScope.** Its W3.4: every µm rescaled with the objective.

**Out of scope.** Centring by double-click, and the arrows as the image shows them (P4.06c″).

**Try it.** `cargo xtask app`, the Control tab: fit 10× instead of 20×, and the scale bar's µm double; bin 2 × 2, and they double again.

**Done when.**

- The scale bar and the cursor's µm are right for the calibration, or nominal and said so.
- A change of objective, mode or binning rescales them at once.

**Tests.**

- **Units:** the scale bar's lengths; a frame pixel nominal and calibrated, in each mode and binning; the cursor's place.
- **Specs against a server:** the objective changed rescales the scale bar; binned, it doubles.
- **Broken on purpose:** a frame pixel's size taken without the binning: the scale bar's spec, binned, fails.

**Open questions.** None.

---

## P4.06c″: Centring, the arrows by the image, and Checkpoint E

| | |
|---|---|
| Changes | `web/`: `features/live/`, `features/stage/`; `docs/m4/manual-tests.md` |
| Depends on | P4.06c′ |
| ADRs | 0041 |
| Gates | G1, G1w |
| First estimate | At P4.06c′'s split before its code: code 215 (centring by double-click 100; the arrows and keys as the image shows them 100; strings 15) · tests 440 (units 290; specs and pictures 130; the mutants' 20) · examples 0 · docs-as-code 0 · glue 0 = **655** (850 at ×1.3) |

**Goal.** A point centred by a double-click, the arrows moving as the image shows them, and the instrument's control complete: Checkpoint E.

**Scope.**

- **Centring by double-click,** with a calibration's `camera_to_stage`: the point's offset from the frame's middle, in frame pixels, taken to the sensor's, unbinned, by the mode and the binning, and through the matrix to the stage's, `M · p`, as the SDK's `to_stage` takes it; the stage moves by it, so the point comes to the frame's middle. Without a calibration, a notice says a pixel size calibration is needed (P4.11b).
- **The arrows as the image shows them,** with a calibration: the pad's four ways and the arrow keys go right, left, up and down in the image, a step by `move_by` along the image's way exactly, a jog along the stage's axis nearest it, as the stage jogs along one axis only. Without one, they move the stage's axes, as now.
- **Checkpoint E,** the owner's: an entry in `docs/m4/manual-tests.md`, control and the live view together, from a fresh start.

**Ideas from OScope.** Its W3.3: double-click to centre through the calibration, saying what is missing without one; and its tests of centring within the calibration's error.

**Out of scope.** Checking an objective against the catalogue by imaging a target: the calibration's (P4.11b).

**Try it.** `cargo xtask app`, the Control tab: calibrate the pixel size from `#/dev/things` (P4.11b's wizard later), then double-click a feature: it comes to the middle; press the right arrow, and the view moves right.

**Done when.**

- A double-click centres a point within the calibration's error.
- With a calibration, the arrows move the view as the image shows them.
- Checkpoint E's entry is written, and run by the agent once.

**Tests.**

- **Units:** centring's offsets through a rotation, a mode and a binning; the image's ways, and the axis nearest each.
- **Specs against a server:** a double-click centres within the calibration's error, the calibration made on the simulator first, the move checked against the simulator's truths; with it, a step of the right arrow moves the stage along the image's rows.
- **Broken on purpose:** centring's offset taken without the binning: the centring spec, in a binned mode, fails.

**Open questions.** None.

---

## P4.07a: The scan's form

| | |
|---|---|
| Changes | `web/`: `features/scan/`, `api/`, `ui/`; `tetera-workflows` (a plan's size bounded) |
| Depends on | P4.06c″ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split before its code: code 500 (the form's patterns, defaults, what is wrong with them, and the request they make 130; its store, and the plan asked 120; the fields and *Here* 200; the estimate's line 15; strings 35) · tests 980 (units 620; the scan's world by hand 140; specs and pictures 180; the mutants' 40) · examples 0 · docs-as-code 0 · glue 0 = **1,480** (1,925 at ×1.3) |

**Goal.** A scan set up in the Scan tab, and what it will take said, before anything moves.

**Scope.**

- **The form:**
  - the pattern: an area (the snake), a z range or planes around here;
  - **an area:**
    - its corners, typed or taken from where the stage is (*Here*);
    - the overlap, in %;
    - when to autofocus: never, at the first tile, or every *n* tiles;
  - **a z range:** from, to and the step, each end typed or *Here*;
  - **planes around here:** how many, and the step;
  - **every scan:** the settle, in ms; the exposure, the live view's by default.
- **Kept in a store,** so it and its plan are as they were left when the tab is come back to.
- **The plan:** `scan.preview`, asked as the tab opens, and again 300 ms after the last change to what it is made from: the form, where the stage is, the objective, its pixel size and the live view's exposure; only the latest's answer is kept. Nothing is asked while a field is refused.
- **A plan holds at most 100,000 positions:** asked for as it is typed, one of more is refused by the server before it is made.
- **What it will take:** its tiles or planes, and its time. A refusal, as for a position outside the travel or no objective fitted, in the server's words.

**Ideas from OScope.** Its W5.1: estimates before anything moves. Its lesson: whole-workflow tests found the plan no longer asked after the tab was left.

**Out of scope.**

- The plan drawn (P4.07a′); the project, the dataset's name, and the warnings (P4.07a″).
- Running the scan (P4.07b).

**Try it.** `cargo xtask app`, the Scan tab: set an area from *Here* and a corner typed, and the tiles and the time follow each change.

**Done when.**

- The tiles and the time are the server's plan for what the form says.
- The plan follows every change, including one made after leaving the tab and coming back.
- A request the server refuses says why.
- axe passes on the tab in both themes.

**Tests.**

- **Units:** the request each pattern makes; what is wrong with a form; the plan asked after the last change only, and a late answer to an earlier one let be.
- **Specs against a server:** an area, a z range and planes around here, each against `scan.preview`; a corner outside the travel refused.
- **Broken on purpose:** the plan not asked again on coming back to the tab: the spec that leaves and returns fails.

**Open questions.** None.

---

## P4.07a′: The plan's map

| | |
|---|---|
| Changes | `tetera-workflows` and `tetera-api` (a scan's progress); `web/`: `features/scan/` |
| Depends on | P4.07a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At P4.07a's split before its code: code 360 (a tile's place in the scan's progress 50; the map's scale 70; the map 160; the z pattern's ruler 60; strings 20) · tests 700 (the server's 60; units 400; specs and pictures 200; the mutants' 40) · examples 0 · docs-as-code 0 · glue 0 = **1,060** (1,380 at ×1.3) |

**Goal.** A scan's plan seen before anything moves.

**Scope.**

- **Drawn as a map** in stage µm: the travel's extent; each tile, the field's size, in its order, with the path between them; and the stage and its field now.
- **A z pattern as a ruler** of planes, and where the stage's z is.
- **A tile's place in the progress:** `ScanProgress` gains `tile{index, of, planned}` beside its message, so the app needn't parse `"tile i of n"` (P4.07b fills the map with it).

**Ideas from OScope.** Its W5.1: the plan's tiles drawn in their order before anything moves.

**Out of scope.**

- The tiles filled as they are taken (P4.07b).
- An overview image under the map, and regions drawn on it: a workflow's (`histo.overview`, P4.07c′).

**Try it.** `cargo xtask app`, the Scan tab: set an area of 3 × 2 tiles; the map shows six tiles and their path, and the stage.

**Done when.**

- The map's tiles are the server's plan, in its order.
- A scan's progress says which tile it is at.
- axe passes on the tab with its map in both themes.

**Tests.**

- **The server's:** each tile's place told, and kept through an autofocus and a pause.
- **Units:** the map's scale; the tiles, the path and the stage drawn; the ruler.
- **Specs against a server:** a snake's map against `scan.preview`'s positions; a z range's ruler.
- **Broken on purpose:** the path drawn row by row, not in the plan's order: the map's spec fails.

**Open questions.** None.

---

## P4.07a″: The project, and the plan's warnings

| | |
|---|---|
| Changes | `web/`: `features/scan/` |
| Depends on | P4.07a′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At P4.07a's split before its code: code 240 (the project, chosen or made, 100; the dataset's name 20; the bytes, and the disk's free 50; the warnings 50; strings 20) · tests 490 (units 320; specs and pictures 140; the mutants' 30) · examples 0 · docs-as-code 0 · glue 0 = **730** (950 at ×1.3) |

**Goal.** Where a scan goes chosen, and what may spoil it said, before it is run.

**Scope.**

- **The project,** chosen or made (*New project…*, `datasets.create_project`), and **the dataset's name,** by default the date and time.
- **The bytes,** before compression: each tile the whole sensor's pixels, 2 bytes each.
- **The warnings:**
  - no objective fitted;
  - a nominal pixel size, which makes the overlap uncertain;
  - less free disk than the scan needs, from `system.disks`.

**Ideas from OScope.** Its W5.1: warnings for limits, no calibration and disk.

**Out of scope.** Running the scan (P4.07b).

**Try it.** `cargo xtask app`, the Scan tab: make a project; remove the objective, and the tab says a scan needs one.

**Done when.**

- A project can be chosen and made from the tab.
- Each warning shows when its cause does, and goes with it.

**Tests.**

- **Units:** the bytes; each warning with its cause and without; a project's name refused in the server's words.
- **Specs against a server:** a project made and chosen; the nominal pixel size's warning gone once it is calibrated.
- **Broken on purpose:** the free disk read from the scratch folder's: the disk's warning's unit fails.

**Open questions.** None.

---

## P4.07b: A scan run

| | |
|---|---|
| Changes | `web/`: `features/scan/`, `app/router.ts`; `tetera-workflows` and `tetera-api` (the running scan's plan) |
| Depends on | P4.07a″ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split before its code: code 505 (the running scan's plan in the server 35; the run, its states from what the server tells 70; its store, started, followed, paused and cancelled 110; its line, buttons and end 130; the map and the ruler filled 60; the tab, the form held and the route 65; strings 35) · tests 755 (the server's 25; the scan's world 60; units 380; specs and pictures 250; the mutants' 40) · examples 0 · docs-as-code 0 · glue 0 = **1,260** (1,640 at ×1.3) |

**Goal.** A scan run from the Scan tab and followed tile by tile.

**Scope.**

- **Start:** `scan.scan`, a job, followed by `scan.running`; into the project chosen, none chosen said at its field; a dataset left nameless given the date and time (P4.07a″'s form). One behind another hardware job says it waits for its turn.
- **The running scan's plan,** `scan.plan`, so a page loaded again in the middle of a scan, or another page, draws it and follows it too.
- **On the map,** and on a z pattern's ruler:
  - each tile filled as it is taken;
  - the next one marked;
  - a fault shown at its tile, with the job's error.
- **Pause and Resume** (`scan.pause`, `scan.resume`), and **Cancel** (`jobs.cancel`), which keeps the tiles taken.
- **At the end:** the tiles, the time and the dataset, with *Open in the Gallery* (`#/gallery/…`, P4.08a″).
- **The form waits while a scan runs,** and no plan is asked for, as the stage moves from tile to tile.

**Ideas from OScope.** Its W5.2: tiles turned as they are taken and the next marked; pause holding the stage; cancel keeping what was taken; a fault at its tile; at the end, the dataset.

**Out of scope.** Autofocus from the Control tab (P4.07b′); stitching at the end: a workflow's (`stitch.mosaic`, P4.07c′).

**Try it.** `cargo xtask app`:

- the Scan tab, a z range of three planes: start it, the planes fill, then *Open in the Gallery*;
- a snake: pause it, see it hold, resume, then cancel.

**Done when.**

- A scan's tiles fill as they are taken, and its end links to its dataset.
- Pause holds the stage, no tile taken while paused, and Cancel keeps those taken.
- A page loaded again in the middle of a scan shows it, and can pause and cancel it.

**Tests.**

- **The server's:** the running scan's plan told while it runs, and none after.
- **Units,** driven by recorded progress: the tiles' states; a fault at its tile.
- **Specs against a server:**
  - a z range of three planes runs to its end;
  - a snake paused holds, the page loaded again, then resumes, then is cancelled with its tiles kept.
- **Broken on purpose:** Pause sending `resume`: the hold's spec fails.

**Open questions.** None.

---

## P4.07b′: Autofocus, and its curve

| | |
|---|---|
| Changes | `web/`: `features/focus/`, `app/ControlTab.vue` |
| Depends on | P4.07b |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At P4.07b's split before its code: code 250 (the panel, its job run and followed 110; the curve 110; strings 30) · tests 420 (units 260; specs and pictures 130; the mutants' 30) · examples 0 · docs-as-code 0 · glue 0 = **670** (870 at ×1.3) |

**Goal.** Autofocus run from the Control tab, with its curve.

**Scope.**

- The measure and the range, then `autofocus.autofocus`, a job.
- Its curve, each sweep's values against z, drawn as an SVG chart with the focus found marked, or why none was.

**Ideas from OScope.** Its W3.7: autofocus as a job, with its curve.

**Out of scope.** Autofocus within a scan, which the scan's form asks for (P4.07a).

**Try it.** `cargo xtask app`, the Control tab, some 5 µm out of focus: autofocus, and its curve.

**Done when.** Autofocus from near focus lands within a depth of field of the simulator's focus, and shows its curve.

**Tests.**

- **Units:** the curve's scale and its marks; a search that found none.
- **Specs against a server:** autofocus within a depth of field of the truth; none found over bare glass, and why.
- **Broken on purpose:** the coarse sweep's points drawn in the order taken as one line with the fine's: the curve's unit fails.

**Open questions.** None.

---

## P4.07b″: Halt ends the job

| | |
|---|---|
| Changes | `crates/tetera-jobs`, `crates/tetera-api` (the stage Thing), `crates/tetera-workflows` (the scan); `web/`: `app/strings/en.ts`, `e2e/` |
| Depends on | P4.07b′ |
| ADRs | [ADR-0041](../adr/0041-controlling-the-instrument-from-the-app.md), decision 13 |
| Gates | G1, G1w |
| First estimate | Added after P4.07b′, whose manual run found it: code 90 (the jobs' cancel 25; the halt and its watch 45; the scan's look 10; the words 10) · tests 270 (the jobs' 45; the stage Thing's 130; the scan's 30; the spec 35; the mutants' 30) · examples 0 · docs-as-code 0 · glue 0 = **360** (470 at ×1.3) |

**Goal.** After a halt, nothing asked for before it moves the stage.

**Scope.**

- `stage.halt` stops the stage and cancels the hardware jobs, the one running and those waiting behind it, which would move it next.
- A move that the running job starts before it hears its cancel is stopped as it starts.
- A scan halted on its way to a tile takes no frame where it stopped.
- The Control tab says what Halt does while a job runs.

**Out of scope.** A scan paused by a halt, rather than cancelled, and resumed from it.

**Try it.** `cargo xtask app`, the Control tab: *Autofocus*, then Escape.

**Done when.** A halt during an autofocus or a scan leaves the stage where it stopped.

**Tests.**

- **The server's:** an autofocus halted ends cancelled, the stage where the halt left it; a job waiting behind it never starts; a job that moves the stage after the halt has it stopped; a scan halted keeps only tiles at their places; compute jobs go on.
- **Specs against a server:** Escape in an autofocus's sweep.
- **Broken on purpose:** the jobs not cancelled: the stage Thing's tests and the spec fail.

**Open questions.** None.

---

## P4.07c: A form from a schema

| | |
|---|---|
| Changes | `web/`: `ui/schema/`, `features/dev/` |
| Depends on | P4.07b″ |
| ADRs | 0038, amended: a form from a schema |
| Gates | G1, G1w |
| First estimate | With P4.07c′: code 600, tests 650 = 1,250 (1,625 at ×1.3). At its split before its code: code 500 (a schema read into fields, its values and what they lack 190; its drawing 230; the developers' page 40; strings 40) · tests 690 (the schemas recorded 20; units 440; specs and pictures 180; the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **1,190** (1,550 at ×1.3) |

**Goal.** Any schema the extensions give drawn as a form, and filled into a value the server accepts.

**Scope.**

- **A form from a JSON Schema (Q87),** in `ui/schema/`, for the schemas schemars and Tetera's Python make:
  - an object's properties: those required first, in the order `required` has, which is the order they were declared in, where schemars sorts the properties by name; the rest under *More settings*;
  - a boolean, as a switch;
  - an integer or a number, with its minimum, maximum and default;
  - a string, and an `enum`, or a `oneOf` of constants, as a chooser;
  - a value that may be null, or be left out, with *Unset*;
  - a `oneOf` of objects tagged by a constant property, as a choice of tag and then that object's fields;
  - an array, as a list with add, remove and move;
  - a fixed array of numbers, as that many fields;
  - `$ref` into `$defs`, what stands beside it kept;
  - descriptions as hints, and labels from titles or names, a name's unit said as one.

  Anything else is edited as JSON text.
- **What it lacks** is said at each field, and takes the focus to the first.
- **A refusal from the server** is shown at the field it names, else above the form.
- **The developers' page** draws each recorded schema, and the value its form makes.

**Ideas from OScope.** Its W5.1: patterns from extensions, each with a form from its schema.

**Out of scope.** Running anything (P4.07c′). Widgets an extension asks for by name; units beyond names and descriptions; the schema's hints for order. The schemas carry none today.

**Try it.** `cargo xtask app`, `#/dev/gallery/schemas`: choose `scans.raster`, and fill it.

**Done when.**

- Every workflow's and panel's schema in the repository's extensions renders, with nothing in it edited as JSON text, and its defaults make a value that has all it needs once the required fields are filled.
- axe passes on a form of every kind of field, in both themes.

**Tests.**

- **Units:** the renderer over every schema in the repository's extensions, recorded as fixtures; defaults to a value and back; each kind of field; what is lacking; where a refusal goes, over the server's own words.
- **Specs:** a form of every kind of field filled by keyboard, and axe.
- **Broken on purpose:** `$ref` left unresolved: the test over `scans.raster`'s schema fails.

**Open questions.** None.

---

## P4.07c′: The extensions' workflows and panels

| | |
|---|---|
| Changes | `web/`: `features/workflows/`, `features/scan/`, `app/`; `xtask/`: the fixture the specs run |
| Depends on | P4.07c |
| ADRs | — |
| Gates | G1, G1w, and G2, as the gate's code changes |
| First estimate | At P4.07c's split: code 460 (what can be run, and its run followed 150; its form, buttons and result 200; the tab's choice 60; strings 50) · tests 660 (units 400; specs and pictures 210; the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **1,120** (1,460 at ×1.3) |

**Goal.** Any extension's workflow run from the Scan tab.

**Scope.**

- **The workflows,** in the Scan tab, beside Tetera's own scan: the catalogue, each with its summary and extension; the chosen one's form; *Run*, a job followed there and in the jobs panel; and its result, with a link to each dataset it made.
- **The extensions' panels** for the Scan tab, their forms drawn by the same renderer and pressed through `extensions.act`.
- The server's check is the last word: `workflows.run` checks the parameters before making the job, and its refusal is shown at the field it names, else above the form.

**Ideas from OScope.** Its W5.1, as P4.07c.

**Out of scope.** A panel's artifacts drawn (P4.10). Panels for the other tabs, with their tabs.

**Try it.** `cargo xtask app` with the first-party extensions installed: the Scan tab, `scans.raster`, set its area and its autofocus (a `oneOf`), and run it.

**Done when.**

- Every workflow in the repository's extensions is offered, and runs from its form.
- A refusal shows at its field.

**Tests.**

- **Units:** the choice, the form kept, refusals, the run followed to each end, a panel's buttons.
- **Specs against a server:** an extension's workflow, with a `oneOf`, run from its form, and its dataset's link.
- **Broken on purpose:** the parameters sent without what was typed: the spec fails.

**Open questions.** None.

---

## P4.08a: The datasets, kept current

| | |
|---|---|
| Changes | `tetera-store`, `tetera-api` (`datasets.rs`, and the examples that read a dataset's frames) |
| Depends on | P4.07c′ |
| ADRs | 0021, amended: datasets and projects changed, and told |
| Gates | G1, G1w |
| First estimate | With P4.08a′ and P4.08a″: code 700, tests 700 = 1,400 (1,820 at ×1.3). At its split before its code: code 360 (each change told 45; a dataset renamed 40, a project 70, and deleted 40; the counts 10; frames by the page 25; the Thing's event and actions 130) · tests 440 (the store's 230; the Thing's 170; the mutants' 40) · examples 30 · docs-as-code 0 · glue 0 = **830** (1,080 at ×1.3) |

**Goal.** What the Gallery needs of the server: each change told, projects and datasets renamed, projects deleted, and a long scan's details sent without its thousands of frames.

**Scope.**

- **`datasets` gains a `changed` event,** for each change to what the store has, whoever made it: a project made, renamed or deleted; a dataset made (it is told of once it is complete, as only then is it listed), renamed or deleted; and its files, as an export or an artifact is added. It says what changed, not the new lists: a page reads those again.
- **`rename(id, name)`,** a dataset or a result: in the index, its `metadata.json`, and its image's OME-NGFF metadata, which other tools show.
- **`rename_project(id, name)`:** its folder too, as ADR-0021 names folders for people. Refused while a job runs or waits, as it may hold a path in the folder, or the project's name. Cut short by a crash, it is finished as the store next opens.
- **`delete_project(id)`,** with its datasets: refused while one of them is being written. A file in its folder that isn't Tetera's is left, with the folder.
- **`get(id)` without each frame's metadata,** names and values, and **`frames(id, from, count)`** for them, a page at a time.
- **Each project's count of datasets,** with the project.

**Ideas from OScope.** Its W6.1: cards kept current by an event.

**Out of scope.** The Gallery (P4.08a′, P4.08a″). A trash (Q90). Moving a dataset to another project.

**Try it.** `cargo xtask app`, `#/dev/things/datasets`: make a project, capture into it, rename it, page through its frames, and delete it, with `changed` followed.

**Done when.**

- Each change is told, once, by whichever page or job it was made.
- A scan of a thousand frames is got in well under a second, and its answer doesn't grow with its frames.
- A project renamed has its folder renamed, and every dataset of its opens as before, through a crash in the middle too.

**Tests.**

- **The store's:** an event for each change; a dataset's new name in all three places; a project renamed, refused, and finished after a crash at each step; a project deleted with its datasets and their results, refused while one is written, and a stranger's file left.
- **The Thing's:** the event over HTTP; `get` without frames, and the pages of `frames`, first, last and past the end; a project's renaming refused while a job runs.
- **Broken on purpose:** the finishing of a renaming cut short taken out: its test fails.

**Open questions.** None.

---

## P4.08a′: Projects and their datasets

| | |
|---|---|
| Changes | `web/`: `features/gallery/`, `app/` |
| Depends on | P4.08a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.08a: code 520 (the route and what is read 90; the projects' pane 120; the cards, their grid, search and sort 220; dates and sizes 50; strings 40) · tests 650 (units 380; specs and pictures 220; the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **1,170** (1,520 at ×1.3). Second: code 660 · tests 770 = **1,430** (1,860 at ×1.3) |

**Goal.** The Gallery's projects, and the chosen one's datasets as cards, kept current.

**Scope.**

- **The projects in the pane,** each with its count, and *New project*.
- **The chosen project's datasets as cards:** the thumbnail, the name, the kind, the frames, the size and the date. A result isn't among them: it is with the dataset it came from (P4.08a″).
- **Search** by name and kind, and **sort** by newest, name or size.
- **The grid by keyboard:** one Tab stop, moved along by the arrows, Home and End; Enter to open.
- **An empty state,** and the cards' places held while they load.
- **The lists are read again after each `changed`,** never patched (as the jobs are, P4.04b′).

**Ideas from OScope.** Its W6.1: cards kept current by an event, search and sort, the grid by keyboard, and an empty state. Its lesson: a project list answered out of order, found only by reading the trace.

**Out of scope.** A dataset's details, renaming and deleting (P4.08a″). Tags.

**Try it.** `cargo xtask app`: capture from `#/dev/things`; its card appears in the Gallery without a reload.

**Done when.**

- A dataset made anywhere appears on every page's Gallery.
- axe passes on the cards, in both themes.

**Tests.**

- **Units:** the grid by keyboard; search and sort; answers out of order.
- **Specs against a server:** a capture made by another page appears; a project made, chosen, and searched by keyboard alone.
- **Broken on purpose:** the cards patched from the event instead of read again, with an event dropped by a fake: the unit test fails.

**Open questions.** None.

---

## P4.08a″: A dataset's details

| | |
|---|---|
| Changes | `web/`: `features/gallery/` |
| Depends on | P4.08a′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.08a: code 600 (the spec and the instrument 130; the frames by the page 110; the files and the artifacts 90; the results and their provenance 110; renaming 60; deleting 100) · tests 650 (units 360; specs and pictures 240; the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **1,250** (1,625 at ×1.3) |

**Goal.** Everything the server knows of a dataset, on one page, and the dataset and its project renamed and deleted.

**Scope.**

- **A dataset's details,** at `#/gallery/<dataset>`:
  - the spec: size, format, pixel size, frames, z step and interval;
  - the instrument as it was: the camera, the objective, the light, and the scan's request;
  - each frame's metadata, a page at a time;
  - the files, each to download;
  - the artifacts, each with its kind and maker;
  - its results, each marked with its recipe and the output it holds;
  - for a result, its provenance: the recipe as it ran, each node's version, its inputs and its key, with a link to its source.
- **Rename,** in place: a dataset, and a project.
- **Delete (Q90),** after a dialog that lists what goes: the dataset, and each of its results; or a project, and each of its datasets. By the Delete key on a card too.

**Ideas from OScope.** Its W6.2: a record's metadata and a result's provenance. Its W6.1: deletion that lists what would go.

**Out of scope.** The viewer (P4.08b′); import and export (P4.08c); a trash.

**Try it.** `cargo xtask app`: open a card; rename it; delete it.

**Done when.**

- A scan of a thousand frames opens its details in under a second.
- Delete lists what goes, and takes it.
- axe passes on the details and the dialogs, in both themes.

**Tests.**

- **Units:** each part of the details, for a capture, a scan, a stack and a result; renaming refused; what a deletion lists.
- **Specs against a server:** rename; delete with its results; a scan's frames by the page.
- **Broken on purpose:** the dialog without the results: the spec fails.

**Open questions.** None.

---

## P4.08b: Frames as deep zoom

| | |
|---|---|
| Changes | `tetera-workflows` (`develop.rs`, a saved frame developed), `tetera-api` (`zoom/`: frames kept, labels coloured, their routes), `tetera-store` (an image artifact read by regions) |
| Depends on | P4.08a″ |
| ADRs | 0042, new: the viewers |
| Gates | G1, G1w |
| First estimate | At its split from P4.08b: code 910 · tests 800 (with the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **1,710**; the code and its units were drafted by then |

**Goal.** What the viewer needs of the server: any frame of any dataset as deep zoom, and a label image as colours to lie over one.

**Scope.**

- **A frame as deep zoom (Q88).**
  - `/api/v1/datasets/{id}/frames/{n}/image.dzi` and its tiles.
  - A raw frame is developed through `raw-to-colour` with its own calibration, on first asking; what the calibration lacks is left out.
  - It is kept with its levels in scratch under a budget (2 GiB by default), the least used going first.
  - The look (black, white, gamma) as the pyramids' route takes it.
- **One at a time,** and a request given up while it waits is never developed.
- **An image artifact** by the pyramids' route, and **its labels coloured,** each label its own colour and nothing where there is none, in PNG.

**Ideas from OScope.** Its ADR-0050: a tile with nothing in it is transparent.

**Out of scope.** The viewer itself (P4.08b′); floats, which no dataset keeps.

**Try it.** `cargo xtask app`, a capture, then `http://127.0.0.1:8310/api/v1/datasets/<id>/frames/0/image_files/0/0_0.jpg`, or the DZI file in any viewer that reads Deep Zoom.

**Done when.**

- Any frame of any dataset is served as deep zoom.
- The frames kept stay within their budget.

**Tests.**

- A frame's description gives its size; a tile's pixels equal the frame developed, within JPEG's error.
- Each part of the calibration there and not, against the arithmetic by hand.
- The budget evicts the least used, and its file with it.
- Labels: each its colour at every level, never a mean.
- **Broken on purpose:** the budget's check taken out: the eviction test fails.

**Open questions.** None.

---

## P4.08b′: The viewer

| | |
|---|---|
| Changes | `web/`: `features/viewer/`, `features/gallery/`, `api/media.ts`, `ui/` (a slider and a scale bar); `package.json` (OpenSeadragon) |
| Depends on | P4.08b |
| ADRs | 0042, amended: the viewer |
| Gates | G1, G1w, G2 (the lock) |
| First estimate | At its split from the whole, with its code drafted: code 915 (the library wrapped, and its keys 365; the page, its frame, slider and facts 250; a slider, a scale bar and the scale's arithmetic in `ui/` 125; the reading moved to `api/` 90; the media's addresses 34; the route 16; strings 22; the ways in 13) · tests 560 (units of the page and the wrapper 320, with the library stood in for; specs and pictures 190; the mutants' 50) · examples 0 · docs-as-code 0 · glue 15 = **1,490** (1,940 at ×1.3) |

**Goal.** Any dataset's frames viewed in deep zoom, a stack's planes one after another.

**Scope.**

- **The viewer,** OpenSeadragon (approved by the owner, 2026-12-11), version at least two weeks old:
  - wrapped in one component, with an ESLint rule keeping its import there;
  - tile URLs from `api/media.ts`, fetched through the app's client so that a frame left stops its tiles;
  - its own buttons off;
  - the navigator on;
  - the cursor in µm, and a scale bar, from the dataset's pixel size;
  - keys: +, −, 0 and the arrows.
- **A stack or a series:**
  - a slider through its frames, with z in µm for a stack;
  - the previous and next frames by Page Up and Page Down;
  - the neighbours' descriptions read ahead.
- **The ways in:** a dataset's *View*, and each frame's number in its table.

**Ideas from OScope.** Its ADR-0050:

- one component wraps the library;
- the caller gives the tiles;
- a changed image is loaded beside the old, which stays until the new one's tiles come.

Its W6.4: a navigator, the µm readout, and a stack's slider.

**Out of scope.** What lies over a frame, and a picture by itself (P4.08b″); two datasets side by side; annotations (P4.10a); 3D (P4.10c).

**Try it.** `cargo xtask app`: a capture's card, *View*: zoom to its pixels; a z range's card: slide through its planes.

**Done when.**

- Any frame of any dataset opens in the viewer.
- A stack's planes are reached by slider and keys.
- axe passes on the viewer in both themes.

**Tests.**

- **Units:** the tile source's addresses; the µm readout and the scale bar; the slider and the keys; a frame passed while it loads, let go.
- **Specs against a server:** a capture opened and zoomed, a tile loaded; a burst's frames by slider and keys.
- **Broken on purpose:** the old frame taken away before the new one's tiles come: the spec fails.

**Open questions.** None.

---

## P4.08b″: Over a frame

| | |
|---|---|
| Changes | `web/`: `features/viewer/` (the layers), `features/gallery/` (a picture's *View it*) |
| Depends on | P4.08b′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.08b′, with its code drafted: code 170 (what lies over a frame 65; the page's layers, chosen and as strongly as asked 90; the ways in 5; strings 10) · tests 385 (units 200; specs and pictures 155; the mutants' 30) · examples 0 · docs-as-code 0 · glue 0 = **555** (720 at ×1.3) |

**Goal.** What came of a frame over it in the viewer, each as strongly as asked, and a picture an extension made by itself.

**Scope.**

- **What lies over a frame:** the same frame of each of its results, and each picture made of it, by the dataset's own recipe or a result's; each chosen, and its strength by a slider.
- **A label image** in its labels' colours (P4.08b's `labels.dzi`): any image of one whole number a pixel.
- **A picture by itself,** an image or a pyramid artifact such as a stitched mosaic, from its *View it* among the dataset's artifacts.

**Ideas from OScope.** Its W6.4: a result's images over their frame.

**Out of scope.** Annotations (P4.10a); 3D (P4.10c).

**Try it.** `cargo xtask app`: run a recipe that keeps labels on a capture; *View* the capture, and choose its labels.

**Done when.**

- A result's frame and its labels lie over their frame, each as strongly as asked.
- A pyramid opens by itself.
- axe passes with layers chosen, in both themes.

**Tests.**

- **Units:** what lies over which frame; a choice kept from one frame to the next; labels known from their samples.
- **Specs against a server:** a result and its labels over a frame; labels by themselves.
- **Broken on purpose:** the results' frames left out of what lies over a frame: the spec fails.

**Open questions.** None.

---

## P4.08c: Uploads and import

| | |
|---|---|
| Changes | `tetera-store` (TIFF, PNG and JPEG read), `tetera-imaging` (grey JPEG), `tetera-api` (uploads, `datasets.import`); an example |
| Depends on | P4.08b″ |
| ADRs | 0043, new: uploads and import |
| Gates | G1, G2 (the lock: `flate2` a dependency of `tetera-store`'s own) |
| First estimate | At its split from the whole: code 590 (uploads 170; TIFF, PNG and JPEG read 300; the import job 110; wiring 10) · tests 720 (uploads 250; the readers 330; the import 140) · examples 90 · docs-as-code 10 · glue 10 = **1,420** (1,850 at ×1.3) |

**Goal.** Images brought into a project over HTTP, in the formats others write.

**Scope.**

- **Uploads (Q89):**
  - `POST /api/v1/uploads?name=<file name>`, the file as the body, so that a page can follow its progress;
  - up to 4 GiB (413 beyond), and refused when it would leave less scratch than its reserve (507);
  - its name checked: no folders, and none of Windows' reserved names;
  - staged in scratch under an id the server gives;
  - an upload cut short leaves nothing;
  - a staged file is removed when used, or after a day.
- **`datasets.import(project, upload, name?)`,** a compute job, into a dataset of kind `import`:
  - **TIFF:** either byte order, uncompressed or Deflate, with or without the horizontal predictor; 8 or 16 bits, grey or RGB; each page a frame; the pixel size from its resolution tags;
  - **PNG:** 8 or 16 bits, grey or RGB, any filter, not interlaced; an alpha channel left out;
  - **JPEG,** grey or colour, through turbojpeg.

  The readers are written for Tetera, as the export's writers were, from the formats' specifications. PNG's and TIFF's Deflate is read through `flate2`, already in the lock through `zip`. A picture whose pixel size it doesn't say is given 1 µm, and the dataset says it isn't known.
- **An example,** `import`, that uploads a file and imports it, with `--smoke`.

**Ideas from OScope.** Its ADR-0051:

- the file as the body;
- names checked;
- a size limit and a scratch reserve;
- an upload cut short leaving nothing;
- staged files by id, removed when used or after a day.

**Out of scope.** The page (P4.08c′); resumable uploads; OME-TIFF's own metadata read beyond its pixels; formats beyond these three; a palette, interlacing, or bits other than 8 and 16.

**Try it.** `cargo run -p tetera-api --example import -- <a PNG, TIFF or JPEG>`.

**Done when.**

- What export writes, import reads back pixel for pixel.
- An upload cut short leaves nothing in scratch.

**Tests.**

- **The server's:**
  - the upload's limits and names;
  - an upload cut short;
  - a staged file's expiry, on a manual clock;
  - each format read back from export's writing, and from files written as other programs write them: compressed, filtered, big-endian, with a predictor;
  - a TIFF's pages as frames.
- **Broken on purpose:** the clean-up of an upload cut short taken out: its test fails.

**Open questions.** None.

---

## P4.08c′: Import and export on the page, and Checkpoint F

| | |
|---|---|
| Changes | `web/`: `features/gallery/`, `api/` (an upload with its progress); `docs/m4/manual-tests.md` |
| Depends on | P4.08c |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from the whole: code 355 (an upload with its progress in `api/` 50; files dropped or chosen, their uploads and imports 170; export from a dataset's details 110; strings 25) · tests 550 (units 300; specs and pictures 200; the mutants' 50) · examples 0 · docs-as-code 0 · glue 0 = **905** (1,180 at ×1.3) |

**Goal.** Images brought into a project from the Gallery, datasets taken out in the formats others read, and the Gallery complete: Checkpoint F.

**Scope.**

- **Export,** from a dataset's details: OME-TIFF, TIFF, PNG, or DZI for a pyramid; a frame; for DZI, the look. It runs as a job, the server's `datasets.export` (P1.19c, and DZI from P3.03b), with a download when done.
- **The page:**
  - files dropped on a project's datasets, or chosen;
  - each upload with its progress, then its import job;
  - an error shown at its file.

  The upload is an `XMLHttpRequest` in `api/`, for its progress.
- **Checkpoint F,** the owner's: an entry in `docs/m4/manual-tests.md` covering the Gallery from capture to deletion.

**Ideas from OScope.** Its ADR-0051: an upload's progress, then its job's.

**Out of scope.** Resumable uploads; a look for TIFF and PNG, which keep the samples as measured.

**Try it.** `cargo xtask app`, the Gallery: drop a PNG, a 16-bit TIFF of three pages and a JPEG; three cards; export one as PNG and open it.

**Done when.**

- A file dropped becomes a card; one that can't be read says why, at its file.
- What the page exports, it can import again.
- Checkpoint F's entry is written, and run by the agent once.

**Tests.**

- **Units:** an upload's progress, its refusal and its cancelling; the files dropped and chosen; export's choices.
- **Specs against a server:** a PNG dropped becomes a card; an exported file's bytes equal the server's.
- **Broken on purpose:** an upload's progress never told: its unit fails.

**Open questions.** None.

---

## P4.09a: Recipes, edited as a list: the server's part and the editor's model

| | |
|---|---|
| Changes | `tetera-pipeline` (the catalogue typed, a problem's place, a parameter's pointer), `tetera-api` (`pipeline.rs`); `web/`: `features/recipes/` (the model) |
| Depends on | P4.08c′ |
| ADRs | — |
| Gates | G1, G1w, G2 (the lock: `serde_path_to_error` a dependency of `tetera-pipeline`'s own) |
| First estimate | At its split from the whole: code 500 (the catalogue typed 60; a problem's place 70; a parameter's pointer 40; the model's edits 230, its types 70, its history 30) · tests 500 (the server's 170; the model's units 330) · examples 0 · docs-as-code 5 · glue 0 = **1,005** (1,310 at ×1.3) |

**Goal.** What the editor stands on: the server telling the nodes and where each problem is, and a recipe edited as a list by pure functions.

**Scope.**

- **The server:**
  - the catalogue typed in the OpenAPI document, its descriptors and ports, instead of raw JSON;
  - `check` gives each problem's place beside its message: a node, a port, and a JSON Pointer into its parameters where it has them. Every problem comes at once.
  - A parameter's pointer is carried by the error as a typed source, not parsed from its text: serde's path where the JSON doesn't read as the node's parameters, and a stock node's own checks where they name one.
- **The model, `features/recipes/` (Q39: a list first):**
  - a recipe as the only state, its steps in running order: each after those that feed it, ties in the recipe's order;
  - every edit a pure function from one recipe to the next:
    - inputs added, renamed (what uses them following), retyped and removed;
    - steps added from a node, given parameters, fed, moved up and down, and removed;
    - outputs added, renamed, fed and removed;
  - what a removed or moved step leaves unfed, marked;
  - the types' filter: the sources a port may take, the recipe's inputs and earlier steps' outputs of a type it accepts, an output's type following its input as the server's does;
  - undo and redo, a hundred recipes deep.

**Ideas from OScope.** Its ADR-0052 and ADR-0053: the recipe as the only state; pure edits and a hundred undos; problems placed by structure, not parsed from text.

**Out of scope.** The library and the editor's page (P4.09a′ and P4.09a″); the check after a pause, and saving (P4.09a‴); a pointer from an extension's node, which says its problem in words.

**Try it.** Ask `/pipeline/check` for a recipe with a crop of width 0: its problem is placed at node `crop`, pointer `/width`.

**Done when.**

- The catalogue is typed in the OpenAPI document, and the web's types are made from it.
- Each problem the check finds is placed.
- Every stock recipe goes into the model and comes back the same recipe.

**Tests.**

- **The server's:** problems placed, each kind; several at once; a parameter's pointer, nested too.
- **Units:** every stock recipe to the model and back; pure edits, each leaving the recipe it was given unchanged; undo and redo; the types' filter.
- **Broken on purpose:** the types' filter taken out: its unit test fails.

**Open questions.** None.

---

## P4.09a′: The library and the editor's list

| | |
|---|---|
| Changes | `web/`: `features/recipes/`, `features/workspace/` |
| Depends on | P4.09a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.09a′: code 935 (the library 160; the editor's store 100; the editor 150; its inputs, with a type's chooser, 160; a step 130; the palette 90; the outputs 50; the Workspace's route 35; strings 60) · tests 580 (the library's units 90; the store's 90; the editor's 220; specs 100; pictures 40; the server by hand 40) · examples 0 · docs-as-code 0 · glue 0 = **1,515** (1,970 at ×1.3) |

**Goal.** Recipes opened from a library in the Workspace, and edited as a list of steps.

**Scope.**

- **The library:** the stock recipes, read-only and marked; the user's own, each with when it changed; each opened in the editor; a new one begun from nothing. It follows the server's list as it changes.
- **The editor,** over P4.09a's model:
  - the recipe's name and summary;
  - **the inputs,** each with its name and type: added, renamed, retyped and removed;
  - **the steps in order,** each with its id and node:
    - added from a palette of the catalogue's nodes, searched by name;
    - renamed, moved up and down, by keyboard too, and removed;
    - its inputs and what feeds them, as they are, with what is left unfed marked;
  - **the outputs,** each with what feeds it: renamed and removed;
  - undo and redo, by button and by key.

**Ideas from OScope.** Its ADR-0052: read-only stock recipes beside the user's. Its lesson: the Workspace's lists missed a project made after the tab opened, so the library follows the server's list as it changes.

**Out of scope.** Choosing what feeds a step's input or an output, and a step's parameters and version (P4.09a″); the check and saving (P4.09a‴); the graph editor (Q39, later); a recipe's live preview beside the editor: the live view's recipes are the preview's (M2).

**Try it.** `cargo xtask app`, the Workspace: open `crop-and-measure`, add a `bilateral` step, move it above the crop, and see the crop's input marked as it is left; undo.

**Done when.**

- Every stock recipe opens in the editor, its steps in running order.
- A step removed or moved leaves what used it marked.
- axe passes on the library and the editor in both themes, and the editor's every action is reached by keyboard.

**Tests.**

- **Units:** the library, stock and the user's, kept current; the editor's inputs, steps, palette, moves by key and removal marked; undo and redo, by button and by key.
- **Specs against a server:** every stock recipe opened; a step added from the palette, moved and removed; axe in both themes.
- **Broken on purpose:** a step's inputs never marked unfed: its unit fails.

**Open questions.** None.

---

## P4.09a″: A step's inputs and parameters

| | |
|---|---|
| Changes | `web/`: `features/recipes/` |
| Depends on | P4.09a′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.09a′: code 240 (a step's inputs chosen 60; the outputs chosen and added 50; its parameters' form 70; its version 20; the recipe as JSON 20; strings 20) · tests 360 (units 180; specs 120; pictures 30; the server by hand 30) · examples 0 · docs-as-code 0 · glue 0 = **600** (780 at ×1.3) |

**Goal.** A step fed and set: what feeds each of its inputs chosen by type, and its parameters by a form.

**Scope.**

- **A step's inputs,** each chosen from the recipe's inputs and earlier steps' outputs, only those of a type it takes offered (P4.09a's filter);
- **its parameters,** a form from its node's schema (P4.07c), an edit once the form lacks nothing;
- **its version:** the latest, or one the catalogue has;
- **the outputs,** each chosen from the steps' outputs, and added;
- **the recipe as JSON,** shown read-only beside the list.

**Ideas from OScope.** Its ADR-0053: choices filtered by type, so a step can't be fed what it can't take.

**Out of scope.** The check and saving (P4.09a‴).

**Try it.** `cargo xtask app`, the Workspace: open `crop-and-measure`, add a `bilateral` step before its crop, and feed the crop from it.

**Done when.**

- A step's input offers only outputs of its type.
- `crop-and-measure` built from nothing in the editor is the stock one.

**Tests.**

- **Units:** choices of a type; an output chosen and added; parameters given once the form lacks nothing, and reset by undo; a version chosen.
- **Specs against a server:** `crop-and-measure` built from nothing in the editor equals the stock one; axe in both themes.
- **Broken on purpose:** the editor offers every output to every input: its unit fails.

**Open questions.** None.

---

## P4.09a‴: The check, placed, and saving

| | |
|---|---|
| Changes | `web/`: `features/recipes/`, `ui/schema/` (a problem at a pointer) |
| Depends on | P4.09a″ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from the whole: code 200 (the check 70; a form's problem at a pointer 15; *Save*, *Save as* and delete 65; leaving 30; strings 20) · tests 295 (units 175; specs 100; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **495** (645 at ×1.3) |

**Goal.** A recipe checked as it is edited, each problem at its place, and saved.

**Scope.**

- **The check:**
  - `check` is asked 300 ms after the last edit;
  - each problem is shown at its step, port or parameter (P4.09a's place), and those of no step above the list.
- **Saving:**
  - *Save*, and *Save as* under a new name; a recipe of the user's deleted, asking first;
  - *Save* is disabled, with the reason, while the server would refuse it (a stock name, or a problem);
  - leaving with unsaved changes asks first.

**Ideas from OScope.** Its ADR-0052 and ADR-0053: the check after a pause, all problems at once and placed by structure.

**Out of scope.** Saving a recipe that has problems, as a draft.

**Try it.** `cargo xtask app`, the Workspace: copy `crop-and-measure`, add a `bilateral` step before its crop, watch the check, and save it under your name.

**Done when.**

- Every stock recipe saves back unchanged, under another name.
- Each problem shows at its place.
- *Save* says why it can't, while it can't.

**Tests.**

- **Units:** the check after the last edit only; problems placed, and those of no step above; *Save*'s reasons; *Save as* and delete, asking first; leaving with changes asks.
- **Specs against a server:** save, reload, the same recipe; a problem shown at its parameter.
- **Broken on purpose:** the check asked at every edit, not after the pause: its unit fails.

**Open questions.** None.

---

## P4.09b: Runs and their results

| | |
|---|---|
| Changes | `web/`: `features/recipes/`, `features/gallery/` (a link), `app/` (the route) |
| Depends on | P4.09a‴ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 550 (runs 150; results and provenance 250; tables and comparing 150) · tests 600 (units 300; specs 300) · examples 0 · docs-as-code 0 · glue 0 = **1,150** (1,495 at ×1.3); at its split, before its code: code 730 · tests 640 = **1,370** (1,780 at ×1.3) |

**Goal.** A recipe run on datasets as jobs, and its results seen, each with where it came from, and run again.

**Scope.**

- **A run:** from the library or the editor, *Run on…*, for a recipe as it is saved: the server runs a recipe by its name.
  - one or more datasets, chosen from the Gallery's projects; a result is not one;
  - the run's options: whole frames or tiles, and colour;
  - one job a dataset (`pipeline.run`), followed in the jobs panel; a refusal said at its dataset.
- **The runs made while the app is open,** in the Workspace's pane: each followed to its end, marked *reused* when the same key had run before, and linked to its results.
- **The results,** for a dataset (`pipeline.results`), at `#/results/<dataset>`, the Workspace's:
  - by run, the newest first, each with its outputs;
  - each with its provenance: the recipe as it ran, each node's version, its inputs and their calibration, Tetera's version, the backend, the tiles and the key;
  - a run of this session marked *reused* when it was;
  - each output's images opened in the viewer (P4.08b′); a link from the Gallery's dataset to its results here.
- **Run again,** the recipe by its name, on the same dataset, in the same tiles or whole frames.

**Ideas from OScope.** Its W7.4: a result run again.

**Out of scope.** Running on part of a dataset's frames, or a region: the server runs every frame. A result's tables, and two results compared (P4.09b′).

**Try it.** `cargo xtask app`: run `denoise` on two captures; each result, with its provenance; run one again, *reused*.

**Done when.**

- A run on several datasets makes a job each, and each result shows its provenance.
- A run with the same key says *reused*.

**Tests.**

- **Units:** the datasets chosen and the options given, a job each, a refusal at its dataset; the runs followed to their end, reused or not; the results by run, with their provenance; run again.
- **Specs against a server:** a run on two datasets from the dialog, each result's provenance; run again, *reused*; axe.
- **Broken on purpose:** a run's end not read once its job leaves the active list: its unit test fails.

**Open questions.** None.

---

## P4.09b′: A result's tables, and two compared

| | |
|---|---|
| Changes | `web/`: `features/recipes/` |
| Depends on | P4.09b |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split from P4.09b: code 400 (a result's table, a row a frame and a column a scalar or a table's name, 110; sorting 40; the comparison over nested parameters, nodes, versions and inputs 80; the comparison's view 110; run again's note 30; strings 30) · tests 470 (units 280; specs 160; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **870** (1,130 at ×1.3) |

**Goal.** A result's tables seen as tables, and two results compared.

**Scope.**

- **A result opened:** its scalars and tables (each frame's `values`, by `datasets.frames`) as a table, a row a frame, sorted by any column.
- **Two results compared:** the parameters that differ, nested ones by their path, and the nodes, versions and inputs that do; their outputs' scalars side by side.
- **Run again** says, before it is run, which parameters differ when the recipe has changed since it ran.

**Ideas from OScope.** Its W7.4: two results compared as a table that names the parameters that differ.

**Out of scope.** A chart of a table's columns.

**Try it.** `cargo xtask app`: run `crop and measure` on a scan; its table, sorted by a channel's mean; change a parameter, save, run, and compare the two.

**Done when.**

- A comparison names exactly the parameters that differ.

**Tests.**

- **Units:** the comparison over nested parameters; a table's sorting.
- **Specs against a server:** a result's table, sorted; a comparison.
- **Broken on purpose:** the comparison blind to nested parameters: its unit test fails.

**Open questions.** None.

---

## P4.10a: Annotations and measurements: the server's part, and the shapes' model

| | |
|---|---|
| Changes | `tetera-store`, `tetera-api` (a `workspace` Thing); `web/`: `features/annotations/` (the model) |
| Depends on | P4.09b′ |
| ADRs | 0044, new: the workspace and reports |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-13: code 570 (the store's part 120: the user's annotations read, replaced and deleted, a table's points read back; the `workspace` Thing 330: its actions and event, and `measure`, the geometry, the intensity over the developed frame, and the counts; the shapes' model 120: length, perimeter and area in pixels and µm, a point in a shape, and a table's CSV) · tests 490 (the store's 120; the Thing's 250; units 120) · examples 120 (`annotations`, with `--smoke`) · docs-as-code 0 · glue 0 = **1,180** (1,530 at ×1.3). The whole was 2,330, 3,030 at ×1.3 |

**Goal.** Shapes on a dataset's frames kept by the server, and each measured: length, area, intensity and counts (Q39); and the shapes' measures in the browser, for the tools.

**Scope.**

- **The `workspace` Thing (Q91):**
  - `annotations(dataset)`: the user's shapes, frame by frame;
  - `save_annotations(dataset, frame, shapes)`: an `annotations` artifact whose maker is the user, replaced on each save;
  - `delete_annotations(dataset, frame)`;
  - `measure(dataset, frame, shapes, table?)`, for each shape:
    - its length or perimeter, in µm;
    - its area, in pixels and µm², by the shoelace formula;
    - its intensity, the mean, deviation, least and most of each channel of the developed frame;
    - the count of a table's points inside it, such as the nuclei's.
  - a `changed` event.
- **The store:** the user's annotations of a frame, replaced as one and deleted; a table's points read back from its file.
- **The shapes' model** (`features/annotations/`): each shape's length or perimeter and area, in pixels and in µm from the dataset's pixel, as the server measures them; whether a point is in a shape; a table's rows as CSV.

**Ideas from OScope.** Its W7.5, written spec-first: shapes measured in µm and µm² by the shoelace formula.

**Out of scope.** The tools and the labels (P4.10a′); keeping them, and the measurements' table (P4.10a″). Freehand shapes and ellipses; annotations on the live view; sharing a shape between frames.

**Try it.** `cargo run -p tetera-api --example annotations`: a capture, a box and a polygon saved on it and measured, read back after the server starts again.

**Done when.**

- A box's area is right to a pixel, a polygon's by the shoelace formula, either way round, on the server and in the model alike.
- Shapes saved come back after the server starts again.

**Tests.**

- **The server's:** `measure` on synthetic frames: areas exact, intensities known, counts of known points; annotations replaced and deleted, and told.
- **Units:** the shoelace formula, either way round; µm from the pixel; a point in each shape; the CSV against its rows.
- **Broken on purpose:** the area without its absolute value: a polygon clockwise measures negative, and the test fails.

**Open questions.** None.

---

## P4.10a′: Drawing on the viewer

| | |
|---|---|
| Changes | `web/`: `features/annotations/`, `features/viewer/` |
| Depends on | P4.10a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-13: code 700 (the tools' model 220: each tool's drawing, the shape or vertex under the pointer, a move, a vertex moved, a nudge; the shapes over the picture 280, by pointer and by keyboard, with their styles; the tools' panel 120: the tool, the chosen shape's label and measures, its removal; the viewer's wiring 40; strings 40) · tests 640 (units 510; specs 100; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **1,340** (1,740 at ×1.3). The whole, with P4.10a″, was 2,190, 2,850 at ×1.3 |

**Goal.** Shapes drawn on a frame in the viewer, by pointer and by keyboard, labelled, and measured as they change.

**Scope.**

- **The tools,** on the viewer: select, and a point, a line, a polygon and a box, the artifacts' own shapes.
  - **By pointer:** a point by a click; a line and a box by a drag; a polygon a click a vertex, closed by Enter, a double-click, or a click on its first vertex.
  - **By keyboard:** a crosshair at the picture's middle, which the arrows move over the picture as they do now. Space places a point there; Enter ends a polygon; Escape abandons the shape begun.
  - **Select:** a click on a shape chooses it; a drag moves it, and a vertex's handle moves the vertex; the arrows nudge the shape chosen a frame's pixel at a time, ten with Shift; Delete removes it.
- **A label for each,** given in the panel.
- **Measures as the shape changes:** its length and area, in µm from the dataset's pixel size, or in pixels where that isn't known.
- **The shapes are the page's** until P4.10a″ keeps them.

**Ideas from OScope.** Its W7.5: shapes on the tile viewer, measured live; shapes placed by keyboard.

**Out of scope.** Keeping the shapes, and the measurements' table (P4.10a″). Freehand shapes and ellipses; annotations on the live view; sharing a shape between frames.

**Try it.** `cargo xtask app`: a capture in the viewer, the box tool, a box dragged around a nucleus: its area in µm²; then a polygon by keyboard.

**Done when.**

- Each tool draws its shape by pointer and by keyboard, in the frame's pixels whatever the zoom.
- axe passes on the tools in both themes.

**Tests.**

- **Units:** each tool by pointer and by keyboard, at several zooms; the shape or vertex under the pointer; a move, a vertex moved, a nudge; the measures in µm and in pixels.
- **Specs against a server:** a box drawn by pointer and a polygon by keyboard on a captured frame, and their measures; axe in both themes.
- **Broken on purpose:** a nudge by a CSS pixel rather than a frame's: the units at several zooms fail.

**Open questions.** None.

---

## P4.10a″: Kept, and the measurements' table

| | |
|---|---|
| Changes | `web/`: `features/annotations/`, `features/viewer/` |
| Depends on | P4.10a′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-13: code 420 (kept 120: a frame's shapes read, saved as each change ends, one save at a time, read again as `changed` tells; the measurements' table 260: asked of `measure`, a table of points chosen to count, a column a channel, its CSV; strings 20; the viewer's wiring 20) · tests 460 (units 240; the units' server 80; specs 120; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **880** (1,140 at ×1.3) |

**Goal.** The shapes kept by the server, and measured in a table exported as CSV.

**Scope.**

- **Kept:** saved to the `workspace` Thing as each change ends: a shape drawn, let go after a move, nudged once the keys rest, relabelled, or removed. One save at a time. Read again as the Thing tells of a change, unless a change of this page's is still to be saved.
- **The measurements' table:** each shape's label, kind, length, area, each channel's mean and deviation, and the count of a table's points, asked of `measure`; the table to count chosen from the frame's; exported as CSV from the table's own rows.

**Ideas from OScope.** Its W7.5: a table of measurements exported as CSV.

**Out of scope.** Freehand shapes and ellipses; annotations on the live view; sharing a shape between frames.

**Try it.** `cargo xtask app`: a box around a nucleus in the viewer; reload: the box is back; its area and intensity in the table; export the table.

**Done when.**

- Shapes drawn and saved come back after a reload.
- The CSV holds the table's rows.
- axe passes on the table in both themes.

**Tests.**

- **Units:** saving as each change ends, one at a time; read again when told, and not over a change still to be saved; the table and its CSV.
- **Specs against a server:** a box drawn, measured, saved, and back after a reload; the CSV downloaded.
- **Broken on purpose:** a shape moved by keyboard not saved: the spec's reload finds it where it was.

**Open questions.** None.

---

## P4.10b: Outlines over the frame

| | |
|---|---|
| Changes | `web/`: `features/results/`, `features/viewer/`, `app/ViewerRoute.vue` |
| Depends on | P4.10a″ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-13: code 450 (the outlines' model 130: an annotations artifact read, each outline's box, those in the view, the one under a point, the densities; drawn on a canvas over the picture 170: culled, labelled once large enough, the chosen one, drawn again once a frame as the view moves; the viewer 80: a frame's annotations artifacts offered over it as its pictures are, the chosen ones given to the slot `over`, and a click that isn't a drag told as a frame's point; the densities shown 30; the route's wiring 20; strings 20) · tests 520 (units 360; the units' outlines 20; specs 110; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **970** (1,260 at ×1.3). The whole, with P4.10b′, was 1,750, 2,270 at ×1.3 |

**Goal.** Object recognition's outlines (P3.08) seen over their frame, quickly, and counted per mm².

**Scope.**

- **Outlines:** a frame's annotations artifacts, other than the shapes drawn on it (P4.10a″), offered over it as its pictures are, and drawn over the picture when chosen:
  - only those in the view, on a canvas, so thousands stay quick;
  - each with its label once it is large enough to read;
  - one chosen by a click on it, and shown as chosen.
- **The label images,** labels and cells, are layers with their opacity already (P4.08b″).
- **Densities:** the outlines' count, and per mm², in the view and in the whole frame.

**Ideas from OScope.** Its W7.6: outlines drawn only in the view, and the count per mm².

**Out of scope.** The table, a row and its cell, and the summary (P4.10b′). Editing outlines; stain channels and scores, which no node makes yet.

**Try it.** `cargo xtask app` with the Python nuclei extension (`TETERA_PYTHON=1`): run `nuclei.find` on a capture; its outlines over the frame, and their density as the view moves.

**Done when.**

- The outlines drawn, across the frame, are those made.
- Panning over thousands of outlines keeps the view at the camera's rate.
- axe passes with the outlines shown, in both themes.

**Tests.**

- **Units:** the culling; the outline under a point; the density.
- **Specs against a server,** on the fixture extension's artifacts: the outlines drawn, across the frame, against those made; the densities.
- **Broken on purpose:** the culling's box off by a field: the unit test of what is drawn fails.

**Open questions.** None.

---

## P4.10b′: Recognition's table, and its summary

| | |
|---|---|
| Changes | `web/`: `features/results/`, `features/viewer/`, `app/ViewerRoute.vue` |
| Depends on | P4.10b |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-13: code 330 (the table found and read 100: the run's table and report that go with outlines, by maker, key and frame, and its CSV read with its columns' types and units; the table 150: sorted by any column, a row centring the viewer on its outline and choosing it, the chosen row shown and scrolled to; the summary as text 30; the viewer 30: centring on a frame's point, and the table under the picture beside the measurements', one shown at a time; strings 20) · tests 450 (units 300; specs 120; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **780** (1,010 at ×1.3) |

**Goal.** Object recognition's table found from its outlines, and its outlines from the table.

**Scope.**

- **The table** of the run that made the outlines, the nuclei's:
  - read with its columns' units;
  - sorted by any column;
  - a row centres the viewer on its outline, and chooses it;
  - an outline clicked chooses its row.

  A row is its outline's by the outline's label and the table's first column, as `nuclei.find` makes them.
- **The summary,** the run's report, shown as text until P4.10d renders it.
- **Under the picture,** beside the measurements' table: one shown at a time.

**Ideas from OScope.** Its W7.6: a row that jumps to its cell.

**Out of scope.** Editing outlines; stain channels and scores, which no node makes yet; the report rendered (P4.10d).

**Try it.** `cargo xtask app` with the Python nuclei extension (`TETERA_PYTHON=1`): run `nuclei.find` on a capture; a row, and the view goes to its cell; a cell, and its row is chosen.

**Done when.**

- The outlines drawn equal the table's rows, across the frame.
- A row and its cell find each other both ways.
- axe passes on the table, in both themes.

**Tests.**

- **Units:** a row and its outline, both ways; the sorting; the CSV read.
- **Specs against a server,** on the fixture extension's artifacts: a row centres the view on its outline; an outline clicked chooses its row; the rows against the outlines.
- **Broken on purpose:** a row matched to the next outline: the spec's centred outline isn't the row's.

**Open questions.** None.

---

## P4.10c: The volume in 3D

| | |
|---|---|
| Changes | `tetera-api` (`volume.rs`, bricks served at once); `web/`: `features/volume/`, `app/` (its route), `features/gallery/DatasetFiles.vue`; `package.json`, `.npmrc` (VTK.js), `eslint.config.ts` |
| Depends on | P4.10b′ |
| ADRs | 0042, amended: 3D |
| Gates | G1, G1w, G2 (the lock) |
| First estimate | At its split, 2026-12-14: code 550 (the server's bricks at once 40; VTK.js wrapped 170: a render window, the volume ray-cast from a brick, a transfer function from presets, an opacity ramp, the camera turned and reset; the level 30; the cache 60; reading 70; the page 150; strings 30) · tests 710 (the server's 80; units 470; specs 120; pictures 40) · examples 0 · docs-as-code 0 · glue 20 = **1,280** (1,660 at ×1.3) |

**Goal.** A volume seen in 3D, in the browser.

**Scope.**

- **VTK.js** (`@kitware/vtk.js`, approved by the owner, 2026-12-11), version at least two weeks old:
  - in a chunk of its own, loaded when a 3D view first opens;
  - an ESLint rule keeping its import in `features/volume/`;
  - its peers, `wslink` and `autoprefixer`, left out: the parts of VTK.js the app uses don't need them, and `autoprefixer` brings a licence the list doesn't hold.
- **A volume** (a `volume` artifact, `volume.make`), opened *In 3D* from its dataset's files:
  - its bricks read at the level that fits the screen;
  - kept in the page in a cache of at most 256 MiB, the least used going first;
  - ray-cast with a transfer function chosen from presets and an opacity ramp;
  - turned and zoomed by its camera, and reset.
- **The server's limit on bricks made at once** (M3's hand-off): beyond it a brick waits its turn, and one given up while it waits is never made.

**Ideas from OScope.** Its ADR-0054: VTK.js loaded on first use and kept to one folder; the level of detail kept within a few hundred thousand voxels. Its W7.8: a brick cache under a memory budget.

**Out of scope.** The slices and the clipping box, and a browser without WebGL2 (P4.10c′); depth maps (P4.10c″); before-and-after views linked side by side; a transfer function drawn by hand.

**Try it.** `cargo xtask app` with the volume extension: make a volume of a z range; open it in 3D from its dataset; turn it; choose another preset.

**Done when.**

- A volume opens and turns.
- The cache stays within its budget.
- A brick past the server's limit waits its turn.

**Tests.**

- **Units:** the level chosen; the cache's eviction; the wrapper against a stand-in for VTK.js.
- **The server's:** bricks past the limit wait, and one given up while waiting is never made.
- **Specs against a server,** on the fixture extension's volume: it opens and turns; a preset changes it; the cache within its budget.
- **Broken on purpose:** the cache's budget ignored: its unit test fails.

**Open questions.** None.

---

## P4.10c′: Slices, and a clipping box

| | |
|---|---|
| Changes | `web/`: `features/volume/` |
| Depends on | P4.10c |
| ADRs | 0042, amended: the slices |
| Gates | G1, G1w |
| First estimate | At its split, 2026-12-14: code 310 (the slices' model 60: a point's slice along each axis, and a slice's level; the three slices 150: read through the slice route, a crosshair each, a click moving the point, a slider through each; the clipping box 60; without WebGL2 20; strings 20) · tests 430 (units 280; specs 120; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **740** (960 at ×1.3) |

**Goal.** A volume looked through: three slices linked to it, and a box that clips it.

**Scope.**

- **Three linked slices,** x, y and z, read through the slice route: each with a crosshair at the point the three share, a click on one moving the point, and a slider through each.
- **A clipping box,** six sides, each moved on its own.
- **Without WebGL2:** the slices alone, as images, and why.

**Ideas from OScope.** Its W7.8: the three orthogonal planes, linked to the volume, with a slider through each; clipping.

**Out of scope.** A slice at an angle; a transfer function drawn by hand.

**Try it.** `cargo xtask app` with the volume extension: open a volume in 3D; click a slice, and the other two move; clip the volume with its box.

**Done when.**

- Its slices equal the server's slice route.
- A click on one slice moves the other two.
- Without WebGL2, the slices show, and say why.

**Tests.**

- **Units:** a point's slices, and back; the box's planes.
- **Specs against a server,** on the fixture extension's volume: a slice's pixels against the route's; a click links the slices; without WebGL2, the slices and why.
- **Broken on purpose:** a slice read at the next plane: the spec's pixels aren't the route's.

**Open questions.** None.

---

## P4.10c″: A depth map as a surface

| | |
|---|---|
| Changes | `tetera-store` (`artifact/volume.rs`: an image of one channel as a volume of one plane); `tetera-api` (`volume.rs`); `web/`: `features/volume/`, `features/gallery/DatasetFiles.vue`, `app/` (the route) |
| Depends on | P4.10c′ |
| ADRs | 0042, amended: surfaces |
| Gates | G1, G1w |
| First estimate | At its split from P4.10c, 2026-12-14: code 450 (the server's part 70; the mesh 70; the profile 50; the surface in VTK.js 80; the page 150; *In 3D* for a depth map 10; strings 20) · tests 550 = **1,000** (1,300 at ×1.3). At its own split, 2026-12-14: code 560 (the server's part 50; the mesh 90; the surface in VTK.js 130; the page 220; the route and *In 3D* 20; the stage's keys shared 20; strings 30) · tests 670 (the server's 90; units 470; specs 90; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **1,230** (1,600 at ×1.3) |

**Goal.** A depth map (P3.06a) seen as a surface.

**Scope.**

- **The server:** an image artifact of one channel read through the volume routes as a volume of one plane, its own samples with `raw`: a depth map's heights in µm.
- **A depth map as a surface:**
  - read whole, at its one level, as its own samples;
  - its mesh built by the app, two triangles a square, with gaps, the heights that aren't numbers, left out; at most 512 by 512 squares, every n-th pixel's;
  - the heights exaggerated;
  - a colour map, the volume's presets;
  - the map beside it as an image, through the same colours, its gaps clear;
  - turned and zoomed as the volume is, by the pointer and the keys;
  - without WebGL2, the image alone, and why.
- ***In 3D*** for an image of one channel of 32-bit floats.

**Ideas from OScope.** Its ADR-0054: the mesh built by the app, so it is tested without a browser; without WebGL2 the height map as an image.

**Out of scope.** The profile along a line (P4.10c‴). The all-in-focus picture laid on the surface; a depth map of a whole tiled scan; the heights read as bricks, coarser from afar.

**Try it.** `cargo xtask app` with the depth extension: run `depth.map` on a z-stack; open its depth map in 3D; exaggerate it, and turn it.

**Done when.**

- A depth map opens as a surface, its gaps left out.
- Its heights are the depth map's, exaggerated as the pane says.

**Tests.**

- **Units:** the mesh, its gaps and its stride; the surface against a stand-in for VTK.js; the page.
- **The server's:** an image of one channel read as a volume of one plane, and its samples; one in colour refused.
- **Specs against a server,** on the fixture extension's image: the surface opens and is drawn; without WebGL2, the image alone; axe in both themes.
- **Broken on purpose:** a square with a gap kept in the mesh: its unit test fails.

**Open questions.** None.

---

## P4.10c‴: A depth map's profile

| | |
|---|---|
| Changes | `web/`: `features/volume/`, `features/focus/curve.ts` and `ui/` (the axes' round numbers) |
| Depends on | P4.10c″ |
| ADRs | 0042, amended: profiles |
| Gates | G1, G1w |
| First estimate | At its split from P4.10c″, 2026-12-14: code 330 (the profile 40: the map's pixels along a line, one a step along its longer side, each the nearest; the chart 150: distance along the line against height, its gaps unjoined, round numbers along its axes, the sample under the pointer or the arrows read out, and the samples in a table; the page 110: a line drawn on the map, across its middle to begin with, moved by the arrows; the axes' round numbers shared with the focus curve 10; strings 20) · tests 390 (units 280; specs 80; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **720** (940 at ×1.3) |

**Goal.** A depth map measured along a line.

**Scope.**

- **A profile** along a line drawn on the depth map's image, sampled by the app: a pixel a step along the line's longer side, each the nearest, so its heights are the map's own; those that aren't numbers left as gaps.
- **Its chart:** the distance along the line, µm where the pixel's size is known, against the height; its gaps unjoined; the sample under the pointer, or chosen by the arrows, read out; the samples in a table.
- **The line** across the map's middle to begin with; drawn again by the pointer; moved by the arrows.
- Without WebGL2, the profile still drawn.

**Ideas from OScope.** Its ADR-0054: the profile sampled by the app, so it is tested without a browser; without WebGL2 its profile still drawn.

**Out of scope.** A profile's line drawn on the surface in 3D; profiles kept with the dataset.

**Try it.** `cargo xtask app` with the depth extension: open a depth map in 3D; draw a line across it, and read its profile.

**Done when.**

- A profile's heights equal the depth map's along its line.

**Tests.**

- **Units:** the profile; the chart; the page's line.
- **Specs against a server,** on the fixture extension's image: a profile against the route's values; axe in both themes.
- **Broken on purpose:** a profile's sample a pixel off its line: its unit test and its spec fail.

**Open questions.** None.

---

## P4.10d: A report's page, and Markdown

| | |
|---|---|
| Changes | `tetera-store` (a report's page, `report.html`), `tetera-api` (`reports/`: Markdown, the page, the route); `web/`: `features/results/` |
| Depends on | P4.10c‴ |
| ADRs | 0044, amended: reports |
| Gates | G1, G1w |
| Second estimate | code 495 (Markdown 170; the page and its blocks 190; the page kept 40; the route 60; the summary in a frame 35) · tests 690 (Markdown 240; the page 140; kept 40; the route 100; units 60; specs 90; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **1,185** (1,540 at ×1.3) |

**Goal.** A report as one HTML page that holds everything it shows, served sandboxed; an extension's Markdown report rendered the same way.

**Scope.**

- **A report is a list of blocks,** made into one HTML page. Here:
  - a heading;
  - text, in a subset of Markdown;
  - an artifact's table, its first thousand rows at most.
- **Markdown's subset,** the server's own:
  - headings, `#` to `######`;
  - paragraphs, their lines joined;
  - emphasis, `*` or `_`, and strong, `**` or `__`;
  - lists, `-`, `*` or `1.`, one level;
  - tables, a header row, its line of dashes and their rows.
  - Anything else is text, escaped. Links stay as their text and their address, as text: a report holds no address outside itself.
- **The page:**
  - its styles in it, light, for paper;
  - a print stylesheet: A4, its margins, no figure and no table's row broken across pages;
  - no scripts.
- **A report's page is kept** as a `report` artifact holding `report.html`, up to 64 MiB, beside the extensions' `report.md`.
- **A route, `/api/v1/reports/{id}`:**
  - a report artifact's page: its `report.html`, or its `report.md` made into a page;
  - shown, not downloaded;
  - with `Content-Security-Policy: sandbox allow-same-origin allow-modals; default-src 'none'; img-src data:; style-src 'unsafe-inline'`. It runs no scripts, fetches nothing, and can be printed by the page around it (P4.10d‴).
- **Recognition's summary (P4.10b′)** shows an extension's report rendered, in a sandboxed frame, not as raw text.

**Ideas from OScope.** Its ADR-0030: one HTML file that holds everything; served as `text/html` with `Content-Security-Policy: sandbox`.

**Out of scope.** Pictures and charts (P4.10d′); templates and the job (P4.10d″); the page that edits templates (P4.10d‴) and makes reports (P4.10d⁗). Markdown's links, images, code, quotes and nested lists.

**Try it.** `cargo xtask app` with the nuclei extension: run it, and open its summary in the viewer: rendered, its headings and paragraphs.

**Done when.**

- An extension's Markdown report renders.
- A page holds no address outside itself.

**Tests.**

- **The server's:**
  - Markdown's subset, case by case;
  - every block of the page, its text escaped;
  - nothing fetched from outside;
  - the route's type and headers, a page kept and a Markdown report.
- **Units:** the summary in its frame.
- **Specs against a server:** an extension's report rendered in its frame, its heading there.
- **Broken on purpose:** a paragraph's text not escaped: a Markdown case with `<script>` fails.

**Open questions.** None.

---

## P4.10d′: Pictures and charts in a report

| | |
|---|---|
| Changes | `tetera-api` (`reports/`: pictures, charts, measurements) |
| Depends on | P4.10d |
| ADRs | 0044, amended |
| Gates | G1, G1w |
| Second estimate | code 645 (the blocks and their rendering 150; pictures: a frame developed, a region, a look, fitted, JPEG 145; base64 and a figure 55; shapes over their frame 55; the measurements' table 70; charts and their round numbers 170) · tests 710 (the crate's: base64, round numbers, charts, figures and shapes 320; the server's: every block, the pictures' sizes and looks, measurements 390) · examples 0 · docs-as-code 0 · glue 0 = **1,355** (1,760 at ×1.3) |

**Goal.** A report's figures: a dataset's frames, its artifacts' pictures, shapes over them, measurements and charts, all within the page.

**Scope.**

- **Blocks:**
  - a frame: its index, a region of it, and its look (black, white and gamma), developed as the viewer shows it;
  - an image artifact, read at the level that fits;
  - annotations over their frame, as SVG over its picture;
  - the measurements of the user's shapes on a frame (P4.10a), as a table;
  - a chart of a table's column: a histogram, or a series in the rows' order, in SVG, round numbers along its axes.
- **Pictures** at most 1,600 pixels across, as JPEG in data URIs; each with its caption.

**Ideas from OScope.** Its ADR-0030: images in data URIs, charts drawn as SVG, to scale.

**Out of scope.** Templates and the job (P4.10d″); volumes and depth maps in a report.

**Try it.** The server's tests make a page of every block; open it.

**Done when.**

- A report of every kind of block holds no address outside itself.

**Tests.**

- **The server's:** every kind of block; the pictures' sizes and looks; the charts' bins and axes; nothing fetched from outside.
- **Broken on purpose:** an image left as a URL: the test of a report holding everything fails.

**Open questions.** None.

---

## P4.10d″: Templates, and the job

| | |
|---|---|
| Changes | `tetera-store` (templates kept), `tetera-api` (`reports/`, the `reports` Thing) |
| Depends on | P4.10d′ |
| ADRs | 0044, amended |
| Gates | G1, G1w |
| Second estimate | code 550 (recipes' store shared with templates, each saved by name 60; templates filled from a dataset, their artifacts by name 120; a block checked alone, for a template saved 50; the two stock ones 40; a Markdown report as a block 20; a report made a block at a time, told and stopped between them 20; the `reports` Thing 170; the job, and the report kept 50; glue 20) · tests 620 (the store's 60; filling and checking 160; the stock ones on a capture and on a result 100; saved, refused and deleted 140; the job made, and cancelled 160) · examples 0 · docs-as-code 0 · glue 0 = **1,170** (1,520 at ×1.3) |

**Goal.** Reports made from templates, as a job.

**Scope.**

- **Templates:**
  - JSON lists of blocks, filled from a dataset: its name, project, frames and date in text; artifacts by their names;
  - two stock ones, *A dataset's summary* and *Recognition's summary*;
  - the user's own, saved in `tetera.db`, each checked as it is saved.
- **The `reports` Thing:**
  - `templates`;
  - `get_template`, `save_template` and `delete_template`, refusing the stock ones' names;
  - `make(template, dataset)`, a compute job that makes a `report` artifact holding `report.html`, named by the template. A report cancelled keeps nothing.

**Ideas from OScope.** Its ADR-0030: a stock template that can't be replaced; a report cancelled keeps nothing.

**Out of scope.** A template's own language; reports across datasets.

**Try it.** `reports.make` of *Recognition's summary* on a nuclei result, through the API; open its page through the route.

**Done when.**

- *Recognition's summary* of a nuclei result is made, and holds no address outside itself.
- A report cancelled keeps nothing.

**Tests.**

- **The server's:** templates filled; the stock ones on a capture and on a result; saved, refused and deleted; the job made, and cancelled.
- **Broken on purpose:** the job's report begun before its blocks are made and not let go when cancelled: the test of a cancel keeping nothing fails.

**Open questions.** None.

---

## P4.10d‴: Templates edited

| | |
|---|---|
| Changes | `web/`: `features/reports/`, the list's undo moved to `ui/`; the route, and the Workspace's link to it |
| Depends on | P4.10d″ |
| ADRs | 0044, amended |
| Gates | G1, G1w |
| Second estimate | code 880 (the undo's history in `ui/` 40; a template's edits 80; the editor's store 110; the library 100; the page 130; the editor 220; a block 100; strings 70; glue 30) · tests 620 (units 440; specs 150; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **1,500** (1,950 at ×1.3) |

**Goal.** A report's templates edited in the app, as recipes are.

**Scope.**

- **The page,** the Workspace's, at `#/reports/<template>`, reached from the Workspace's pane:
  - the templates in its pane, Tetera's own, read only, then the user's, each with when it changed; a new one begun from nothing;
  - the open template edited as a list, P4.09a's way: its name, what it makes, its title, and its blocks, added of each kind, moved, removed, and each set by a form from the server's schema of a block, as an extension's parameters are (P4.07c);
  - the placeholders, `{name}`, `{project}`, `{frames}` and `{date}`, said under the title;
  - undo and redo, by their buttons and keys, the history moved to `ui/` and shared with the recipes;
  - saved, saved as another, and deleted, asking first; one of Tetera's own saved only as another; the server's refusal shown; leaving it with changes asks first.

**Ideas from OScope.** Its ADR-0030: a stock template that can't be replaced or removed.

**Out of scope.** Making a report, and seeing, printing and downloading it (P4.10d⁗).

**Try it.** `cargo xtask app`: the Workspace, *Reports*; open *Recognition's summary*, save it as another, add a frame, and save.

**Done when.**

- A template is saved, opened again as it was saved, and deleted, from the page.

**Tests.**

- **Units:** a template's blocks added, moved, changed and removed; the history, the recipes' and the templates'; the editor's store against the units' server; the page's parts.
- **Specs against a server:** a template saved as another, changed, opened again and deleted; axe in both themes.
- **Broken on purpose:** the changes forgotten, the editor never unsaved: the specs and units of leaving with changes fail.

**Open questions.** None.

---

## P4.10d⁗: Reports made, seen and printed

| | |
|---|---|
| Changes | `web/`: `features/reports/` |
| Depends on | P4.10d‴ |
| ADRs | 0044, amended |
| Gates | G1, G1w |
| Second estimate | code 560 (*Make on…*, a dataset chosen of the projects', results among them, 150; the reports made, started, followed and cancelled 90; the report's page at its own address, its name and files read, the frame, *Print* and the HTML 130; the pane's list of them 70; *Make on…* from the library's rows and the editor 40; strings 50; the route 30) · tests 820 (units 480: the store 120, the dialog 120, the page and the list 180, the units' server's `make` and jobs 60; specs 300: made, followed, cancelled, seen, printed and downloaded, axe, 180, a PDF's pictures read by page 80, the figures' breaks 40; pictures 40) · examples 0 · docs-as-code 0 · glue 0 = **1,380** (1,795 at ×1.3) |

**Goal.** Reports made, seen and printed in the app.

**Scope.**

- *Make on…* a dataset, from the editor or a template's row: a job, followed in the pane, its progress, cancelled there.
- **The report made,** at its own address, in a sandboxed frame, its title over it:
  - *Print*, the browser's, to PDF;
  - the HTML to download.
- **The PDF, printed from the HTML (Q92):**
  - the page's print stylesheet (P4.10d);
  - Q38's answer, both forms from one template, holds: the HTML from the server, the PDF from it by the browser.
  - A PDF made on the server, by Typst in process as Q38 thought, is a new class of dependency, and goes to the owner first; the report's model doesn't change if it comes later.

**Ideas from OScope.** Its ADR-0030: one model making every form of the report.

**Out of scope.** A PDF made on the server.

**Try it.** `cargo xtask app`: *Recognition's summary* on a nuclei result; the report shows; print it to PDF from the browser.

**Done when.**

- A report prints to PDF from the browser, its figures whole on their pages.

**Tests.**

- **Units:** a report made followed to its end, cancelled, and failed.
- **Specs against a server:** a report made of a capture, its title in the frame; its PDF printed, each picture on one page alone; axe in both themes.
- **Broken on purpose:** the print stylesheet's page breaks left out: the spec of figures whole on their pages fails.

**Open questions.** None; Typst on the server is the owner's to raise.

---

## P4.11a: Settings: the server's part, and the system

| | |
|---|---|
| Changes | `tetera-api` (`settings.rs`; `kept.rs`, the camera's, objective's and light's state kept), `tetera-server`; `web/`: `features/settings/` |
| Depends on | P4.10d⁗ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 650 (the server's part 250: one restart needed with its reasons, the log filter back to the configuration's, a root changed alone, the instrument's state kept; the tab and its sections 400) · tests 650 (the server's 250; units 200; specs 200) · examples 0 · docs-as-code 0 · glue 0 = **1,300** (1,690 at ×1.3), for the whole |
| Second estimate | code 590 (the server's part 290: the reasons a restart is needed, the roots' and each extension's pending change, 60; the log filter back to the configuration's, the configuration's kept through the start, 45; a root changed alone 25; a `changed` event 20; a Thing's state kept in its folder, `kept.rs`, 60; the camera's, the objective's and the light's kept and put back at the start 80; the tab, its list of sections, 60; the System section, the folders, the log filter and the restart with its reasons, through Power's confirmation, 160; strings 50; glue 30) · tests 600 (the server's 300: the reasons, the filter's reset, a root alone, the event, `kept.rs`, the instrument's state across a restart in the same folder; units 160; specs 110; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **1,190** (1,547 at ×1.3) |

**Goal.** Tetera's settings that the server keeps changed in the Settings tab, a change that waits for a restart said so with its reasons and the restart offered, and the instrument's state kept across a restart.

**Scope.**

- **The server:**
  - `settings.restart_needed` gathers every change that waits for a restart: the roots, and the extensions' pending changes. Each comes with its reason.
  - `set_log_filter(null)` goes back to the configuration's.
  - `set_roots` changes only the root it is given. Today it clears the other.
  - The objective fitted, the light, and the live view's camera settings are kept across a restart, each Thing's in its own folder, and put back once its device has started.
  - A `changed` event when a setting changes.
- **The Settings tab:** its sections in a list, and the first:
  - **System:**
    - the data and scratch folders, applied at the next start;
    - the log filter, with its reset;
    - the restart needed, with its reasons and *Restart*, through Power's confirmation, which P4.11d's tab shares.

**Ideas from OScope.** Its W8.1: a change waiting for a restart flagged, and the restart offered; a list of sections.

**Out of scope.**

- The display, the camera and the stage's sections (P4.11a′); calibration (P4.11b); the simulator (P4.11b′); extensions (P4.11b″).
- The configuration file's own settings (`[server]`, `[simulator]`, `[jobs]`, `[python]`), read-only in About's details.
- Exporting and importing settings.

**Try it.** `cargo xtask app`, Settings:

- set the log filter to `debug`, then reset it;
- change the scratch folder: *restart needed*, saying why;
- fit 10×, restart: still 10×.

**Done when.**

- Every change that waits for a restart is listed with its reason.
- The log filter goes back to the configuration's.
- One root changes alone.
- The objective, the light and the camera's settings survive a restart.

**Tests.**

- **The server's:**
  - the reasons;
  - the filter's reset;
  - one root changed alone;
  - the instrument's state across a restart in the same folder.
- **Units:** the sections' list; the System section, its resets and the restart.
- **Specs against a server:** the log filter set and reset; the restart banner, and the restart confirmed, a dry run.
- **Broken on purpose:** `set_roots` clearing the other root again: its test fails.

**Open questions.** None.

---

## P4.11a′: Settings: the display, the camera and the stage

| | |
|---|---|
| Changes | `crates/tetera-api` (the camera's white balance); `web/`: `features/settings/`, `features/theme/`, the developer's gallery, `app/` |
| Depends on | P4.11a |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 330 (the Display section, the theme and the accent moved from the developer's gallery, and a reset, 70; the Camera section, the white balance and the live view's defaults, each with its reset, 140; the Stage section, the speed and its reset, 50; strings 40; glue 30) · tests 400 (units 240; specs 120; pictures 40) · examples 0 · docs-as-code 0 · glue 0 = **730** (950 at ×1.3) |
| Second estimate | code 395 (the white balance's reset back to the light's balance 45; the Display section, the theme and the accent moved from the developer's gallery, a reset, and the app's page joining it to the tab, 75; the Camera section, the white balance and the live view's defaults, each with its reset, 150; the Stage section, the speed and its reset, 60; the tab's list 20; strings 45) · tests 560 (the server's 60; units 260; specs 200; pictures 40) · examples 0 · docs-as-code 0 · glue 0 = **955** (1,240 at ×1.3) |

**Goal.** The rest of the Settings tab's sections: the display, kept in the browser, and the camera's and the stage's settings, kept by the server.

**Scope.**

- **Display:**
  - the theme and the accent, moved from the developer's gallery;
  - a reset.

  They are kept in the browser, as today.
- **Camera:** the white balance and the live view's defaults, each with its reset.
- **Stage:** the speed, with its reset.

**Ideas from OScope.** Its W8.1: display preferences reset to defaults.

**Out of scope.** Calibration (P4.11b); the simulator (P4.11b′); extensions (P4.11b″).

**Try it.** `cargo xtask app`, Settings: choose the dark theme and another accent, then reset them; set the stage's speed, then reset it.

**Done when.**

- Each section's settings are changed and reset in the tab.

**Tests.**

- **Units:** the sections; the resets.
- **Specs against a server:** each section's setting changed and reset, kept after a reload; axe in both themes.
- **Broken on purpose:** a reset that leaves the value: its tests fail.

**Open questions.** None.

---

## P4.11b: Calibration's wizard

| | |
|---|---|
| Changes | `web/`: `features/calibration/`, `features/settings/`, `app/` |
| Depends on | P4.11a′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 750 (the wizard 300; the simulator's section 150; extensions and their upload 300) · tests 700 (units 250; specs 450) · examples 0 · docs-as-code 0 · glue 0 = **1,450** (1,885 at ×1.3), with P4.11b′ |
| Second estimate | code 540 (the wizard's model: the steps, its place, each step's last job, and what each found, 90; the Calibration section: the objective, the steps, a step's job with its progress, its cancel and its retry, and the colour chart loaded and unloaded on the simulator, 260; the current set and its versions, one chosen, 110; strings 55; the tab's slot and the app's page 25) · tests 700 (units 330; the units' server for calibration, the simulation's target and the jobs 120; specs 220; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **1,240** (1,610 at ×1.3) |

**Goal.** The instrument calibrated step by step from the app.

**Scope.**

- **Calibration's wizard,** a section of the Settings tab, for the objective fitted:
  - the steps from `calibration.steps`: dark, flat, pixel size and colour, each done or not;
  - each a job, with its progress, retried if it fails;
  - each step's words in the app's strings, by its part; the server's English isn't shown;
  - the colour step loads the colour chart itself on the simulator (`simulation.load_target`), and unloads it after;
  - the current set, with its version and parts, and the older versions to choose from.

  The wizard's place is the server's, the steps done and the jobs running or ended, so a reload or another page resumes it.

**Ideas from OScope.** Its W8.2 and W8.3:

- each routine a job;
- the wizard's state the server's, so a reload resumes it;
- retry.

**Out of scope.** Viewing a calibration's master images; deleting a version; the simulator's section (P4.11b′) and the extensions' (P4.11b″).

**Try it.** `cargo xtask app`, Settings, *Calibration*: run the dark and the pixel size; reload mid-way, and the wizard is where it was.

**Done when.**

- The wizard runs dark and pixel size on the simulator, the pixel size within the simulator's truth.
- A reload resumes the wizard at its step.

**Tests.**

- **Units:** the wizard's steps and its place from the server's; a step's job, failed and retried; the colour chart loaded and unloaded; a version chosen.
- **Specs against a server:**
  - the wizard's dark and pixel size, against the truth;
  - a reload mid-way.
- **Broken on purpose:** the wizard's place kept in the page instead of read from the server: the reload's spec fails.

**Open questions.** None.

---

## P4.11b′: The simulator

| | |
|---|---|
| Changes | `web/`: `features/simulator/`, `features/settings/`, `app/` |
| Depends on | P4.11b |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 580 (the Simulator section: the sample, a target and the faults, 200; the Extensions section: each extension, and its enabling, disabling and removal pending, 220; a package uploaded with its progress, through `api/`, 60; strings 75; glue 25) · tests 720 (units 340; the units' server for the simulation and the extensions 130; specs 220; pictures 30) · examples 0 · docs-as-code 0 · glue 0 = **1,300** (1,690 at ×1.3), with P4.11b″ |
| Second estimate | code 350 (the simulator's model: the sample and the target in words, the faults, the fields' ranges, 50; the Simulator section: the sample loaded and unloaded, a target at a place, the faults injected and cleared, and what the stage and the camera say, 230; the tab's section shown only on the simulator, and the app's page, 25; strings 45) · tests 520 (units 160; the units' server for the simulation and the status 100; the simulation Thing's description recorded 120; specs 120; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **870** (1,130 at ×1.3) |

**Goal.** The simulated sample set, and the devices' faults shown on demand.

**Scope.**

- **The Simulator section** of Settings, shown only when the instrument is simulated:
  - the sample: its seed, thickness and folds; *Load* and *Unload*;
  - a target, the micrometer or the colour chart, at a place, in the sample's place;
  - faults to inject, for trying the app: the stage stalled, in alarm or at its limit, and the camera stalled; and *Clear*, which ends the camera's stall. Homing clears the stage's alarm and limit;
  - what the stage and the camera say now, from the status.

**Ideas from OScope.** None: it has no simulator.

**Out of scope.** The sample's surface and its pieces, which the API sets (P3.05a, P3.09b″); extensions (P4.11b″).

**Try it.** `cargo xtask app`, Settings, *Simulator*: inject a stage alarm; the stage panel says it; home.

**Done when.**

- An injected fault shows where the app shows that fault.
- A sample loaded, or unloaded, is what the camera sees.

**Tests.**

- **Units:** the sample, the target and the faults; the section only on the simulator.
- **Specs against a server:**
  - a fault injected and cleared;
  - a sample loaded and unloaded.
- **Broken on purpose:** the section's line for the camera read from the stage's part of the status: the camera stall's spec fails.

**Open questions.** None.

---

## P4.11b″: Extensions, and a package uploaded

| | |
|---|---|
| Changes | `web/`: `features/extensions/`, `features/settings/`, `api/` (the package's upload), `app/` |
| Depends on | P4.11b′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | with P4.11b′ |
| Second estimate | code 480 (the extensions' model: each one's state now and at the next start, what it adds, and its changes pending, 70; the Extensions section: each extension, enabled, disabled, removed or kept, 200; a package chosen and uploaded with its progress, 110; the upload to its route, through `api/`, 40; strings 50; the tab's section and the app's page 10) · tests 750 (units 300; the units' server for the extensions and the upload 120; the extensions Thing's description recorded 150; specs 160; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **1,230** (1,600 at ×1.3) |

**Goal.** Extensions installed, enabled, disabled and removed from the app.

**Scope.**

- **The Extensions section** of Settings:
  - each installed one: its name, version, publisher, licence, kind and what it adds (nodes, workflows, panels, permissions); what this start did with it, and why, if it failed;
  - enable, disable and remove, each pending until the next start (P4.11a's restart); a removal undone by *Keep* before then;
  - a package uploaded: the file as the body of `POST /extensions/packages`, through `api/`, with its progress; then what it installed, and that it waits for the next start.

**Ideas from OScope.** Its W8.5: extensions' panels as data alone.

**Out of scope.** An extension's own settings.

**Try it.** `cargo xtask app`, Settings, *Extensions*: upload a package; it waits for a restart.

**Done when.** An uploaded package is listed, pending.

**Tests.**

- **Units:** the extensions' list and their pending changes; the upload's progress.
- **Specs against a server:**
  - the fixture extension uploaded, and listed pending;
  - an extension disabled, and enabled again.
- **Broken on purpose:** the upload sent to the uploads' route instead of the packages': its spec fails.

**Open questions.** None.

---

## P4.11c: The log, read and followed

| | |
|---|---|
| Changes | `tetera-api` (`logs.rs`); `web/`: `features/logging/`, `ui/` (a list that draws only what shows) |
| Depends on | P4.11b″ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 500 (the server's part 100: records after a sequence number, the build and uptime, the licences; the log's list 250; About 150) · tests 450 (the server's 100; units 250; specs 100) · examples 0 · docs-as-code 0 · glue 0 = **950** (1,235 at ×1.3), with P4.11c′ |
| Second estimate | code 620 (the server's records after a sequence number 30; a list that draws only the rows in view, in `ui/`, 110; the log's model: records kept in order, a gap found, the filters, the counts by level, 150; the Logging tab: the filters, the list, a record's fields, the counts, the tail held and followed, the files 270; strings 50; the tab's route and glue 10) · tests 830 (the server's 50; units 330; the units' server for the logs 120; the logs Thing's description recorded 180; specs 130; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **1,450** (1,885 at ×1.3) |

**Goal.** Tetera's log read and followed in the app.

**Scope.**

- **The server:** `logs.search` gains `after_seq`, the records after it, oldest first, so a gap in the tail is filled from the ring.
- **The Logging tab:**
  - a list of the ring's records, only those in view drawn, read with `search` on opening, then followed by the `record` event;
  - filters: the least level, the target and text, applied to both;
  - the tail followed while at the bottom; scrolled up, it holds, with *n new* and *Follow*;
  - a gap in the sequence numbers filled by `search(after_seq)`;
  - a record's fields shown on asking;
  - the counts by level;
  - the log files, each to download, when `[log] file` is set.

**Ideas from OScope.** Its W4.2:

- a list that draws only what shows;
- a tail held when scrolled up, with a count of new records and a way back;
- counts by level;
- the files to download.

**Out of scope.** Changing the log filter (P4.11a); a search across the files; About (P4.11c′).

**Try it.** `cargo xtask app`: Logging, then change a setting in another tab: its record arrives; scroll up: the tail holds.

**Done when.**

- A record made arrives at the tail.
- A gap is filled.
- A hundred thousand records scroll at the screen's rate.

**Tests.**

- **The server's:** `after_seq`.
- **Units:** the list over 100,000 records, only the window drawn; holding and following; a gap filled.
- **Specs against a server:** a record at the tail; the filters.
- **Broken on purpose:** the gap's filling taken out: its unit test fails.

**Open questions.** None.

---

## P4.11c′: About

| | |
|---|---|
| Changes | `tetera-api` (`system.rs`, the licences' route), `tetera-server` (the build's commit); `web/`: `features/about/`, `api/` (the licences), `vite/packages.ts` (each package's licence) |
| Depends on | P4.11c |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | with P4.11c |
| Second estimate | code 420 (the server's part 120: the build's commit and date, from `tetera-server`'s build script, 40, the uptime 15, the licences' route 65; the licences through `api/` 30; About 200; each package's licence in the bundle's record 20; strings 50) · tests 520 (the server's 110; units 180; the units' server 60; the system Thing's description recorded 60; specs 90; pictures 20) · examples 0 · docs-as-code 0 · glue 0 = **940** (1,220 at ×1.3) |

**Goal.** What Tetera is and runs on, with its licences.

**Scope.**

- **The server:**
  - `system` gains the build's commit and date, and the uptime;
  - `/api/v1/about/licences` serves the Rust crates' notices (`THIRD_PARTY_NOTICES.md`) and the app's packages (`.packages.json`), each with its licence.
- **About:**
  - the version, the build and the uptime;
  - the platform: the kernel, the distribution and WSL;
  - the compute, GPU or CPU, and why;
  - the memory and the disks;
  - the licences: the server's crates and the app's packages;
  - a link to the user's guide (P4.12b).

**Ideas from OScope.** Its user's guide: licences from the app's own packages.

**Out of scope.** The user's guide itself (P4.12b).

**Try it.** `cargo xtask app`: About: the version, the build and the licences.

**Done when.** About shows the build and the licences.

**Tests.**

- **The server's:** the build and the uptime; the licences' route.
- **Units:** About's parts from the `system` Thing; the licences listed.
- **Specs against a server:** About, and its licences.
- **Broken on purpose:** the app's packages read from the data root instead of the app's: the route's test fails.

**Open questions.** None.

---

## P4.11d: Power, and Checkpoint G

| | |
|---|---|
| Changes | `tetera-api` (`power.rs`); `web/`: `features/power/`, `api/` (the connection after a restart); `docs/m4/manual-tests.md` |
| Depends on | P4.11c′ |
| ADRs | — |
| Gates | G1, G1w |
| First estimate | code 300 (the server's part 50: refused during a hardware job, unless forced; the tab 250) · tests 350 (the server's 50; units 100; specs 200) · examples 0 · docs-as-code 0 · glue 0 = **650** (845 at ×1.3) |
| Second estimate | code 495 (the server's guard 50: refused while a hardware job is queued or running, named, at the request and again at the confirmation, unless forced; `api/power.ts` 25; the connection expecting a restart, and the shell's words for it, 55; the Power tab 280; its model 40; the restart banner expecting its restart 5; strings 40) · tests 795 (the server's 80; units 330; the units' server for power 70; the power Thing's description recorded 60; specs 230, with the fixture's stand-in `systemctl`; pictures 25) · examples 0 · docs-as-code 0 · glue 0 = **1,290** (1,677 at ×1.3) |

**Goal.** The service, WSL and the PC restarted or shut down from the app, each confirmed, and the app back by itself after a restart: Checkpoint G.

**Scope.**

- **The server:** a power action is refused while a hardware job runs, naming the job, unless forced.
- **The Power tab:**
  - each action, what it does and its commands, with *dry run* marked when it is one;
  - `power.request`, then a dialog with the commands and the 30 s left to confirm, then `power.confirm`;
  - the outcome;
  - a refusal during a job, naming it, with *Force*.
- **After restarting the service,** the app says *Restarting…* and reconnects by itself (P4.03b's connection).
- **Checkpoint G,** the owner's: an entry in `docs/m4/manual-tests.md` covering Settings, Logging, About and Power.

**Ideas from OScope.**

- Its W4.3: actions confirmed, refused during a hardware job unless forced, the dry run shown, and the app back by itself after a restart.
- Its ADR-0060: tests restart the server themselves, in its folder and on its port, as the end-to-end tests' fixture already can.

**Out of scope.** Typing an action's name to confirm it: the dialog and the server's 30 s token are the confirmation.

**Try it.** `cargo xtask app` (power is a dry run): *Restart the service*: the commands, confirm, the outcome; start a scan, then *Reboot*: refused, naming the scan.

**Done when.**

- Every action is confirmed and its outcome shown.
- A refusal during a job names it.
- The app reconnects after the server restarts.
- Checkpoint G's entry is written, and run by the agent once.

**Tests.**

- **The server's:** refused during a job; forced.
- **Units:** the dialog's countdown.
- **Specs against a server:**
  - a dry run requested and confirmed;
  - the server restarted by the fixture, and the app back.
- **Broken on purpose:** the job's guard taken out: its test fails.

**Open questions.** None.

---

## P4.12a: Workflow tests, and the keyboard's paths

| | |
|---|---|
| Changes | `web/` (`e2e/workflows/`, Playwright's configuration), `xtask` (`web workflows`, G3's step) |
| Depends on | P4.11d |
| ADRs | 0036, amended: the workflows |
| Gates | G1, G1w, G2 (the gates' code) |
| First estimate | code 200 (G3's steps and the doctor's check 150; Playwright's projects 50) · tests 950 (three checkpoints' workflows 600; the keyboard's paths 200; axe on every route and dialog 150) · examples 0 · docs-as-code 0 · glue 30 = **1,180** (1,535 at ×1.3), with P4.12a′ |
| Second estimate | code 80 (Playwright's projects, the specs and the workflows, 40; `cargo xtask web workflows` and G3's step 40) · tests 1,100 (Checkpoint E's workflow 320, by pointer 200 and by keyboard 120; F's 320; G's 280, its restart on stand-ins; the workflows' shared helpers 100; xtask's tests 80) · examples 0 · docs-as-code 0 · glue 10 (the npm scripts) = **1,190** (1,547 at ×1.3) |

**Goal.** Each checkpoint tested as a user would go through it, by keyboard too.

**Scope.**

- **A workflow for each checkpoint,** from a clean data folder, at real distances on the simulator:
  - **E:** start the live view, set the exposure, move, jog and halt, change the objective and the light, crop to an ROI, the overlays, and centre by double-click after calibrating the pixel size;
  - **F:** capture, the card, the viewer, a stack, import, export, delete;
  - **G:** a setting that waits for a restart, the log showing it, About, a power action as a dry run, and the restart.

  Each workflow has one deliberate fault that it is shown to catch.
- **The keyboard:** each workflow's main path walked by keyboard alone.
- **Playwright's projects:** `specs`, the specs as before, which `npm run e2e` runs; `workflows`, the three workflows, which `npm run e2e:workflows` runs.
- **G3's web steps** gain `web workflows`: `cargo xtask web workflows`.

**Ideas from OScope.** Its W10.1:

- each checkpoint a suite, from clean data;
- one deliberate fault each;
- its workflow tests found five bugs the phases' own had missed.

**Out of scope.** axe on every route and dialog, and Firefox: P4.12a′.

**Try it.** `cargo xtask web workflows`.

**Done when.**

- The three workflows pass three times in a row in Chromium.
- Each workflow fails on its deliberate fault.

**Tests.** These are the tests. **Broken on purpose:** each workflow's fault, recorded in the notes.

**Open questions.** None.

---

## P4.12a′: axe on every route and dialog, and Firefox

| | |
|---|---|
| Changes | `web/` (`e2e/workflows/`, Playwright's configuration, the fixture), `xtask` (`web firefox`, `web axe`, G3's steps, `doctor`) |
| Depends on | P4.12a |
| ADRs | 0036, amended: Firefox |
| Gates | G1, G1w, G2 (the gates' code) |
| First estimate | with P4.12a |
| Second estimate | code 90 (Playwright's projects, Firefox and axe, 20; `cargo xtask web firefox` and `web axe`, and G3's steps, 30; the doctor's check of Firefox 40) · tests 470 (axe on every route and every dialog in both themes, the data each route needs made first, 350; the fixture's lines of Firefox's own 40; xtask's tests 80) · examples 0 · docs-as-code 0 · glue 5 = **565** (735 at ×1.3) |

**Goal.** Every route and dialog checked by axe, and the main paths in Firefox.

**Scope.**

- **axe** on every route and every dialog, in both themes, as a step of its own: `npm run e2e:axe`.
- **Firefox (Q93):** build 1555, which Playwright 1.64.1 wants and which is already in its cache, for workflows E and F: `npm run e2e:firefox`. `cargo xtask doctor` checks it.
- **G3's web steps** gain `web firefox` and `web axe`.

**Ideas from OScope.** Its W10.1: Chromium for every test, other browsers for the main paths.

**Out of scope.** WebKit: the owner's browsers are Chromium's and Firefox's (Q49).

**Try it.** `cargo xtask web firefox`, then `cargo xtask web axe`.

**Done when.**

- E and F pass in Firefox.
- axe passes on every route and dialog.

**Tests.** These are the tests. **Broken on purpose:** a dialog without its name, which the axe step fails; and the doctor's check, with Firefox's folder renamed.

**Open questions.** None.

---

## P4.12b: Baselines, budgets, the user's guide, and the close

| | |
|---|---|
| Changes | `web/` (`e2e/baselines/`, the budgets' measures), `xtask` (`perf` for the app); `docs/user-guide/`, `docs/m4/retrospective.md`, `docs/m4/manual-tests.md` |
| Depends on | P4.12a′ |
| ADRs | 0036, amended: baselines and the app's budgets |
| Gates | G1, G1w, G2, **G3** |
| First estimate | code 350 (the budgets' measures 300; the baselines' fixtures 50) · tests 300 (sixteen baselines and their fixtures) · examples 0 · docs-as-code 0 · glue 20 = **670** (870 at ×1.3) |
| Second estimate | code 300 (the app's budgets in `cargo xtask perf` 130, seven budgets and the app's run; `--app` 20; the docs' links checked 110, with its gate step; latency's `perf:` line 5) · tests 570 (the sixteen baselines and their world 220; the budgets' measures in the browser 220; `perf`'s units 60; the links check's 70) · examples 0 · docs-as-code 0 · glue 20 (the `baselines` project and the scripts) = **890** (1,157 at ×1.3) |

**Goal.** Milestone 4 closed: its pictures fixed, its budgets measured, its user's guide written, G3 passed, and its retrospective.

**Scope.**

- **Baselines (Q49):**
  - one per tab in each theme, sixteen;
  - fixed data and a fixed seed, in Chromium on Linux;
  - the live frame masked, as its noise changes.

  A token's colour changed breaks the baselines that use it, shown once.
- **The app's budgets (Q94),** measured by `cargo xtask perf`'s app part, not in the end-to-end tests:

  | Measure | Budget |
  |---|---|
  | The entry's bundle, gzipped | ≤ 100 kB |
  | The largest chunk, gzipped | ≤ 300 kB |
  | The whole app, gzipped | ≤ 1,200 kB |
  | The first frame after opening the Control tab | ≤ 2 s |
  | A cold deep zoom, sharp, the median of 20 | ≤ 150 ms |
  | The live view's rate | the camera's |
  | Exposure to the page | ≤ 100 ms (§6.15) |

- **The user's guide,** `docs/user-guide/`:
  - one page a tab;
  - a page of the keys;
  - its links checked by the docs' gate.
- **The close:**
  - **G3:** every step on a fresh clone, with the workflows, Firefox, axe and the baselines;
  - **the retrospective:** `docs/m4/retrospective.md`, as M3's;
  - **the milestone's demo:** an entry in `docs/m4/manual-tests.md`, the owner's.

**Ideas from OScope.** Its ADR-0059: the budgets and their figures, kept out of the end-to-end tests. Its W10.2: baselines on fixed data, broken once by a token's change. Its W10.4: one page of the guide a tab.

**Out of scope.** Baselines of every dialog; the heap's growth over an hour.

**Try it.** `cargo xtask perf --app`: the budgets' table; `npx playwright test e2e/baselines` in `web/`.

**Done when.**

- Every budget is measured and met, or missed and explained.
- The baselines pass three times in a row and break on a token's change.
- The guide covers every tab.
- G3 passes, and the retrospective is written.

**Tests.** The baselines; the budgets' measures' own units. **Broken on purpose:** a token's colour changed, and the baselines that use it fail.

**Open questions.** None.

---

## Questions this spec answers

The agent's answers, under the owner's standing approval; the owner can change any.

- **Q74. Where the app lives.** **`web/`,** its own npm package beside the cargo workspace, not a member of it.
- **Q75. Vite's server and the API.** **Called directly, at 8310, through the server's CORS,** not through Vite's proxy. Things sit at the root, so a proxy would have to list each of them. The built app is served by the server itself, on its own origin.
- **Q76. The servers in end-to-end tests.**
  - **The debug `tetera-server`,** one for each test;
  - the simulator on the CPU, with the small sensor;
  - its own configuration, data root and scratch;
  - port 0;
  - power as dry runs.
- **Q77. Which components P4.02 builds.** **Those that P4.03 to P4.07 need.** Others come in the phase that first needs each, so none is built before its use is known.
- **Q78. Screenshots in the notes.** **From a script, not baselines:** the pages each phase names, light and dark. The baselines are P4.12's, one per tab in each theme (Q49).
- **Q79. The connection's state.** **From the `status` Thing's socket,** which brings its status each second. A health route isn't added.
- **Q80. Licences in the app.** **Two tiers, as OScope's:** what ships follows deny.toml's list, with 0BSD and MIT-0 read as public domain. The tools may also be MPL-2.0. Anything else goes to the owner.
- **Q81. ADR numbers.** **Moved up by one,** since ADR-0034 went to M3's shared code, with one more for serving and testing the app (P4.01b).

P4.06 to P4.12's, answered by the agent under the owner's standing approval of 2026-12-11:

- **Q82. A change to the camera while it streams.** **The server stops the stream, configures the camera and starts it again,** as a scan's `restore` does, so one write changes a live camera. It is refused while a job holds the camera. Today's refusal would have every page stop and start the stream around each change.
- **Q83. How the instrument's settings reach the pages.** **As read-only data properties beside the functional ones, kept from the HAL's events,** sent to every observer at once. teta-wot observes data properties only; a mirror needs nothing upstream (Q51), and the functional properties keep their API.
- **Q84. A jog's safety.** **A watchdog in the stage Thing:** its page renews a jog every 200 ms, and a jog not renewed within its `hold_ms` (500 ms) stops. The Thing's, not a driver's, so every stage has it.
- **Q85. The instrument during a hardware job.** **Held by the job:** a move, a jog, homing, the objective and the light are refused, naming the job. Halt is never refused.
- **Q86. µm without a calibration.** **Nominal,** from the sensor's pitch, the binning and the objective's magnification, and marked so; the calibration's whenever there is one.
- **Q87. Forms from schemas.** **Tetera's own renderer,** in `ui/`, for the subset the extensions' schemas use, with JSON text for the rest, and the server's check the last word. A form library would bring its own components and still not read `oneOf` as schemars writes it.
- **Q88. Viewing a dataset's frames.** **Each frame developed and tiled on the server when first asked,** kept in scratch under a budget. A pyramid made for every frame as it is saved would double a scan's disk.
- **Q89. Uploads.** **The file as the request's body,** staged in scratch by an id, with a size limit and a scratch reserve. Multipart would need a parser and carries nothing more.
- **Q90. Deleting.** **At once, after a dialog that lists what goes;** no trash. A trash would need its own quota and clean-up; it can come later.
- **Q91. Where annotations and measurements live.** **On the server, in a `workspace` Thing:** annotations as artifacts whose maker is the user, kept with their dataset and seen by every page; measurements made by the server on the developed frame.
- **Q92. A report's PDF.** **Printed from the report's HTML by the browser,** with a print stylesheet, so Q38's two forms come from one template. A PDF made on the server, by Typst, is a new class of dependency, for the owner.
- **Q93. Firefox.** **Playwright's own build,** 1555 for Playwright 1.64.1, approved by the owner on 2026-12-11, for the workflows of Checkpoints E and F (P4.12a′).
- **Q94. The app's budgets.** **OScope's figures,** measured by `cargo xtask perf` outside the end-to-end tests (P4.12b). A budget missed is explained, not hidden.
