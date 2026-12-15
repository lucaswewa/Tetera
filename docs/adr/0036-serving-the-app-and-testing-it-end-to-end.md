# ADR-0036: Serving the app, and testing it end to end

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.01b

## Context

- **The app is a folder of files after its build** (ADR-0035): `index.html` and what Vite makes beside it, with a relative base and hash routes. Something must serve it, and the browser should reach the API without crossing origins.
- **teta-wot serves the Things at the root,** each at `/<thing>/…`, and takes routes of Tetera's own by `merge` (ADR-0017). Nothing answered `/` before this phase.
- **A test that a browser runs needs a server.** Shared, one test's data shows in the next; on a fixed port, two runs can't go side by side; started in-process, the browser isn't testing what ships. The server picked its port from its configuration, and said where it listened only in its log.
- **OScope** (its ADRs 0039 §7 and 0040, its W0.1 notes, read under ADR-0002) served its app from its server at the root, from a folder it was given; and found five copies of its suite side by side failing until each run had its own results folder and each server its own scratch.

## Decision

1. **The server serves the built app** from a folder, `[web] root` in the configuration (from the file's folder) or `--web <folder>` over it:
   - the folder must hold `index.html`, or the server won't start, and says why;
   - `/` and `/index.html` answer the page with `Cache-Control: no-cache`, so a new build is seen at once;
   - `/assets/{*path}` answers the build's files with `Cache-Control: max-age=31536000, immutable`, as each name holds its content's hash;
   - GET and HEAD only, the type from the extension, `X-Content-Type-Options: nosniff`; nothing lists a folder;
   - without a folder, `/` answers 404, as before.
2. **The build puts everything but `index.html` under `assets/`,** with Vite's public folder off, so these three routes are all the app needs, and none can hide a Thing. The bundle's record, `dist/.packages.json`, stays beside the page, unserved.
3. **A path that could leave the folder is refused before the disk is asked,** from the request's own URI rather than the router's decoded capture: a part that is empty or begins with a dot (so `..` and hidden files), a backslash, or anything percent-encoded, which Vite's names never are. What is left is resolved, links and all, and must still be inside the folder. Each refusal is a 404, as a missing file is.
4. **The listening line:** once its Things are built and its port bound, `tetera-server` prints `tetera-server: listening on http://<address>` on its standard output. A caller that asked for port 0 reads where it is from it.
5. **`cargo xtask app`** builds the app and the release server and serves it with `configs/tetera.toml` on 8310, or `--port`. `--dev` runs the release server without the app, then Vite on 8380, which calls the server directly through its CORS (Q75), told where by `VITE_TETERA_SERVER`; Vite runs as itself, not through npm, so the process started is the one stopped. `--smoke` runs the debug server on port 0, on the CPU with the small sensor and its own data, loads the page and each file it names, checks each one's type, and stops the server by its id.
6. **The specs are Playwright's,** 1.64.1 pinned, on its Chromium build 1248, in `web/e2e/`. **Each test has a server of its own** (Q76), started by the fixture:
   - the debug `tetera-server`, with its own configuration, data root and scratch in a folder of its own: port 0, the simulator on the CPU with the small sensor, power as dry runs;
   - ready when its listening line comes; stopped by its process's id after the test; its log attached when the test failed; its folder then removed;
   - each run of Playwright writes into a results folder of its own.
7. **Each spec names what it covers,** in a line `// Covers: <path>, …` of paths in `web/`. The gate's specs' step, at G1, runs the specs whose paths the change reaches, or every spec when it reaches the server (`tetera-server` and what it depends on), the fixture, Playwright's configuration, the app's packages, or `configs/`; it builds the debug server first. G2 runs every spec.
8. **`npm run screenshots -- <phase>`** takes the pages a phase names, light and dark, at 1440 × 900, from a server of their own, into `docs/m4/notes/img/`: pictures for the notes, not baselines (Q78).
9. **`cargo xtask doctor` checks Playwright's Chromium:** the build the installed Playwright's `browsers.json` names, the browser and its headless shell, each installed whole.

## Consequences

- **Gains:**
  - The app and the API share an origin in what ships: no CORS for the app, and the server's own URL is the app's.
  - A spec tests what ships, the built app on the real server, and its data is its own: specs and whole runs go side by side, ten copies of the suite at once in about three seconds here.
  - A change to a feature runs only the specs that cover it; a change to the server runs them all.
- **Costs:**
  - A server per test costs some half a second on the CPU with the small sensor, and memory for each.
  - The specs need the debug server and the app built first, and Chromium installed by hand, by the build Playwright names.
  - `Covers:` lines are kept by hand: a spec that forgets a path it covers isn't run when only that path changes, until the server or the fixture changes.
- **To watch:**
  - **The listening line is printed before the Things start;** a request that arrives in between waits in the port's queue until they have.
  - **`npx` fetching another Playwright** would bring another Chromium: the specs run through `npm run e2e`, the installed one.
  - **A route added beside the app's** must not be `/`, `/index.html` or under `/assets/`.

## Amendment, P4.12a: the checkpoints' workflows

- **Two Playwright projects:** `specs`, every file in `web/e2e/` but `workflows/`, which `npm run e2e` runs, so the gates' specs' step is as it was; and `workflows`, `web/e2e/workflows/`, which `npm run e2e:workflows` runs. A workflow is given 5 minutes, and each of its actions 30 s. Plain `npx playwright test` runs both. `e2e/workflows.spec.ts`, the spec of the Scan tab's workflows (P4.07c′), is a spec: the names only meet.
- **A workflow goes through a checkpoint as a person does,** on a server of its own from clean data, as a spec does: E, F and G, each one file. Its path is written once, `walk(page, way)`, and walked twice, by pointer and by keyboard alone, through `e2e/workflows/steps.ts`'s `Person`:
  - by keyboard, a tab opens by its digit (P4.04a); a control is reached by Tab, a toolbar's or a grid's by Tab and then the arrows, and a list's option by the arrows; nothing is clicked or focused by the script;
  - what has no key is said where it is walked: the system's file dialog, which Playwright's file chooser stands in for, and a double-click on the live view, for which the keyboard's path is the pad's arrows by the image.
- **Each workflow has one deliberate fault,** broken by hand once and recorded in the notes of the phase that wrote it, with the workflow's failure.
- **The workflows run whole,** at G3, `web workflows`, which is `cargo xtask web workflows`: the debug server and the fixture extensions built, the app built, then the project; not at G1 or G2. They have no `Covers:` line: a workflow crosses most of the app, so nearly any change would reach it, and the checkpoint it walks is the milestone's. Together they take about 35 s here, so a phase that changes what a checkpoint goes through runs them by hand.
- **OScope** (its W10.1, read under ADR-0002) kept a suite a checkpoint, each from clean data with one deliberate fault, and its workflow tests found five bugs its phases' own had missed. Here, P4.12a's found one: the app showing a restart from Settings as *Lost* (its notes).

## Amendment, P4.12a′: Firefox, and axe everywhere

- **Firefox for the main paths:** a project `firefox`, `npm run e2e:firefox`, runs E's and F's workflows, both ways, in Playwright's own Firefox, build 1555 for Playwright 1.64.1 (Q93, approved by the owner on 2026-12-11). Every other test stays on Chromium, as OScope's W10.1 has it. WebKit is out: the owner's browsers are Chromium's and Firefox's (Q49). G's workflow stays on Chromium: it is the gates' and Power's, not a browser's.
- **The doctor** checks each of Playwright's browsers the same way: every build `browsers.json` names for it, installed whole. Firefox is needed now, as G3 runs it and the fixture's own spec launches it.
- **The fixture** lets pass Firefox's own two lines for a socket, as it does Chromium's one: one that couldn't connect, and one open that its server cut off with no closing frame, which Firefox says was interrupted "while the page was loading", whenever it was. Its spec makes each.
- **The keyboard's steps** go back with Shift+Tab to a control before the focus. Firefox's Tab stops at the page's last control, where Chromium's goes round, so a control behind is reached as a person reaches it.
- **axe on every route and every dialog,** in both themes: a project `axe`, `web/e2e/axe/`, `npm run e2e:axe`. The specs still run axe where they check a page's states. This suite is the list that misses none: a route added to the router, or a dialog to a page, belongs in it. Its tests share one server a worker, made with what each route needs to show, as none changes it. A route is checked once it shows what it is for. A dialog is checked by itself, as it hides the page behind it from a screen reader, then closed by Escape. The restart banner's dialog has a server of its own, as a restart asked for shows on every page.
- **Both run at G3,** `web firefox` and `web axe`, after `web workflows`, as `cargo xtask web firefox|axe` runs them by hand: what they need built first, as for the workflows.

## Amendment, P4.12b: baselines, and the app's budgets

- **Baselines (Q49):** a project `baselines`, `web/e2e/baselines/`, `npm run e2e:baselines`: each of the eight tabs in each theme, sixteen pictures, compared with those kept beside the spec, in Chromium on Linux at 1440 × 900. Each test has a server of its own, with the same project and dataset made through the API, so the data is fixed; the simulator's noise has a fixed seed. What changes from run to run is masked: the live frame and its numbers, the status indicator, the times, the folders' free space, the log's records, the commit and the computer's facts. The notices are hidden by a stylesheet, as they come and go with the server's status. A pixel changed fails the test, and `--update-snapshots` makes them again, by hand, when a change means to alter a page. It runs at G3 as `web baselines`, after `web axe`.
- **The app's budgets (Q94)** are `cargo xtask perf`'s, in its app part, and never the end-to-end tests', as timings under the gates' load are noise (OScope's ADR-0059). The part builds the app and the release server, starts the server on port 0 with a copy of the shipped configuration, its data in a scratch folder and power as dry runs, and runs two scripts of `web/` against it in Chromium: `npm run latency` at once, as WSL's clock steps (R11) move the server's mapping to UTC as the minutes pass, then `npm run budgets`. Each prints `perf:` lines, judged with the server's budgets in one report. `cargo xtask perf --app` runs the part alone, and writes no baseline.

  | Measure | Budget |
  |---|---|
  | What the page loads first, gzipped | ≤ 100 kB |
  | The largest chunk, gzipped | ≤ 300 kB |
  | The whole app, gzipped, not its source maps | ≤ 1,200 kB |
  | The first frame after opening the Control tab, the median of five loads | ≤ 2 s |
  | A full-screen view never seen in deep zoom, sharp, the median of 20 | ≤ 150 ms |
  | The live view's share of the camera's frames, before and after a capture | ≥ 95% |
  | Exposure end to the page's paint, the 95th percentile | ≤ 100 ms (§6.15) |

- **The viewer says when it is sharp,** as `data-sharp`: whether the picture shown has its tiles for the view, by OpenSeadragon's own measure of that picture. The deep zoom's budget waits on it. OpenSeadragon 6.1.1's measure of the whole viewer isn't used, as it isn't weighed again when a picture is taken away.

## Alternatives considered

- **A static-file crate,** such as tower-http's `ServeDir`. A new dependency for three routes, whose refusals and caching would be its own, not the ones this ADR names.
- **Vite's proxy in development.** The Things sit at the root, so a proxy would have to list each of them; the server's CORS already answers Vite's origin (Q75).
- **History-mode routes with a fallback to the page** for every unknown path. The fallback would answer for any mistyped Thing, and hash routes need none (ADR-0035).
- **One server for the whole suite,** started by Playwright's `webServer`. Tests would share data and order would matter; and two runs side by side would need two ports chosen by hand.
- **The server in-process in Node,** or a stand-in of the API. Faster, but it tests neither the server's routes nor what the app is built against.
- **A port chosen by the test** and passed to the server. Between choosing and binding, another process can take it; port 0 and the listening line leave that to the system.
