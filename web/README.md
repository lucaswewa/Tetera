# Tetera's app

The app in the browser (M4): Vue 3, TypeScript strict, Vite, pinia, vue-router and vue-i18n. Its decisions are [ADR-0035](../docs/adr/0035-the-web-app.md) and, for serving and testing it, [ADR-0036](../docs/adr/0036-serving-the-app-and-testing-it-end-to-end.md); its phases, [M4's specs](../docs/m4/phases.md).

## Running it

On Node 24 or later, in WSL, from the repository's root:

```bash
cargo xtask app
```

Then `http://localhost:8310/` in Windows' browser: the app, built and served by the release `tetera-server` with `configs/tetera.toml`, on the API's own origin. `--port <port>` serves it on another port.

While editing:

```bash
cargo xtask app --dev
```

The release server on 8310, without the app, and Vite on 8380, which serves the app from its sources and reloads it as you edit: `http://localhost:8380/`. Vite calls the server directly, through its CORS. Ctrl-C stops both.

`cargo xtask app --smoke` builds the app and the debug server, serves it on a port of its own, loads the page and each file it names, checks their types, and stops.

## Its checks

| Script | What it does |
|---|---|
| `npm run lint` | ESLint, with the layers' rules, then Prettier's check |
| `npm run format` | Prettier, then ESLint's fixes |
| `npm run typecheck` | vue-tsc over the app, the configuration and the tests |
| `npm test` | Vitest, once |
| `npm run build` | the app, built into `dist/` |
| `npm run e2e` | the end-to-end specs, in `e2e/`, on Playwright's Chromium |
| `npm run e2e:workflows` | the checkpoints' workflows, in `e2e/workflows/`, each by pointer and by keyboard alone |
| `npm run e2e:firefox` | Checkpoints E's and F's workflows in Firefox |
| `npm run e2e:axe` | axe on every route and every dialog, in both themes, in `e2e/axe/` |
| `npm run e2e:baselines` | each tab's picture in each theme, against the one kept, in `e2e/baselines/` |
| `npm run api:generate` | the API's types, made from the debug server's document |
| `npm run api:check` | the API's types made again in memory, and the first line that differs named |
| `npm run screenshots -- <phase>` | the pages a phase names, light and dark, into `docs/m4/notes/img/` |
| `npm run latency -- [url] [frames] [overlay…]` | the live view's latency, exposure end to paint, against a running server (8310 by default), in Chromium in WSL, with the overlays named switched on |
| `npm run budgets -- [url]` | the app's budgets, against a running release server serving `dist/`, as `perf:` lines; `cargo xtask perf --app` runs it |

The gates run them when a change reaches `web/` (G1w): `cargo xtask gate quick` lints, type-checks and tests it, after `npm ci` when the lock changed since `node_modules` was made; `cargo xtask gate phase` builds it too, checks the API's types against the server's document, and runs the specs the change reaches. Tools run through these scripts or `npx --no-install`, never fetched on the fly.

## The API's types

Every call the app makes is typed from the server's own OpenAPI document ([ADR-0039](../docs/adr/0039-the-typed-client-and-live-properties.md)). `tetera-server --openapi` prints it without serving, and openapi-typescript makes [`src/api/schema.d.ts`](src/api/schema.d.ts) from it, with the API's version in [`src/api/version.ts`](src/api/version.ts). Both are committed, so the app builds without a server and a change to the API shows as a diff, and are left out of lint and formatting. After a change to the server's API, `cargo build -p tetera-server`, then `npm run api:generate`; the phase gate's `web api` step fails until then, naming the first line that differs.

## Its end-to-end specs

Playwright 1.64.1, on its Chromium build 1248 (`npx playwright install chromium` once; `cargo xtask doctor` checks it). The specs need the app built, the debug server, and the fixture extensions two specs install: `npm run build`, and `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow` from the root.

- **Each test has a server of its own,** from the fixture in [`e2e/fixtures.ts`](e2e/fixtures.ts): the debug `tetera-server` (or `TETERA_SERVER`), on a port the system picks, read from its listening line; with its own configuration, data and scratch, the simulator on the CPU with the small sensor, power as dry runs. It is stopped by its id after the test, and its log attached when the test failed.
- **The live specs run one at a time,** in one worker: the debug simulator renders each frame on every core, and a dozen servers streaming side by side starve each other's camera ([`e2e/live.spec.ts`](e2e/live.spec.ts)). The other specs run side by side.
- **A spec may start its server again on its folder, on its port, or keep its log in files** (`startServer({ folder, port, log })`), and has its process's id to freeze it; the media spec installs the fixture extension `ext-fixture-artifacts` on its own ([`e2e/extension.ts`](e2e/extension.ts)), as only an extension makes a pyramid or a volume.
- **Each run writes into its own results folder,** `test-results/<time>-<process>/`, so runs can go side by side.
- **Each spec names what it covers** in its first lines, `// Covers: src/features/shell/, index.html`, paths in `web/`, a folder ending in `/`. The phase gate runs the specs a change reaches, and every spec when the change reaches the server or the fixture extension, the fixture, Playwright's configuration or the app's packages.

### The checkpoints' workflows

Playwright's second project, `workflows`, apart from the specs, which are the first, `specs` ([ADR-0036](../docs/adr/0036-serving-the-app-and-testing-it-end-to-end.md), amended in P4.12a). Each goes through a milestone's checkpoint, E, F or G, as a person does, on a server of its own from clean data: its path written once, and walked by pointer and then by keyboard alone, through the steps in [`e2e/workflows/steps.ts`](e2e/workflows/steps.ts). By keyboard a tab opens by its digit, and a control is reached by Tab, or by Tab and the arrows in a toolbar, a grid or a list. Each has one deliberate fault it was shown to catch, in [P4.12a's notes](../docs/m4/notes/P4.12a-workflows.md).

`npm run e2e:workflows` runs them, the app and the debug server built first; `cargo xtask web workflows` builds both and runs them, and G3 does. They take about 35 s together, so a change to what a checkpoint goes through runs them by hand.

### Firefox, and axe everywhere

Two more projects, each with its own script (P4.12a′):

- **`firefox`:** E's and F's workflows, the main paths, in Playwright's own Firefox, which `cargo xtask doctor` checks is installed. Chromium is the browser of every other test, as OScope's W10.1 has it; WebKit is no browser of the owner's (Q49).
- **`axe`:** every route and every dialog in both themes, on one server for each worker made with what each route shows: a capture, a burst developed, a volume, a depth map, a report and a template. A route is checked once it shows what it is for. A dialog is checked by itself, as it hides the page behind it, then closed by Escape.

`cargo xtask web firefox` and `cargo xtask web axe` build what they need and run them; so does G3. Together they take about a minute.

### Baselines

One more project, `baselines` (P4.12b, Q49): each of the eight tabs in each theme, sixteen pictures, in Chromium on Linux at 1440 × 900, compared with those kept in `e2e/baselines/tabs.spec.ts-snapshots/`. Each test makes the same project and dataset on a server of its own; what changes from run to run is masked, and the notices hidden. A token's colour changed fails the tabs that use it. When a change means to alter a page, make them again and look at each before committing it:

```bash
npx --no-install playwright test --project=baselines --update-snapshots
```

`cargo xtask web baselines` builds what it needs and runs them; so does G3.

## Its budgets

The app's budgets are measured by `cargo xtask perf`, never by the specs, as timings under the gates' load are noise (ADR-0036's amendment for P4.12b). Its app part starts the release server with a copy of `configs/tetera.toml` on a port of its own, and runs `npm run latency`, then `npm run budgets`, against it: the bundles gzipped, the first frame after opening the Control tab, a full-screen view never seen in deep zoom, the live view's share of the camera's frames before and after a capture, and exposure to paint. `cargo xtask perf --app` runs that part alone. The figures are in [Milestone 4's baseline](../docs/performance/m4-baseline.md).

## Its layers

Five folders of `src/`, each with its own job. ESLint refuses an import across them that the table doesn't allow, and what each layer alone may touch:

| Layer | What it holds | May import | Alone may use |
|---|---|---|---|
| `ui/` | Tokens, icons and components | `ui/` | reka-ui |
| `api/` | The typed client, the Things' sockets and the preview's | `api/` | the network: `fetch`, `WebSocket`, `EventSource`, `XMLHttpRequest`, absolute URLs |
| `host/` | Storage, the page's title and visibility, the clipboard | `host/` | the browser's platform: `localStorage`, `sessionStorage`, `window.open`, `document.title` |
| `features/<name>/` | What each tab and panel does | `ui/`, `api/`, `host/`, and its own folder | |
| `app/` | The shell, the router and the strings | everything | |

A feature takes what it needs as arguments, so a test can hand it fakes. The rule is the app's own, in [`eslint/layers.js`](eslint/layers.js).

## Its look

The look is [`src/ui/tokens.css`](src/ui/tokens.css), the only file where a colour is written ([ADR-0037](../docs/adr/0037-design-tokens-and-themes.md)):

- **Roles, not shades:** `--surface-page`, `--text-muted`, `--line-field`, `--accent-text`, each with its light and dark value. Use the role a thing plays, never a value.
- **The scheme** follows the computer, unless the root's `data-theme` is `light` or `dark`. **The accent** is `data-accent`, on the root or any element, one of nine in [`src/ui/theme.ts`](src/ui/theme.ts).
- **The pairs** that may meet are in [`src/ui/pairs.ts`](src/ui/pairs.ts): text at 4.5 to 1, a control's line at 3. A test measures each from the stylesheet, in both schemes with every accent. A new pair goes in that list, and passes, before a component uses it.
- **Sizes** are in `rem`, and every `--control…` is at least 24 px; motion is `--motion-short` and `--motion-long`, zero for a reader who asks for less.
- **The look the reader chose,** a theme (System, Light or Dark) and an accent, is the store in [`src/features/theme/look.ts`](src/features/theme/look.ts), kept by the browser under `tetera.look`. The lines in [`index.html`](index.html) apply it before the first paint; a test holds them to the store's reading, so a change to one is made to both.
- **Icons** are Material Symbols, outlined, at weight 300: add a file from `@material-symbols/svg-300/outlined/` to [`src/ui/icons.ts`](src/ui/icons.ts) under the app's name for it, then `<Icon name="…" />`. Beside text it is hidden from screen readers; alone, give it a `label`.
- **The gallery,** `#/dev/gallery`, shows every token, accent and icon, with the look's chooser.

## Its controls

The controls are in [`src/ui/`](src/ui/) ([ADR-0038](../docs/adr/0038-components-on-reka-ui.md)), and on the gallery's controls page, `#/dev/gallery/controls`, in each state:

- **Every control takes the same five props,** `id`, `label`, `disabled`, `readonly` and `invalid`, with its value as `v-model`. A read-only control stays reachable by keyboard.
- **Put a control in a `Field`** for its label, a hint and an error: the field names and describes it. Alone, its `label` is its name.
- **`TextField`** for a line of text; **`NumberField`** for a number, read with a point whatever the locale, committed on Enter or when it loses focus, refused with a reason when it is out of range or not a number, and stepped by the arrows.
- **`Checkbox`** and **`Switch`,** on reka-ui, on or off as `v-model`: Space turns a checkbox, Space or Enter a switch.
- **`Button`** in four kinds, `primary` (one to a task), `outlined`, `danger` and `bare`, its label its text, an icon before it if asked; **`IconButton`,** its label required, as nothing else names it. Buttons take `id`, `label` and `disabled`, and tell a press as `click`.
- **`Select`** for one of a list, from `options`, its field written from them; **`ToggleGroup`** for one of a few, as buttons side by side, never none. On reka-ui, on the five props; read-only, reached and unchanged.
- **`Tooltip`** around a control, for a few words under the pointer and the keyboard's focus; it stays while the keyboard holds its control. `IconButton` shows its label in one.
- **`Dialog`** for a task of its own, and **`AlertDialog`** for a question to answer first, open as `v-model:open`, each with a title and a description; the focus goes back to what opened it.
- **Notices:** `useNotices().raise(level, text)` from anywhere, `info`, `success`, `warning` or `failure`; the app's one `NoticeRegion` shows them. F8 reaches them, Escape closes the one with the focus. On the gallery's page of what floats, `#/dev/gallery/overlays`.
- **What reka-ui draws at the page's root,** a list, a tooltip or a dialog, is styled in [`src/ui/layer.css`](src/ui/layer.css), as a scoped style doesn't reach it. On the gallery's choosers page, `#/dev/gallery/choosers`.
- **A form from a JSON Schema:** `read` it once, start its value with `initial`, and give both to [`SchemaForm`](src/ui/schema/SchemaForm.vue); ask its `check()` before sending `given(value)`, and give it the server's refusal as `refused`. Keep the value in a `shallowRef`: it is never changed in place. On the gallery's page of forms, `#/dev/gallery/schemas`.
- **reka-ui** only where the pattern is intricate; an HTML element as it is where it does the work.

## Its shell

The app's frame (P4.04a), [`src/app/AppShell.vue`](src/app/AppShell.vue), with its parts in [`src/features/shell/`](src/features/shell/):

- **The rail:** the tabs in [`src/app/tabs.ts`](src/app/tabs.ts), in goal.md's order, the working ones at the top and the instrument's own at the bottom; then the Status Indicator, and the connection's state in one word. Each tab is at `#/<name>`, `#/` opening Control, its page in `features/<name>/`, or in `app/` where it joins two features, as the Scan tab joins the scan and the extensions' workflows; a chunk loaded when first opened. The developer's pages, `#/dev/…`, are outside the shell.
- **A tab's page** has one `h1`, which takes the focus after a change of tab and from *Skip to the content*. A tab with a control pane puts it in [`PaneLayout`](src/ui/PaneLayout.vue)'s `pane` slot, 400 px wide, and its view in the other. A tab still to come is a [`TabPlaceholder`](src/ui/TabPlaceholder.vue) naming its phase.
- **The keyboard:** the rail is one Tab stop, moved along with the arrows, Home and End; the digits 1 to 8 open the tabs, but in a field, a list, a menu or a dialog.
- **While the server is away** for 2 s, Waiting or Lost, a page says so in the tab's place, and the tab is kept behind it, hidden. A tab whose page couldn't be loaded is asked for again once the server is back.
- **Each tab has a boundary:** what it throws stops it there, said, with *Load it again*.

## Its status, notices and jobs

The instrument's health, its jobs, and what happens, said once (P4.04b, P4.04b′):

- **The Status Indicator,** at the rail's foot, in [`src/features/status/`](src/features/status/): OK, Degraded, Fault or Unknown, the `status` Thing's roll-up as it is, each an icon and a word. Unknown until the server is first Online, while it is Lost, and once its value is 5 s old. Its count is of the notices not yet read.
- **Its panel,** [`src/app/StatusPanel.vue`](src/app/StatusPanel.vue), beside the rail: each subsystem with its level and reasons, and the notices' history ([`src/features/notices/`](src/features/notices/)), the last 100, newest first, read while it is open. Escape closes it, and the focus goes back to the indicator.
- **Notices:** the roll-up going to Degraded or Fault, and back, raised by the indicator. A feature raises what the server refused through `useNotices().refused(error)`, in the error's words; a cancel the user asked for, or a page left, is no refusal.
- **The jobs,** in the panel, from [`src/features/jobs/`](src/features/jobs/): those running and queued, from the `jobs` Thing's `active` and its socket, each with its progress, message, a Cancel and its log; and the last ten ended, with how and when. The ended are read again from `jobs.list`, never patched from the events: after a job's `changed` event says it ended, when a job leaves the active list (its event may have been dropped), and when the server is back. Each end is a notice, once; those ended before the app first read them are not.

## Its live view

The camera's frames in the Control and Live View tab (P4.05a, P4.05a′, P4.05b and P4.05b′, [ADR-0040](../docs/adr/0040-the-preview-client.md)):

- **A worker holds the preview's stream** ([`src/api/preview/`](src/api/preview/)): its socket, each frame's header and JPEG, decoded off the page's thread.
- **The page draws the newest frame,** at the next animation frame, fitted to the view ([`src/features/live/`](src/features/live/)), and only then is it acknowledged. The view asks for frames its own size in device pixels.
- **It draws with WebGL2,** one textured quad, or on a 2D canvas where the browser refuses WebGL2. A lost context is made again, and the frame shown drawn again. The view's `data-renderer` says which.
- **It zooms and pans:** the wheel zooms about the pointer, a drag pans, and on the focused view `+` and `−` zoom, `0` fits and `1` shows one to one. The view asks for the region it shows, and draws each frame where its header says its region is; past one to one, the frame's pixels are squares. One transform does it all ([`src/features/live/view.ts`](src/features/live/view.ts)).
- **Its overlays,** switched from the toolbar beside Start and Stop, are elements over the canvas placed through that transform, so they follow the frame ([`LiveOverlays.vue`](src/features/live/LiveOverlays.vue)): the crosshair through the frame's centre, and an ROI. The ROI is drawn with Shift held, moved by a drag or the arrows, and stretched by its corners; the server works out its statistics, as `preview.statistics_region` says, and the view shows them once they are its own ([`roi.ts`](src/features/live/roi.ts)). The histogram, saturation and the profiles read the rest of `preview.statistics`, followed while one of them is on ([`readings.ts`](src/features/live/readings.ts)): each colour's histogram in a panel over the view's corner ([`LiveHistogram.vue`](src/features/live/LiveHistogram.vue)); the server's mask of saturated cells; and the profiles through a point a click picks, written as `statistics_region`'s row and column.
- **Start and Stop** start and stop the camera, the button as the camera's `streaming` says: disabled until it is known, while the connection is lost, and while it is asked. A refusal is a notice in the server's words.
- **Its numbers:** the rate; exposure to acknowledgement, the server's; receipt to paint, the page's own; and the zoom, 100 % at one to one. The view says when no frame has come for three frame gaps and at least 2 s, the rate then 0, or that the camera is stopped.
- **It rests** while the page is hidden, or while the shell hides the tab as the server is lost, its session closed on the server; leaving the tab stops it.
- **Its latency,** exposure end to paint, is measured by `npm run latency`, outside the specs: on this PC, 46 to 56 ms at the 95th percentile on the release server, against §6.15's 100 ms. Against a server started just before: the server maps its clock to UTC as it starts, and WSL steps its wall clock within a minute. When the page's measure and the server's own are over 100 ms apart, it says the clocks disagree, and gives no verdict.

## Its rules

- **Routes are hashes,** `#/…`, and the build's base is relative: the same build runs at a server's root or under a folder. Each tab is its own chunk, loaded when first opened.
- **Every string goes through vue-i18n,** by its key, from [`src/app/strings/en.ts`](src/app/strings/en.ts).
- **A colour is written only in `src/ui/tokens.css`;** a test reads every other file in `src/` and refuses one.
- **A spec fails on an uncaught error in its page, or an error or warning on its console,** but the browser's own line for a call the server refused, which the page shows, unless it was for one of the app's files, its line for a socket that couldn't connect, which the page shows as the connection Lost, its line for a call that a server that is gone refused: a read, whose value the page marks stale, or a tab's page, which the shell asks for again once the server is back, and headless Chromium's warning as it reads a WebGL canvas back to show it; and it asks for less motion ([`e2e/fixtures.ts`](e2e/fixtures.ts)). **axe** checks a page with `axeFaults(page)`, or what is open over it with `axeFaults(page, selector)` ([`e2e/axe.ts`](e2e/axe.ts)).
- **A unit test fails on any console output,** as Vue and its libraries say there what is wrong, and what it mounts is unmounted after it ([`test/setup.ts`](test/setup.ts)).
- **Packages are added** with `npm install --before=<two weeks ago>`, each under a licence the owner allows (ADR-0002), and named in the phase's notes.
