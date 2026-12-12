# Milestone 4 phase specifications: P4.01 to P4.05

| | |
|---|---|
| Status | **Written under the owner's standing approval** of 2026-12-09 for P4.01 to P4.05, with the owner's answers on merging, specs and npm packages, and the agent's to Q74–Q81 |
| Covers | The app's foundations, P4.01 to P4.05: the plan's five phases split into eleven, and ten more from splits before their code, P4.01a′ to P4.05b″: twenty-one. P4.06 to P4.12 are specified when the owner approves them |
| Companion | [The implementation plan](../implementation-plan.md): its [§6.13](../implementation-plan.md#613-the-frontend-m4) gives the design, its [§9](../implementation-plan.md#milestone-4-frontend) the overview, its [§7](../implementation-plan.md#7-how-phases-work) the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates |
| Inputs | M3 as merged (`5b45dc8`); [M3's retrospective](../m3/retrospective.md), how estimates went and what M4 inherits; [M1's](../m1/retrospective.md#what-later-milestones-inherit) and [M2's](../m2/retrospective.md) hand-offs to M4; OScope's documents on its app (its ADRs 0014, 0038–0049 and 0059, `look.md`, its M2 notes and retrospective), read for their ideas under ADR-0002 |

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

Surveys of the server found what a browser app lacks. **Each gap is closed in the phase that first needs it:**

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
| | **In all** | | **15,470** | **20,130** | |

**ADRs.** ADR-0034 went to M3's code that extensions share, so the plan's numbers for M4 and M5 move up by one, and P4.01b adds one:

| ADR | Title | Phase |
|---|---|---|
| 0035 | The web app: its layers, state, routing and checks | P4.01a, amended in P4.01a′ |
| 0036 | Serving the app, and testing it end to end | P4.01b |
| 0037 | Design tokens and themes | P4.02a, amended in P4.02a′ |
| 0038 | Components on reka-ui | P4.02b, amended in P4.02b′, P4.02c and P4.02c′ |
| 0039 | The typed client and live properties | P4.03a, amended in P4.03a′, P4.03b and P4.03b′ |
| 0040 | The preview client | P4.05a, amended in P4.05a′, P4.05b, P4.05b′ and P4.05b″ |

The plan's later ADRs become 0041 (reports, P4.10), 0042 (devices in WSL2, P5.01), 0043 (the Tucsen driver, P5.03) and 0044 (packaging and release, P5.07).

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
