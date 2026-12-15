# Milestone 4: manual tests

How to try each phase by hand, in the app. The agent runs each phase's entry and records the result in the phase's notes, with its screenshots. The owner runs the milestone's checkpoints (Q43).

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it. A page is opened in a browser on Windows, at `http://localhost:8310/` from `cargo xtask app`, or at `http://localhost:8380/` from `cargo xtask app --dev`; manual checks that need a port of their own use 8311–8319.

## P4.01a: The app's workspace

- **Prerequisites:** Node 24 or later, and npm.
- [ ] `cargo xtask doctor` — expect `node` and `npm` found, both needed now.
- [ ] `cd web && npm ci && npm run dev`, then `http://localhost:8380/` in Windows' browser — expect the first page, in the system's theme: **Tetera**, and *The app is being built. Its first tabs arrive during Milestone 4.* The address ends in `#/`.
- [ ] In `web/`, `npm run lint && npm run typecheck && npm test && npm run build` — expect each to pass: Vitest's 14 tests in 2 files, and the build in `dist/`, the welcome page in a chunk of its own.
- [ ] A string changed in `web/src/app/strings/en.ts`, then `cargo xtask gate quick` — expect *The app, in `web/`* in the summary's *What the change reaches*, and the steps `web lint`, `web types` and `web tests` passed; `web npm ci` skipped, as `node_modules` was made from the lock. Put the string back.
- [ ] `echo '{}' > web/node_modules/.tetera-lock.json`, then `cargo xtask gate quick` with the change above — expect `web npm ci` to run, *the lock changed since `node_modules` was made*, and the next run to skip it.
- [ ] A change to docs alone, then `cargo xtask gate quick` — expect one skipped step, `web`: *the change reaches no file of the app, in `web/`*.
- [ ] **Broken on purpose:** in `web/src/features/welcome/WelcomePage.vue`'s script, `fetch('/x')`. Expect `npm run lint` to fail: *Unexpected use of 'fetch'. Only `api/` uses the network (ADR-0035).* Put it back.
- [ ] **Broken on purpose:** a file `web/src/ui/a.ts` holding `export * from '../api/x'`. Expect `npm run lint` to fail: *`ui/` may not import from `api/`*. Remove it.

## P4.01a′: The app's licences and advisories

- **Prerequisites:** as P4.01a's; in `web/`, `npm ci` and `npm run build`.
- [ ] `cat web/dist/.packages.json` — expect 19 packages, each with its version: `vue` and its four parts (`@vue/reactivity`, `-runtime-core`, `-runtime-dom`, `-shared`); pinia, vue-router, vue-i18n and its three `@intlify` parts; and the devtools' seven, which pinia and vue-router import and production leaves out.
- [ ] `cargo xtask web licences` — expect *what ships (19): MIT 19*, the tools' counts by licence, and *Every licence is allowed.*
- [ ] `cargo xtask web advisories` — expect each tool's advisory ignored, with the owner's reason and date, none refused, and none in what ships.
- [ ] **Broken on purpose:** in `web/node_modules/vue/package.json`, `"license": "GPL-3.0-only"`. Expect `cargo xtask web licences` to fail, naming *vue@3.5.46: `GPL-3.0-only` isn't allowed in what ships*. Then `npm ci` puts it back.
- [ ] **Broken on purpose:** in `web/dist/.packages.json`, add `{"name": "cross-spawn", "version": "7.0.6"}`, as if it shipped. Expect `cargo xtask web advisories` to refuse its three advisories, *it ships*, listed or not. Then `npm run build` puts it back.
- [ ] **Broken on purpose:** take one section out of `web/advisories.toml`. Expect `cargo xtask web advisories` to refuse that advisory, *not in advisories.toml*. Put it back.
- [ ] `cargo xtask gate phase` on a change to `web/` — expect `web licences` and `web advisories` passed after `web build`, and `web stress`: *Vitest × 3 on 3 slots of 2 CPUs; 0 failed*.

## P4.01b: The app served, and tested end to end

- **Prerequisites:** as P4.01a′'s; Playwright's Chromium, `npx playwright install chromium` in `web/` once (`cargo xtask doctor` says whether it's there).
- [ ] `cargo xtask app --port 8311` — expect the app's build, the release server's, then *tetera-server: listening on http://127.0.0.1:8311*. In Windows' browser, `http://localhost:8311/`: the first page, *Tetera*, from the server. In its network panel, the page `no-cache` and each file under `assets/` `max-age=31536000, immutable`. Ctrl-C stops it.
- [ ] `curl -sI http://localhost:8311/assets/<the script's name>` — expect `200`, `text/javascript; charset=utf-8`, and no body. `curl -s -o /dev/null -w '%{http_code}\n' --path-as-is http://localhost:8311/assets/../index.html`, and with `%2e%2e%2f` for `../` — expect `404` each. `curl -X POST …/index.html` — expect `405`.
- [ ] `cargo run -p tetera-server -- --web /tmp` — expect it not to start: *the app's folder /tmp holds no index.html: build the app first*.
- [ ] `cargo xtask app --dev --port 8312` — expect the release server on 8312, its listening line, then Vite on 8380. `http://localhost:8380/`: the first page, from Vite. Ctrl-C stops both: nothing left on 8312 or 8380 (`ss -ltnp | grep -E '8312|8380'`).
- [ ] `cargo xtask app --smoke` — expect the page and each file it names, each `200` with its type, then *app --smoke: pass*.
- [ ] In `web/`, `npm run e2e` — expect 2 passed, each test with a server of its own, and a results folder of the run's own under `test-results/`.
- [ ] `npx playwright test --repeat-each 10 --workers 10` — expect 20 passed, ten at a time, and no `tetera-e2e-*` folder left in `/tmp`.
- [ ] Five whole runs side by side: `for i in 1 2 3 4 5; do npm run e2e & done; wait` — expect each to pass, in five results folders.
- [ ] **Broken on purpose:** in `web/e2e/server.ts`, one data root for every server, `join(tmpdir(), 'tetera-e2e-shared')`. Expect `e2e/servers.spec.ts` to fail, *the other server has its own data*, as the other server sees the project. Put it back, and remove `/tmp/tetera-e2e-shared`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/web.rs`, `inside` joining the path it was asked with no check. Expect `cargo test -p tetera-api --lib web::` to fail on `/assets/../../secret.txt`. Put it back.
- [ ] `npm run screenshots -- p4.01b` — expect `docs/m4/notes/img/p4.01b-welcome-light.png` and `-dark.png`, 1440 × 900. An unknown phase: its usage, and exit 2.
- [ ] `cargo xtask doctor` — expect *chromium: build 1248, for the app's specs*.
- [ ] `cargo xtask gate phase` on a change to `crates/tetera-api/` — expect *Every end-to-end spec: the server is reached*, `web e2e server` then `web e2e` passed after `web build`.

## P4.02a: Tokens, and their contrast

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/` in Windows' browser — expect the first page: in light, the title magenta (`#b41d73`) over grey text; in dark, the page `#1f1f1f` and the title plain. In Windows' Settings, Personalisation, Colours, switch the mode: the page follows without a reload.
- [ ] In the browser's developer tools, on `<html>`: `data-theme="dark"` — expect dark whatever the computer's mode; `data-accent="fern"`, in light — expect the title green (`#456a3a`). Remove both: magenta, following the computer.
- [ ] `curl -s http://localhost:8311/assets/<the stylesheet>` — expect `light-dark(` and `color-mix(in srgb` as written, and no `lightningcss`.
- [ ] In `web/`, `npm test` — expect every test to pass, among them the pairs in light and dark with each of the ten roots.
- [ ] `npm run e2e` — expect 7 passed: each colour token in Chromium against the reader, in both schemes with each accent; the stylesheet as shipped; the computer's scheme; the fixture's two.
- [ ] `npx playwright test --repeat-each 10 --workers 10` — expect 70 passed.
- [ ] **Broken on purpose:** in `src/ui/tokens.css`, `--text-muted`'s light value `#8c8c8c`. Expect `npm test` to fail ten tests, each naming *--text-muted on --surface-…*, its ratio, *light* and the accent. Put it back.
- [ ] **Broken on purpose:** in `src/ui/css.ts`'s `mix`, the two weights swapped. Expect its unit test and the pairs to fail, and `e2e/tokens.spec.ts` with *Chromium … the reader …*. Put it back.
- [ ] **Broken on purpose:** in `src/features/welcome/WelcomePage.vue`, `color: #5c5c5c`. Expect `npm test` to fail: *…/WelcomePage.vue: #5c5c5c*. Put it back.
- [ ] **Broken on purpose:** in `e2e/fixtures.ts`, the page's errors not checked. Expect `e2e/fixtures.spec.ts` to fail, *Expected to fail, but passed*. Put it back.
- [ ] **Broken on purpose:** in `vite.config.ts`, `cssTarget: 'es2023'`, then `npm run build`. Expect `e2e/tokens.spec.ts` to fail on the stylesheet as shipped, *var(--lightningcss-light…*. Put it back, and build again.
- [ ] `npm run screenshots -- p4.02a` — expect the first page, light and dark.
- [ ] `cargo xtask gate phase` — expect `web e2e` to run every spec, as the fixture changed.

## P4.02a′: Themes, icons and the gallery

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/#/dev/gallery` in Windows' browser — expect the gallery: the look's chooser, every colour token as a swatch, the nine accents, the type, every other token's value, and four icons.
- [ ] Theme *As the computer is*: in Windows' Settings, Personalisation, Colours, switch the mode — expect the page and *In use* to follow without a reload. Choose *Light* with the computer dark — expect light. Choose *Dusk blue* — expect the titles and fills in dusk.
- [ ] Reload — expect the same look from the first frame, with no flash of the computer's scheme.
- [ ] In the developer tools' Network panel, reload — expect every request to `localhost:8311`, and none for an `.svg`.
- [ ] In the developer tools' Application panel, Local storage: `tetera.look` — expect `{"theme":"light","accent":"dusk"}`. Make it `{"theme":"sepia"}` and reload — expect *As the computer is*, and magenta.
- [ ] In `web/`, `npm test` — expect every test to pass, among them the lines in `index.html` against the store's reading.
- [ ] `npm run e2e` — expect 10 passed: among them the look chosen and kept over a reload, System following the computer, and the first frame with the app's script held back.
- [ ] `npx playwright test e2e/look.spec.ts --repeat-each 10 --workers 10` — expect 30 passed.
- [ ] **Broken on purpose:** in `src/features/theme/look.ts`'s `choose`, the line that keeps the look removed. Expect `npm test` to fail two tests: *…keeps the whole look…* and *…the gallery chooses it*. Put it back.
- [ ] **Broken on purpose:** in `index.html`, the `<script>` in the head removed, then `npm run build`. Expect `e2e/look.spec.ts`'s first frame to fail, the root `{}`. Put it back, and build again.
- [ ] `npm run screenshots -- p4.02a2` — expect the gallery, light and dark, whole to its icons.
- [ ] `cargo xtask gate phase`, and, as the lock file changed, `cargo xtask gate checkpoint`.

## P4.02b: The fields

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/#/dev/gallery/controls` in Windows' browser — expect each field enabled, disabled, read-only and invalid, and two alone; each value beside it.
- [ ] By keyboard alone, Tab from the page's top — expect the link, then each field but the disabled ones, in order, each with the focus ring.
- [ ] In *Number, Enabled*, type `12.5` — expect the value beside it unchanged; press Enter — expect *Value: 12.5*. Press the up arrow — expect 13.
- [ ] Type `1,5` and press Tab — expect *Use a point for decimals, as in 2.5* in red, the field's border red, the value still 13. Shift+Tab back, type `101`, Enter — expect *At most 100*. Escape — expect 13 back, and no message.
- [ ] *Read-only*: reach it by Tab, type and press the arrows — expect nothing to change. *Disabled*: never reached.
- [ ] With a screen reader (Narrator), on *Number, Enabled*: expect its name *Enabled*, its hint, *spin button*, and a refusal read out when Enter is pressed on `101`.
- [ ] In `web/`, `npm test` — expect every test to pass.
- [ ] `npm run e2e` — expect 18 passed, the axe checks among them.
- [ ] `npx playwright test e2e/controls.spec.ts --repeat-each 10 --workers 10` — expect 50 passed.
- [ ] **Broken on purpose:** in `src/ui/Field.vue`, the `provide(FIELD, …)` taken out. Expect six unit tests to fail, and axe in both themes with *label (critical)*. Put it back.
- [ ] **Broken on purpose:** in `src/ui/number.ts`, the check against `max` taken out. Expect three unit tests and the keyboard spec to fail. Put it back.
- [ ] **Broken on purpose:** in `e2e/fixtures.ts`, the console check taken out. Expect *Expected to fail, but passed* for the error and the warning. Put it back.
- [ ] `npm run screenshots -- p4.02b` — expect the controls page, light and dark.
- [ ] `cargo xtask gate phase`, and, as the lock file changed, `cargo xtask gate checkpoint`.

## P4.02b′: Buttons, checkboxes and switches

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/#/dev/gallery/controls` in Windows' browser — expect the checkbox and the switch enabled, disabled, read-only and invalid, and each alone, on; then four kinds of button and an icon button, enabled and disabled.
- [ ] By keyboard alone, Tab from the page's top — expect the fields, each checkbox and switch but the disabled, those alone, then *Start*, *Calibrate*, *Delete*, *Cancel* and the close button, each with the focus ring; no disabled one reached.
- [ ] On *Checkbox, Enabled*: Space — expect it ticked and *Value: true*; Enter — expect no change. Tab to *Read-only*, Space — expect no change. Click the label *Enabled* — expect it unticked.
- [ ] On *Switch, Enabled*: Space, then Enter — expect on, then off. *Read-only*: Space — expect no change.
- [ ] On *Start*, Enter; on *Calibrate*, Space; click the close button — expect *Value* to name each in turn. Hover *Delete* — expect its line doubled.
- [ ] With a screen reader (Narrator), on each: expect *checkbox* or *switch* with its label, its hint, and on or off; on *Read-only*, listen for *read-only*, and record whether it is said; on the close button, *Close, button*.
- [ ] In Windows' contrast themes (Settings, Accessibility, Contrast themes) — expect every button's edge drawn.
- [ ] In `web/`, `npm test` — expect every test to pass. `npm run e2e` — expect 21 passed.
- [ ] `npx playwright test e2e/controls.spec.ts --repeat-each 10 --workers 10` — expect 80 passed.
- [ ] **Broken on purpose:** in `src/ui/IconButton.vue`, the `:aria-label` taken out. Expect three unit tests to fail, and axe in both themes with *button-name (critical)*. Put it back.
- [ ] **Broken on purpose:** in `src/ui/Switch.vue`, `if (!props.readonly)` taken out. Expect a unit test and the switch's spec to fail. Put it back.
- [ ] `npm run screenshots -- p4.02b2` — expect the controls page, light and dark.
- [ ] `cargo xtask gate phase`, and, as the lock file changed, `cargo xtask gate checkpoint`.

## P4.02c: Choosers and the tooltip

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/#/dev/gallery/choosers` in Windows' browser — expect a select and a toggle group each enabled, disabled, read-only and invalid, each alone, then a button and two icon buttons under *Tooltips*.
- [ ] By keyboard alone, Tab from the page's top — expect each select and group but the disabled, the group reached on its chosen button, then *Capture*, the palette and the close button, each with the focus ring.
- [ ] On *Select, Enabled*: Enter — expect the list under the field, *10×* ticked. Down twice, Enter — expect *40×* and *Value: "o40"*, with no *Choose one* for a moment. Open it again: Down past *40×* — expect *60× oil* passed over, switched off. Escape — expect no change.
- [ ] On *Select, Read-only*: Enter, Space, Down, and a click — expect it never to open.
- [ ] On *Toggle group, Enabled*: Right, then Space — expect *2 × 2* chosen. Space again — expect it still chosen. On *Read-only*: Right, Space — expect no change.
- [ ] Make the window short, scroll to the top, then Tab to *Capture* — expect the page to scroll it into view and its tooltip to stay. Escape — expect it gone. Tab — expect *Settings* over the palette. Click *Capture* — expect no tooltip once the pointer leaves it.
- [ ] Hover the close button — expect *Close* after half a second.
- [ ] With a screen reader (Narrator): on *Capture*, expect its name and then its tooltip's words; on the palette, *Settings, button*, said once; on a group, its label, and on its buttons, *pressed* or *not pressed*. On *Select, Read-only*, listen for *read-only*, and record whether it is said.
- [ ] In Windows' contrast themes — expect the list's and the tooltip's edges drawn, the chosen option ticked, the option under the keys outlined, and the chosen toggle underlined.
- [ ] In `web/`, `npm test` — expect every test to pass. `npm run e2e` — expect 30 passed.
- [ ] `npx playwright test e2e/choosers.spec.ts --repeat-each 10 --workers 10` — expect 90 passed.
- [ ] **Broken on purpose:** in `src/ui/Tooltip.vue`, `open` as `pointed.value` alone. Expect the tooltip's spec to fail, finding no tooltip after Tab. Put it back.
- [ ] **Broken on purpose:** in `src/ui/Select.vue`, the field's text as reka-ui's `<SelectValue>`. Expect two unit tests to fail, and the flash spec, which saw *Choose one*, most runs. Put it back.
- [ ] `npm run screenshots -- p4.02c` — expect the choosers page, its list open, and a tooltip, light and dark.
- [ ] `cargo xtask gate phase`.

## P4.02c′: Dialogs and notices

- **Prerequisites:** as P4.01b's.
- [ ] `cargo xtask app --port 8311`, then `http://localhost:8311/#/dev/gallery/overlays` in Windows' browser — expect *Rename the slide…* and *Delete the slide…*, then *Tell*, *Succeed*, *Warn* and *Fail*.
- [ ] Tab to *Rename the slide…*, Enter — expect the page dimmed, the dialog in the middle, the focus in *Name*. Tab round it — expect *Cancel*, *Rename*, then *Name* again, never the page. Type a name, Enter on *Rename* — expect *Named:* to show it, and the focus back on *Rename the slide…*. Open it again, Escape — expect no change, the focus back.
- [ ] Open it with the mouse, click beside it — expect it closed, the focus on its button.
- [ ] Tab to *Delete the slide…*, Enter — expect the question, the focus on *Cancel*. Click beside it — expect nothing. Escape — expect *Deleted: 0*. Open it again, Tab, Enter on *Delete* — expect *Deleted: 1*, the focus back.
- [ ] Click *Tell*, *Succeed*, *Warn* and *Fail* — expect three notices at the bottom right, each with its stripe and icon, and the fourth when one goes. Leave the pointer away — expect *Tell*'s and *Succeed*'s gone after six seconds, *Warn*'s and *Fail*'s staying. Rest the pointer on a new *Tell* — expect it to stay while the pointer does.
- [ ] Raise two failures, press F8 — expect the focus on the first notice. Tab — its close button; Tab — the next notice; Escape — expect that one gone and the focus on the other; Escape — expect none left and the focus back where it was. With a notice shown, Escape on the page or in a dialog — expect it to stay.
- [ ] With a screen reader (Narrator): raise each — expect each read out as it shows, *Warning:* and *Failed:* at once; open each dialog — expect its title and description read; on a notice, its level and its text.
- [ ] In Windows' contrast themes — expect each notice's and each dialog's edge drawn.
- [ ] In `web/`, `npm test` — expect every test to pass. `npm run e2e` — expect 39 passed.
- [ ] `npx playwright test e2e/overlays.spec.ts --repeat-each 10 --workers 10` — expect 90 passed.
- [ ] **Broken on purpose:** in `src/ui/opener.ts`, `opener.focus()` taken out. Expect four unit tests to fail, and three specs, the focus nowhere after a dialog closes. Put it back.
- [ ] **Broken on purpose:** in `src/ui/NoticeRegion.vue`, every shown notice closed on any Escape, as reka-ui's did. Expect a unit test and two specs to fail. Put it back.
- [ ] `npm run screenshots -- p4.02c2` — expect the notices, the dialog and the alert dialog, light and dark.
- [ ] `cargo xtask gate phase`.

## P4.03a: The typed client

- **Prerequisites:** as P4.01b's; the debug server built, `cargo build -p tetera-server`.
- [ ] `target/debug/tetera-server --openapi > /tmp/openapi.json` — expect it done within a second, without serving; the file to begin `{"openapi":"3.1.0"`; and no `tetera-openapi-*` folder left in `/tmp`. Again — expect the same bytes. With `--check` too — expect exit 2, *cannot be used with*.
- [ ] `cargo xtask app --port 8311`, then `curl -s http://127.0.0.1:8311/openapi.json` — expect the same document as `--openapi`'s, though the server's configuration is another.
- [ ] In `web/`, `npm run api:check` — expect *in step with the server's document*.
- [ ] In `crates/tetera-api/src/camera.rs`, the exposure's description changed; `cargo build -p tetera-server`; `npm run api:check` — expect exit 1, and `src/api/schema.d.ts:<line> is "…", where the document makes "…"` with the old words and the new. `npm run api:generate` — expect `git diff` to show those lines alone. Put the description back, build, and generate — expect `git status` clean, and the check in step.
- [ ] With the client, against the server on 8311: the camera's properties read; `start_streaming` followed to its end, then `stop_streaming`; a white balance without green and blue written — expect `invalid`, the fields `green` and `blue`; an exposure of 50,000 ms — expect the camera's own words; a far, slow move, given up — expect it `cancelled` on the server, and the stage still.
- [ ] In `web/`, `npm test` — expect every test to pass. `npm run e2e` — expect 44 passed.
- [ ] `npx playwright test e2e/contract.spec.ts --repeat-each 10 --workers 10` — expect 50 passed.
- [ ] **Broken on purpose:** in `scripts/api.ts`, `firstDifference` finding nothing. Expect five of the script's tests to fail, the stale types passing among them. Put it back.
- [ ] **Broken on purpose:** in `src/api/actions.ts`, the `cancel` after an abort taken out. Expect two unit tests and two specs to fail, the moves left running. Put it back.
- [ ] `cargo xtask gate phase` — expect `web server`, then `web api` passed, before `web e2e`.

## P4.03a′: The media routes, and the page of Things

- **Prerequisites:** as P4.03a's; the fixture extension built too, `cargo build -p tetera-server -p ext-fixture-artifacts`; the app built, `npm run build` in `web/`.
- [ ] A debug server on 8311 serving `web/dist`, its log in files (`[log] file = { dir = "logs", name = "tetera.log" }`). Open `http://127.0.0.1:8311/#/dev/things` — expect the twenty Things as links.
- [ ] Choose the camera — expect its thirteen properties read, none *Reading…*; exposure 10, streaming `false`.
- [ ] Write an exposure of 50000 with Enter — expect *the camera exposes 0.1 to 10000 ms, not 50000* under its field, the field invalid. Write 20 — expect 20 read back, the refusal gone. Write 10 back.
- [ ] By keyboard, from `start_streaming`'s input, Tab to Run and Enter — expect *Completed: null*, streaming `true`. Again — expect *Failed: busy: the camera is streaming already*. `stop_streaming` the same way — expect *Completed: null*, streaming `false`.
- [ ] On the stage, `move_to` `{"x": 90000, "y": 2000, "z": 1002, "speed": 100}`, Run, then Cancel while *Running…* — expect *Cancelled*, the Cancel button gone; Read again — expect moving `false`, x far short of 90,000.
- [ ] Choose each Thing in turn — expect every property read, none unread.
- [ ] Tab from the top of the camera's page — expect the Things' links, Read again, each writable property's field then its Write, each action's input then its Run.
- [ ] The browser's console — expect only its own line for the refused write, *Failed to load resource: … 422*.
- [ ] Stop the server by its id — expect *stopped*, 8311 free, and its log in `logs/tetera.log`.
- [ ] In `web/`, `npm test` — expect 241 passed. `npm run e2e` — expect 56 passed.
- [ ] `npx playwright test e2e/things.spec.ts e2e/media.spec.ts e2e/fixtures.spec.ts --repeat-each 15 --workers 8` — expect 255 passed.
- [ ] **Broken on purpose:** in `src/api/media.ts`, the header's size read from byte 13. Expect six unit tests and the volume's spec to fail. Put it back.
- [ ] **Broken on purpose:** in `e2e/fixtures.ts`, `appFile` matching nothing. Expect the missing asset's test *expected to fail, but passed*. Put it back.
- [ ] `cargo xtask gate phase` — expect `web server` to build `ext-fixture-artifacts` too, and every spec run.

## P4.03b: The sockets, and the connection

- **Prerequisites:** as P4.03a′'s.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8311/#/dev/things/stage` — expect *Connection: Waiting*, then *Online* within a second, a green dot.
- [ ] Stop the server by its id (SIGTERM) — expect *Lost* at once, a red dot; on the console, only the browser's lines for its tries to connect again.
- [ ] Start it again on 8311 — expect *Online* within a second or two, without a reload.
- [ ] Freeze it, `kill -STOP <id>` — expect *Lost* 3 s later. `kill -CONT <id>` — expect *Online* at once.
- [ ] Kill it, `kill -KILL <id>` — expect *Lost* at once. Start it again — expect *Online*, the page never reloaded.
- [ ] Stop the server by its id — expect 8311 free.
- [ ] In `web/`, `npm test` — expect 266 passed. `npm run e2e` — expect 63 passed.
- [ ] `npx playwright test e2e/sockets.spec.ts e2e/things.spec.ts e2e/fixtures.spec.ts --repeat-each 10 --workers 8` — expect 190 passed.
- [ ] **Broken on purpose:** in `src/api/sockets.ts`, what a socket asked for not forgotten when it closes, so that it asks for nothing when it opens again. Expect two unit tests, and the restarted server's spec and page, to fail, the connection Lost. Put it back.
- [ ] **Broken on purpose:** in `src/api/connection.ts`, no timer for the silence. Expect two unit tests, and the frozen server's spec, to fail. Put it back.

## P4.03b′: Live properties

- **Prerequisites:** as P4.03b's.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8311/#/dev/things/camera` — expect each value, and *Connection: Online*.
- [ ] `curl -X PUT -H 'content-type: application/json' -d 12 http://127.0.0.1:8311/camera/exposure` — expect the exposure to show 12 within a second, the page untouched.
- [ ] Write 50000 to the exposure on the page — expect it shown, then back as it was, with *the camera exposes 0.1 to 10000 ms, not 50000* under the field.
- [ ] Choose the stage; `curl -X PUT -H 'content-type: application/json' -d 2500 http://127.0.0.1:8311/stage/speed` — expect 2500 at once, told by its socket, not read.
- [ ] Move the stage from another client, `curl -X POST -H 'content-type: application/json' -d '{"x": 2500, "y": 2000, "z": 1002}' http://127.0.0.1:8311/stage/move_to` — expect the position to change as it moves, and to end at the stage's own.
- [ ] Back on the camera, stop the server by its id — expect *Lost* at once, and 5 s later the values read each second marked *Stale*, still shown; those its socket tells marked too.
- [ ] Start it again on 8311 — expect *Online*, the marks gone, and the exposure the new server's 10, without a reload. On the console, only the browser's lines for its tries to connect again, and at most one refused read for each property.
- [ ] Stop the server by its id — expect 8311 free.
- [ ] In `web/`, `npm test` — expect 302 passed. `npm run e2e` — expect 65 passed.
- [ ] `npx playwright test e2e/things.spec.ts e2e/fixtures.spec.ts e2e/sockets.spec.ts --repeat-each 10 --workers 8` — expect 210 passed.
- [ ] **Broken on purpose:** in `src/api/live.ts`, no read when a property's socket opens. Expect six unit tests, the W2.2 write just before the socket opened among them, and the spec of a value told without a read, to fail. Put it back.
- [ ] **Broken on purpose:** in `src/api/live.ts`, `lose` doing nothing, so that reads go on while the connection is Lost. Expect two unit tests, and the restart spec, its refused reads counted, to fail. Put it back.

## P4.04a: The shell

- **Prerequisites:** as P4.03b's.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8311/` — expect `#/control`, *Control and Live View · Tetera* as the window's title, the eight tabs in the rail, Control filled with the accent, and *Online* at the rail's foot.
- [ ] Press Tab — expect *Skip to the content*; Enter — expect the focus on *Control and Live View*.
- [ ] Shift+Tab twice, then Tab — expect the rail, on Control. ArrowDown — expect Scan focused, Control still open; Enter — expect `#/scan`, its heading focused, the window *Scan workflow · Tetera*. End, Home, and the arrows round from end to end — expect the focus to follow; Tab — expect to leave the rail.
- [ ] Away from a field, press 1 to 8 — expect each tab in the rail's order; Control, Scan, Gallery and Workspace with a pane 400 px wide, the others without.
- [ ] Click each tab — expect it opened.
- [ ] Open Control in a second window, and nothing else there. Stop the server by its id — expect *Lost* at once, and 2 s later *The server isn't answering* in the tab's place. In the second window, press Gallery — expect nothing but the page, Control still marked.
- [ ] Start the server again on 8311 — expect *Online*, the page gone, Control as it was, and in the second window Gallery, loaded. On the console, only the browser's lines for its tries to connect again, and Gallery's file.
- [ ] Make the window 560 px tall — expect the rail to scroll; at 720 px, to fit.
- [ ] Stop the server by its id — expect 8311 free.
- [ ] In `web/`, `npm test` — expect 325 passed. `npm run e2e` — expect 72 passed.
- [ ] `npx playwright test e2e/shell.spec.ts e2e/fixtures.spec.ts --repeat-each 10 --workers 8` — expect 170 passed.
- [ ] `npm run screenshots -- p4.04a` — expect the control, settings, rail and away pictures, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/shell/away.ts`, the page shown at once, without the 2 s wait. Expect the start-up spec, *the page without a server never flashes as the app opens*, to fail. Put it back.
- [ ] **Broken on purpose:** in `src/features/shell/ShellRail.vue`, every tab a Tab stop and no keys of its own. Expect the keyboard spec to fail. Put it back.

## P4.04b: The status, and notices

- **Prerequisites:** as P4.04a's.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8311/` — expect, at the rail's foot above *Online*, the Status Indicator: an icon over *OK* or *Degraded*, within a second of *Online*. In WSL the clock check often makes it Degraded.
- [ ] Focus the indicator, and press Enter — expect the panel beside the rail, 400 px wide, its heading *Status* focused: camera, stage, gpu, disks, jobs, wsl and extensions, each with an icon, its level as a word, and its reasons; *As read at* a time that moves each second; and *No notices yet*.
- [ ] Escape — expect the panel closed, the focus on the indicator. Open it again and press its close button; then open it and press the indicator — expect each to close it, the focus on the indicator.
- [ ] In a second window, on `#/dev/things/simulation`, run `inject` with `{"imperfection": "stage_alarm"}`; then on `#/dev/things/stage`, run `move_by` with `{"dx": 10, "dy": 0, "dz": 0}` — expect the move *Failed: hardware: the stage is in alarm…*, and that window's notice saying so. In the first window, within a second, expect the indicator at *Fault* with a count of 1, read out *Status: Fault, 1 new notice*, and the notice *The instrument is at Fault: stage: in alarm: home it to clear it*, which stays.
- [ ] In the second window, run the stage's `home` with `null` — expect the first window's indicator back to OK or Degraded, a notice saying so, and a count of 2. Open the panel — expect both in the history, newest first, with their times, and the count gone.
- [ ] In the second window, on `#/dev/things/camera`, run `start_streaming` twice — expect *Failed: busy: the camera is streaming already*, and a notice in the same words. Run `stop_streaming`. Open `#/control` there, and the panel — expect the refusal and the move's failure in its history, once each.
- [ ] Stop the server by its id — expect *Lost*, and the indicator *Unknown* with it. Start it again on 8311 — expect the level back within a second or two of *Online*; a notice only if it isn't the level from before.
- [ ] Stop the server by its id — expect 8311 free.
- [ ] In `web/`, `npm test` — expect 349 passed. `npm run e2e` — expect 76 passed.
- [ ] `npx playwright test e2e/status.spec.ts e2e/shell.spec.ts e2e/things.spec.ts --repeat-each 10 --workers 8` — expect 190 passed.
- [ ] `npm run screenshots -- p4.04b` — expect the indicator and panel pictures, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/status/StatusIndicator.vue`, the level shown by its colour alone: the word gone from the button and from its name. Expect the indicator's unit tests and the status spec's *read out as a word* to fail. Put it back.

## P4.04b′: The jobs

- **Prerequisites:** as P4.03a′'s: the fixture extension built, `cargo build -p tetera-server -p ext-fixture-artifacts`, and the app, `npm run build` in `web/`.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. In `web/`, install the fixture extension: `node -e "import('./e2e/extension.ts').then((m) => m.installFixture('http://127.0.0.1:8311'))"`. Stop the server by its id and start it again, so that it loads.
- [ ] Open `http://127.0.0.1:8311/`, focus the Status Indicator and press Enter — expect the panel's *Jobs*: *None running or queued*; under *The last ten ended*, those from before, newest first, or *None ended yet*; and no notice for any of them.
- [ ] In a second window, on `#/dev/things/workflows`, run `run` with `{"workflow": "fixture.keeps", "parameters": {"acts": []}}` — expect in the first window, within a second, *Done: The job workflow fixture.keeps is done.*, and the job first among the ended: a green tick, *Compute*, *Succeeded*, *Ended at* its time.
- [ ] Focus its *Log, 1 line* and press Enter — expect it expanded: its time, and *\`fixture.keeps\` ended in 0.0 s*. Enter again — expect it closed.
- [ ] Run it with `"acts": ["fail"]` — expect *The job workflow fixture.keeps failed: \`fixture.keeps\` failed: it is meant to fail*, which stays, and the job first, *Failed*, with the server's words.
- [ ] In the second window, on `#/dev/things/datasets`, run `create_project` with `{"name": "try"}`. On `#/dev/things/scan`, run `scan` with `{"project": "try", "name": "z1", "pattern": {"kind": "z_range", "from": 100, "to": 400, "step": 10}}`, then again as *z2* — expect in the first window the first *Running*, with its bar at 0 %, named *Progress of scan*, and the second *Queued*, without a bar.
- [ ] Tab from the panel's heading — expect its close button, then each job's *Cancel scan* and its log, then the ended jobs' logs.
- [ ] On the queued scan's *Cancel scan*, press Enter — expect it *Cancelled* at once, its reason *cancelled before it ran*, muted, and *The job scan was cancelled.*
- [ ] Press the running scan's Cancel — expect *Cancelling…*, disabled, until it next looks: then *Cancelled*, a second notice, and *None running or queued*. Open the panel's history — expect each of the four notices once.
- [ ] Stop the server by its id — expect *The jobs aren't known without a server.* Start it again — expect the jobs back once it is *Online*, and no notice for any of them.
- [ ] The browser's console — expect nothing but the sockets' tries while the server was away.
- [ ] Stop the server by its id — expect 8311 free.
- [ ] In `web/`, `npm test` — expect 370 passed. `npm run e2e` — expect 80 passed.
- [ ] `npx playwright test e2e/jobs.spec.ts e2e/status.spec.ts e2e/shell.spec.ts --repeat-each 10 --workers 8` — expect 150 passed.
- [ ] `npm run screenshots -- p4.04b2` — expect the panel with jobs, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/jobs/store.ts`, the ended patched from the `changed` events instead of read again, and not read when a job leaves the active list. Expect five unit tests to fail, among them *reads the ended again when a job leaves the active list, its event dropped*. Put it back.

## P4.05a: The preview client

- **Prerequisites:** the server and the app built: `cargo build -p tetera-server`, and `npm run build` in `web/`.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8311/#/control` — expect, after about 2 s, *Waiting for frames: is the camera streaming?*
- [ ] In a second window, on `#/dev/things/camera`, run `start_streaming` — expect in the first, within half a second, the simulator's slide, whole, with bands of the view's background above and below or beside, and below it the rate, about 3 frames a second on a debug server, *Exposure to acknowledgement* in ms, *Receipt to paint* in ms, and the frame's size and quality.
- [ ] On `http://127.0.0.1:8311/preview/sessions` — expect one session, its `params` the view's size in device pixels, `in_flight` 0 to 2, and `sent` within two of the frames drawn.
- [ ] Resize the window — expect the frame still whole, and the session's size following within a moment.
- [ ] Switch to another browser tab and back — expect, while away, no session on the server, and back, frames again within half a second.
- [ ] Go to the Scan tab — expect no session. Back to Control — expect frames within half a second.
- [ ] In the second window, run `stop_streaming` — expect, about 2 s on, *No new frame for a while: the stream has stopped, or is slow.*
- [ ] Run `start_streaming` again, then stop the server by its id — expect *The server isn't answering*, the tab hidden. Start it again — expect the tab back once the shell is Online, and frames, at the view's size, not 16 × 16.
- [ ] The browser's console — expect nothing but the shell's sockets' tries while the server was away.
- [ ] Leave the page, then stop the server by its id — expect no session before it stops, and 8311 free.
- [ ] In `web/`, `npm test` — expect 403 passed. `npm run e2e` — expect 85 passed.
- [ ] `npx playwright test e2e/live.spec.ts e2e/shell.spec.ts e2e/status.spec.ts --repeat-each 10 --workers 8` — expect 160 passed.
- [ ] `npm run screenshots -- p4.05a` — expect the live view, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/api/preview/client.ts`'s `#draw`, post `drawn` before drawing. Expect *acknowledges a frame only once it is drawn, and keeps it shown until the next* to fail. Put it back.
- [ ] **Broken on purpose:** in `src/api/preview/header.ts`, read the JPEG's length at 64, not 60. Expect nine tests to fail, in the header's and the stream's. Put it back.

## P4.05a′: WebGL2, and Start and Stop

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A debug server on 8311 serving `web/dist`, its process's id kept, the camera stopped. Open `http://127.0.0.1:8311/#/control` — expect *The camera is stopped.*, a Start button, enabled, and the view's `data-renderer` *webgl2*.
- [ ] Press Start — expect *Starting…*, disabled, then within half a second Stop, outlined, and the simulator's slide.
- [ ] In the console, `x = document.querySelector('.live canvas').getContext('webgl2').getExtension('WEBGL_lose_context'); x.loseContext()` — expect frames still counted, and nothing drawn. `x.restoreContext()` — expect the slide again within half a second.
- [ ] Press Stop — expect *Stopping…*, then Start and *The camera is stopped.*; after 2 s, the rate 0.0.
- [ ] In a second window, on `#/dev/things/camera`, run `start_streaming` — expect the first window's button Stop within half a second. Run `stop_streaming` — expect Start.
- [ ] Stop the server by its id — expect *The server isn't answering*, the tab hidden. Start it again — expect Start, enabled, once the shell is Online.
- [ ] Chromium started with `--disable-webgl2` — expect `data-renderer` *2d*, and the slide drawn once started. With `--disable-webgl`, the same.
- [ ] The browser's console — expect nothing but the sockets' tries while the server was away. Headless Chromium also warns four times of a GPU stall due to ReadPixels.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`. In `web/`, `npm run latency -- http://127.0.0.1:8312 500` — expect exposure end to paint under 100 ms at the 95th percentile, and *met*. Run it three times.
- [ ] Stop both servers by their ids — expect 8311 and 8312 free.
- [ ] In `web/`, `npm test` — expect 418 passed. `npm run e2e` — expect 89 passed.
- [ ] `npx playwright test e2e/live.spec.ts e2e/shell.spec.ts e2e/fixtures.spec.ts e2e/status.spec.ts --repeat-each 10 --workers 8` — expect 300 passed.
- [ ] `npm run screenshots -- p4.05a2` — expect the live view streaming and stopped, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/live/webgl.ts`'s `#back`, leave out `this.#held = this.#make()`, so a restored context is never made again. Expect *draws with WebGL2, on the screen; and again once a lost context is made again* to fail. Put it back.

## P4.05b: Zoom and pan

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and press Start — expect the slide fitted, *Zoom* about 33 %, and `data-region` *whole*.
- [ ] Over a feature near the view's right edge, turn the wheel three notches towards you — expect the feature to stay under the pointer, *Zoom* 1.95 times what it was, and within a second *Frame* the size of `data-region`, sharper than before.
- [ ] Drag to the left — expect the slide to follow the pointer, and `data-region` to move right. Drag past the frame's right edge — expect it to stop at the edge.
- [ ] Click the view, then press `0`, and `1` — expect *Zoom 100 %*, and *Frame* the size of the view: one frame pixel a screen pixel. Press `+` four times — expect *Zoom 244 %*, the pixels squares, not blurred. (Fitted first: the frame's right edge is bare glass, all white.) Press `−`, then `0` — expect fitted again, *whole*.
- [ ] With the view focused, press the arrows, and Ctrl and `+` — expect neither to zoom: the arrows are the stage's, and Ctrl and `+` is the browser's.
- [ ] A screen reader, or the accessibility tree, on the view — expect *The camera's live view*, then its keys described.
- [ ] Zoomed in, resize the window — expect the zoom kept, and the region the new view shows asked for. Fitted, resize it — expect fitted again.
- [ ] Stop the server by its id, start it again, and at once, in `web/`, `npm run latency -- http://127.0.0.1:8312 500` — expect exposure end to paint under 100 ms at the 95th percentile, and *met*. Run it three times. A run that says the clocks disagree, as WSL steps its wall clock, gives no verdict: start the server again.
- [ ] The browser's console — expect nothing but headless Chromium's four warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 441 passed. `npm run e2e` — expect 92 passed, the live specs one at a time.
- [ ] `npx playwright test e2e/live.spec.ts e2e/shell.spec.ts e2e/fixtures.spec.ts e2e/status.spec.ts --repeat-each 10 --workers 8` — expect 330 passed.
- [ ] `npm run screenshots -- p4.05b` — expect the live view zoomed and focused, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/live/view.ts`'s `zoomed`, zoom about the canvas's corner: `about = { x: 0, y: 0 }` at its start. Expect the transform's tests to fail, and *zooms by the wheel about the pointer…*. Put it back.
- [ ] **Broken on purpose:** in `src/features/live/LiveView.vue`'s `state`, always `return { width, height }`, so the region is never asked for. Expect *zoomed in, asks for the region shown, and its frames come at its resolution* to fail. Put it back.

## P4.05b′: The crosshair and the ROI

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and press Start — expect the slide, and beside Stop *Crosshair* and *ROI*, neither pressed.
- [ ] Press *Crosshair* — expect it pressed, and a line across the frame and one down it, through its centre, light on a dark halo. Turn the wheel off the middle, and drag — expect the lines to stay on the frame's centre, moving with the slide.
- [ ] Press `0` on the view, then *ROI* — expect it pressed; a box in the view's middle, half of it each way, a handle at each corner; and under the numbers *The ROI's statistics*, its size and place, with each colour's mean, standard deviation, least and greatest, dashes until they come. `curl http://127.0.0.1:8312/preview/statistics_region` — expect the box's region.
- [ ] Drag the box over bare glass — expect it to follow the pointer, dashes for a moment, then high means and small deviations, red and green at 255. Drag a corner — expect the opposite one to stay. Throughout, expect the view not to change size.
- [ ] Hold Shift and drag from inside the box to a patch of tissue — expect a new box from where the drag began to where it ended, and lower means.
- [ ] Click the view, then press Tab — expect the box focused, then each corner in turn. On the box, press the arrows, and with Shift — expect it to move a frame pixel, and ten; on a corner, to stretch the box.
- [ ] Zoom and pan — expect the box and the crosshair to stay on the same features of the slide.
- [ ] A second window on the same page, its ROI switched on elsewhere — expect the first window's statistics to be dashes: the server has one region, the last one written.
- [ ] Press *ROI* again — expect the box and its statistics gone, and `statistics_region`'s `roi` `null`.
- [ ] The accessibility tree — expect the toolbar a group, *Overlays*, its buttons pressed or not; the box a button, *The ROI*, its size and place, described by its keys.
- [ ] The browser's console — expect nothing but headless Chromium's four warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-acquire --lib stats::` and `cargo test -p tetera-api --lib preview::` — expect them to pass.
- [ ] In `web/`, `npm test` — expect 466 passed. `npm run e2e` — expect 94 passed, the live specs one at a time.
- [ ] `npx playwright test e2e/live.spec.ts e2e/shell.spec.ts e2e/fixtures.spec.ts e2e/status.spec.ts --repeat-each 10 --workers 8` — expect 350 passed.
- [ ] `npm run screenshots -- p4.05b2` — expect the overlays on, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/live/LiveView.vue`, take out the `watch` that tells the server the ROI. Expect *an ROI moved by the keys: its statistics are the server's for its region* to fail, its statistics dashes. Put it back.
- [ ] **Broken on purpose:** in `crates/tetera-acquire/src/stats.rs`'s `statistics`, keep a region only when it is inside the frame: `.filter(|r| frame.contains_rect(r))` for `.and_then(|r| r.intersection(&frame))`. Expect `a_region_past_the_frame_is_clipped_to_it_and_one_outside_it_is_the_whole_frame` to fail. Put it back.

## P4.05b″: The histogram, saturation and the profiles

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and press Start — expect the slide, and beside *Crosshair* and *ROI*, *Histogram*, *Saturation* and *Profiles*, none pressed.
- [ ] Press *Histogram* — expect it pressed, and a panel over the view's top-left corner: *Histogram, 0 to 255, linear*, a line for each colour, and the share saturated. Press *Logarithmic* — expect it pressed, the caption *logarithmic*, and the low counts raised.
- [ ] Press *Saturation* — expect the bare glass covered in red blocks, the tissue clear. Stop the camera, set `curl -X PUT -H 'content-type: application/json' -d 6.3 http://127.0.0.1:8312/camera/exposure`, and Start — expect fewer blocks, on the brightest glass, and a smaller share in the histogram's panel.
- [ ] Press *Profiles* — expect dashed lines across and down the frame through its middle, and each colour's values along the canvas's bottom and right edges. Click a nucleus — expect the lines through it, and the values to dip there. `curl http://127.0.0.1:8312/preview/statistics_region` — expect its `row` and `column` the point's.
- [ ] Drag the view — expect it to pan, and the point to stay where it was on the slide.
- [ ] Click the view, then press Tab — expect the point's handle focused, *The profiles' point*, its pixel. Press the arrows, and with Shift — expect it to move a frame pixel, and ten, and the server's row and column to follow.
- [ ] Zoom and pan — expect the blocks, the lines and the point to stay on the same features of the slide, and the values along the edges to line up with them.
- [ ] A second window on the same page, *Profiles* on, a point clicked elsewhere — expect the first window's values gone, its lines alone: the server has one point, the last one written.
- [ ] Press *Profiles* again — expect the lines and values gone, and `statistics_region`'s `row` and `column` `null`.
- [ ] The accessibility tree — expect the toolbar's five buttons; the histogram a figure, named by its caption; the point's handle a button, described by its keys.
- [ ] The browser's console — expect nothing but headless Chromium's warnings of a GPU stall due to ReadPixels.
- [ ] `npm run latency -- http://127.0.0.1:8312 500 Histogram Saturation Profiles` — expect exposure end to paint within 100 ms at the 95th percentile.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 486 passed. `npm run e2e` — expect 95 passed, the live specs one at a time.
- [ ] `npx playwright test e2e/live.spec.ts e2e/shell.spec.ts e2e/fixtures.spec.ts e2e/status.spec.ts --repeat-each 10 --workers 8` — expect 360 passed.
- [ ] `npm run screenshots -- p4.05b3` — expect the three on, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `src/features/live/LiveView.vue`'s `statisticsRegion`, write `row: null` for the point's row. Expect *the profiles are the server's through the point a click picks* to fail, the server's row not the point's. Put it back.
- [ ] **Broken on purpose:** in `src/features/live/readings.ts`'s `through`, take out the check of the row. Expect *are the statistics' once they are through the point, for a frame of this size* to fail. Put it back.

## P4.06a: The camera panel

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900 — expect the camera panel at the top of the pane: *Mode*, *Bit depth*, *Exposure, ms*, *Gain*, *Trigger* and *White balance*, and no *Binning*: the virtual camera offers none.
- [ ] Open *Mode* — expect the camera's three modes, each with its size and its fastest rate: *full, 5472 × 3648, 14 fps*, *binned 2 × 2, 2736 × 1824, 53 fps*, *binned 3 × 3, 1824 × 1216, 67 fps*. *Bit depth* — expect *12 bits* and *8 bits*. *Trigger* — expect *Free-running* and *By software*. Under the exposure and the gain — expect *0.1 to 10000* and *1 to 16*.
- [ ] Press Start. Type 6.3 in *Exposure, ms*, and Enter — expect the frames darker within a second, *Stop* still shown, and `curl http://127.0.0.1:8312/camera/last_frame` to say `"exposure":6.3`. A second window on the same page — expect it to show 6.3.
- [ ] Type 20000 — expect *At most 10000* at the field, and nothing written.
- [ ] Choose the full mode — expect the view's frame 5472 × 3648, the camera streaming, and the second window to show the mode. Choose the binned 2 × 2 again.
- [ ] Choose 12 bits — expect the modes' rates halved, and `pixel_format` `bayer16`, 12 significant bits. Type 2 in *Gain* — expect the frames' gain 2.
- [ ] Choose *By software* — expect the view to stop drawing: nothing triggers a frame. Choose *Free-running* — expect it to draw again.
- [ ] Type 1.5 in *Red* — expect `white_balance` `{"red":1.5,…}`, green and blue unchanged, and the second window to show 1.5. Put it back with `curl -X PUT`.
- [ ] `curl -X PUT -H 'content-type: application/json' -d 12 http://127.0.0.1:8312/camera/exposure` — expect both windows to show 12, and no `GET /camera/configured` in the browser's network log.
- [ ] Start a scan (`POST /scan/scan` with a project made first, a z range of 31 planes). Type 5 in the exposure — expect *busy: scan is using the camera, as job …; set it when the job has ended* at the field, the exposure not changed, and the panel showing the scan's own mode. Cancel the scan, and type 5 again — expect it taken, the refusal gone, and the panel's mode the camera's again.
- [ ] The accessibility tree — expect the region *Camera*, its heading, three comboboxes and two spinbuttons named by their labels, the ranges as text, and a group *White balance* with three spinbuttons.
- [ ] The browser's console — expect only headless Chromium's warnings of a GPU stall due to ReadPixels, and the scan's refusal, a 500.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-api --lib camera` — expect the three camera tests to pass. In `web/`, `npm test` — expect 505 passed. `npx playwright test e2e/camera.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.06a` — expect the panel beside the live view, streaming at 6.3 ms, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/camera.rs`'s `configure_live`, configure the camera without stopping it whatever it is doing. Expect `a_write_while_streaming_changes_the_live_camera_and_it_streams_on` to fail with *busy: the camera is streaming; stop it to configure it*, and the spec *the exposure typed while the camera streams reaches it, and a second page* to fail, the exposure still 10. Put it back.

## P4.06a′: The camera's ROI

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900 — expect, under the overlays, a group *The camera's sensor* with *Crop to ROI* and *Whole sensor*, both disabled. `curl http://127.0.0.1:8312/camera/capabilities` — expect `"roi_step":[2,2]`, and each mode's `pixel_um`: 2.4, 4.8 and about 7.2.
- [ ] Press Start, then *ROI* — expect the ROI in the frame's middle, 684, 456, 1368 × 912, and *Crop to ROI* enabled. Note the ROI's statistics' means under the view.
- [ ] *Crop to ROI* — expect `curl http://127.0.0.1:8312/camera/roi` to say 684, 456, 1368 × 912, the camera streaming, and the view's frame 1368 × 912, fitted, its ROI placed afresh in its middle; *Rate* near 100 frames a second rather than 53. Turn *ROI* off — expect the whole frame's statistics to be the means noted, to a tenth.
- [ ] A second window on the same page — expect its frame 1368 × 912, and *Whole sensor* enabled.
- [ ] Turn *ROI* on, and *Crop to ROI* again — expect the camera's `roi` 1026, 684, 684 × 456: the view's 342, 228 offset by the region read out. Both windows' frames 684 × 456.
- [ ] Tab to *Whole sensor*, and Enter — expect `roi` `null`, the frame 2736 × 1824, the ROI in its middle again, and *Whole sensor* disabled.
- [ ] Draw an ROI with Shift whose height is odd, and *Crop to ROI* — expect the camera's region widened to even edges, holding every pixel drawn. *Whole sensor*.
- [ ] Close any notices. Start a scan (`POST /scan/scan` with a project made first, a z range of 31 planes), then *Crop to ROI* — expect the warning *The camera didn't take the ROI: busy: scan is using the camera, as job …; set it when the job has ended*, and `roi` still `null`. Cancel the scan.
- [ ] The accessibility tree — expect a group *Overlays*, then a group *The camera's sensor* with the buttons *Crop to ROI* and *Whole sensor*.
- [ ] The browser's console — expect only headless Chromium's warnings of a GPU stall due to ReadPixels, and the scan's refusal, a 500 on `PUT /camera/roi`.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-sim --lib camera::` — expect 24 passed; with `TETERA_CUDA=1` and `--features cuda`, 25. In `web/`, `npm test` — expect 522 passed. `npx playwright test e2e/crop.spec.ts` — expect 3 passed.
- [ ] `npm run screenshots -- p4.06a2` — expect the view cropped around two nuclei, *Whole sensor* focused, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/live/sensor.ts`'s `sensorRegion`, take `at` as the whole sensor whatever the ROI. Expect `sensor.test.ts`'s offset example and three of its properties to fail, `LiveView.test.ts`'s *crop to the view's ROI, a crop inside a crop where it shows…*, and the spec *crops to the ROI, again inside it where it shows…*, its second crop at the wrong place. Put it back.

## P4.06b: The stage panel

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900 — expect, below the camera's panel, *Stage*: x 2000.0, y 2000.0, z 1002.0, *Still*; *Move to* with the same, each with its travel under it (0 to 100000, 0 to 75000, 0 to 10000); the speed, 5000, with *Reset*; and *Halt* at the pane's foot.
- [ ] Type 4500 in x and 3000 in y, and *Move* — expect the position to count to them within a second, *Moving* then *Still*, and `curl http://127.0.0.1:8312/stage/position` within a few µm of them, as the panel shows.
- [ ] Type 60000 in x, and *Move*; while it moves, *Halt* — expect the stage still within a fraction of a second, short of 60000, and still there after; *Move* enabled again.
- [ ] `curl -X POST http://127.0.0.1:8312/stage/jog -H 'content-type: application/json' -d '{"axis":"y","speed":1000,"hold_ms":500}'`, and ask no more — expect `/stage/state` *jogging*, then *idle* about half a second later.
- [ ] Ask for the same jog every 200 ms for 3 s — expect it to jog throughout, about 3 mm; a jog along x meanwhile refused, *busy*; then, asked no more, still within the hold.
- [ ] Type 80000 in y — expect *at most 75000* under it, and *Move* disabled; Escape — expect *Move* enabled.
- [ ] Type 12000 in the speed — expect `/stage/speed` 12000; type 0 — expect *at least 1*, and the speed still 12000; *Reset* — expect 5000 in the field and on the server.
- [ ] Start a scan (`POST /scan/scan` with a project made first, a z range of 31 planes), then *Move* — expect, at the panel, *The move was refused: busy: scan is using the stage, as job …; move it when the job has ended*. `POST /stage/halt` — expect it taken. Cancel the scan, and *Move* — expect the move, and the refusal gone.
- [ ] `POST /simulation/inject` with `{"imperfection":"stage_alarm"}` — expect *The stage is in alarm: an alarm stopped the stage. Home it to clear the alarm.*, *In alarm*, and *Move* disabled. *Home* — expect the stage at 0, 0, 0, *Still*, and `/stage/alarm` `null`.
- [ ] Make the window 1280 × 600, the pane scrolled to its top — expect *Halt* still in view at its foot, *Move* below it, out of view.
- [ ] Tab from *Reset* — expect *Halt* next. Start a long move, then Enter on *Halt* — expect the stage still.
- [ ] The accessibility tree — expect a region *Stage* with its position, *Move to*'s three fields, *Move*, the speed and *Reset*.
- [ ] The browser's console — expect only headless Chromium's warnings of a GPU stall due to ReadPixels: a refused move is an invocation that ends in an error, not a failed request.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-api --lib stage` — expect 12 passed. In `web/`, `npm test` — expect 538 passed. `npx playwright test e2e/stage.spec.ts` — expect 7 passed.
- [ ] `npm run screenshots -- p4.06b` — expect the stage moved to 4500, 3000 with the target's x focused, and the stage in alarm with *Home* focused, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/stage.rs`'s `jog`, take out the watchdog's `tokio::spawn(watch_jog(…))`. Expect `stage::tests::a_jog_not_asked_for_again_stops_within_its_hold` to fail, the stage still jogging after 30 s. Put it back. Then in `web/src/features/stage/HaltButton.vue`, take out the call to `/stage/halt`, and `npm run build` — expect the spec *Halt stops a long move on its way* to fail, the stage still moving. Put it back.

## P4.06b′: Stepping and jogging, by buttons and keys

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and *Start* the live view — expect, in the stage's panel, *Step and jog*: its hint, six buttons, *+y*, *−x*, *+x* and *−y* in a cross and *+z, up* and *−z, down* beside them; the step for x and y, 100 chosen of 1, 10, 100 and 1,000; and the step for z, 5 chosen of 0.5, 5 and 50.
- [ ] Click *+x* — expect x 2100.0, within a few µm, as the server has it, and the frames moved.
- [ ] Choose 50 for z, and click *−z, down* — expect z 952.0.
- [ ] With the focus on the tab's heading, press and let go of the right arrow, then of Page Up — expect x 100 more, and z 50 more.
- [ ] Hold the right arrow for about 2 s — expect *Jogging* after 300 ms, the position counting and the frames sliding, about 8 mm at 5,000 µm/s, and *Still* on release, within a fraction of a second.
- [ ] Hold *−y* with the mouse for 2 s from y 2000 — expect it to jog to 0, the end of its travel, and stop there, nothing refused and no alarm. Move the stage to the middle of its travel, hold *−y* for 2 s — expect the same along y, and the stage still on release. Hold it again, and move the pointer off the button before letting go — expect it to jog until let go.
- [ ] Type 50000 in the speed, and hold *+z, up* for a second — expect `/stage/state` *jogging*, and z climbing at 2,000 µm/s, the axis's fastest; *Reset* the speed.
- [ ] Hold the right arrow, and press the up arrow while it is held — expect only the jog along x; nothing along y.
- [ ] Hold the left arrow, and Alt+Tab away from the window — expect the stage still within half a second. (Headless Chromium has no window focus to lose: fire the window's `blur`.)
- [ ] Hold the left arrow in a second tab, and close it — expect the stage still within half a second.
- [ ] Type 60000 in *Move to*'s x, and *Move*; while it moves, press Escape — expect the stage still, short of 60000.
- [ ] Click in *Move to*'s x, and press the arrows and Page Up — expect the number stepped, not the stage.
- [ ] Tab from the tab's heading — expect the camera's controls, then *+y*, *−x*, *+x*, *−y*, *+z, up*, *−z, down*, the step for x and y, then for z. Enter on *+y* — expect a step; in the step for x and y, the right arrow and Space — expect 1,000 chosen.
- [ ] Start a scan (`POST /scan/scan` with a project made first, a z range of 31 planes), then click *+x* — expect, at the pad, *The stage was refused: busy: scan is using the stage, as job …*. Cancel the scan.
- [ ] `POST /simulation/inject` with `{"imperfection":"stage_alarm"}` — expect the pad's buttons disabled, and the arrows doing nothing. *Home*, and while it homes, Escape with nothing focused — expect the homing halted. *Home* again, and while it homes, F8 to a notice and Escape — expect only that notice closed, and the stage homed.
- [ ] The accessibility tree — expect a group *Step and jog*, described by its hint, with six buttons by their names, and two groups of steps, each labelled.
- [ ] The browser's console — expect only headless Chromium's warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 581 passed. `npx playwright test e2e/stage.spec.ts` — expect 16 passed.
- [ ] `npm run screenshots -- p4.06b2` — expect the stage jogging along x with *+x* held, and the pad with a button focused from the keyboard, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/stage/press.ts`, take out the renewals' `setInterval`, and `npm run build` — expect the spec *a held arrow jogs, renewed past the server's hold, and stops on release* to fail, the stage stopping about half a second into the hold. Put it back.

## P4.06c: The objective and the light

- **Prerequisites:** the servers and the app built: `cargo build -p tetera-server -p ext-fixture-artifacts`, `cargo build --release -p tetera-server`, and `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and *Start* the live view — expect, below the stage's panel, *Objective*: *Fitted* 20x: 20×, NA 0.42, its hint, and *Mitutoyo M Plan Apo 20X, working distance 20 mm.*; and *Light*: *On* switched on, *Intensity, %* 100 of 0 to 100, and *Colour temperature, K* 3200 of 2700 to 6500.
- [ ] Open the objectives — expect 5x, 10x, 20x and 50x, each with its magnification and NA, and *None fitted*.
- [ ] Open the same page in a second tab. In the first, choose 10x — expect the second to show 10x at once, with *working distance 33.5 mm*, and `/objective/current` 10x.
- [ ] In the second, choose *None fitted* — expect the first to show it, and *The camera sees nothing but its own noise.*; `/objective/fitted` `null`. Choose 20x again.
- [ ] Switch the ROI overlay on, and type 25 in *Intensity, %* — expect the frames darker, `/preview/statistics`' ROI means falling, `/illumination/state` 0.25, and 25 in the second tab.
- [ ] Type 6000 in *Colour temperature, K* — expect the frames bluer. Type 9000 — expect *At most 6500* at the field, and nothing sent.
- [ ] Switch the light off — expect the frames dark, at the black level; and on again.
- [ ] `PUT /illumination/on` with `false` — expect both tabs' switches off at once. Turn it on again, at 100 %.
- [ ] Start a scan (`POST /scan/scan` with a project made first, a z range of 31 planes) — expect, under the title, *The scan job is using the instrument: its controls wait until it ends. Halt stops the stage, and cancels this job and any waiting.* (so since P4.07b″); the camera's fields, the pad, *Move*, the speed, *Reset*, the objective's chooser and the light's controls disabled; *Halt* not. `PUT /illumination/intensity` with `0.5` — expect a refusal, *busy: scan is using the light, as job …*, and the light unchanged. Cancel the scan — expect the line gone, and the controls back.
- [ ] On a fresh page, Tab from the tab's heading — expect, after the stage's *Reset*, the objective's chooser, the light's switch, its intensity and its colour temperature, then *Halt*.
- [ ] The accessibility tree — expect regions *Objective* and *Light*, the chooser *Fitted* described by its hint, a switch *On*, and two spinbuttons with their ranges.
- [ ] The browser's console — expect no failed request but the refusal asked for, and only headless Chromium's warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 602 passed. `npx playwright test e2e/optics.spec.ts e2e/camera.spec.ts e2e/stage.spec.ts` — expect 24 passed.
- [ ] `npm run screenshots -- p4.06c` — expect the objective and the light panels, and a scan holding the controls, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/illumination.rs`, take the refusal out of `change`, and `cargo build -p tetera-server` — expect the spec *while a scan runs, the controls wait, naming it, the server refuses the light, and all come back after* to fail, the write accepted. Put it back.

## P4.06c′: µm in the live view

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and *Start* the live view — expect, with 20x fitted and the camera binned 2 × 2 by its mode, *Pixel* 0.24 µm, nominal: 2.4 µm over 20, twice; and a scale bar at the frame's bottom-left, *50 µm, nominal*, 60 CSS pixels long or more.
- [ ] Zoom in with the wheel, a notch at a time — expect the bar to keep its µm while it grows, and to step down, 50, 20, 10, 5 µm, as 60 CSS pixels come to less; its width the µm over the pixel's size, times the zoom. *0* fits it again.
- [ ] Move the pointer over the frame — expect *Cursor* to say the frame pixel under it, and its middle's µm from the frame's middle, as its pixels from the middle times the pixel's size; above the frame, *—*.
- [ ] Choose 10x in the objective panel — expect *Pixel* 0.48 µm at once, and the bar's µm doubled. Choose the camera's whole-sensor mode, then binned 3 × 3 — expect 0.24 µm, then 0.72 µm, each at once.
- [ ] The binned 2 × 2 mode and 20x again; once the mode is taken, `POST /calibration/pixel_size` with `{}`, and wait for its job — expect, as it ends, *Pixel* about 0.238 µm, *calibrated*, within 0.5 % of the simulator's truth (`/simulation/truths`, 20x's `pixel_um`, twice), and the bar without *nominal*.
- [ ] Choose 10x — expect *nominal* again, as 10x has no calibration; 20x — expect *calibrated*.
- [ ] The accessibility tree — expect an image *Scale bar, 50 µm*, and the numbers' terms *Pixel* and *Cursor* with their values.
- [ ] The browser's console — expect no failed request, and only headless Chromium's warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 616 passed. `npx playwright test e2e/scale.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.06c2` — expect the view nominal and calibrated, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/live/scale.ts`, take the first mode's width over the mode's out of `framePixel`, and `npm run build` — expect the spec *a frame pixel nominal…* to fail in the binned mode, 0.12 µm for 0.24. Put it back.

## P4.06c″: Centring, and the arrows as the image shows them

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in a window of 1440 × 900, and *Start* the live view. Press → and ↑ — expect the stage to step 100 µm along its +x and +y, and the pad's buttons named *+x*, *−x*, *+y* and *−y*.
- [ ] Double-click a point of the frame — expect a notice, *A double-click centres a point once the pixel size is calibrated for the objective fitted.*, and the stage still.
- [ ] *Move to* x 2000, y 2000, over tissue: on bare glass the job fails, saying it needs a sample with texture, in focus. On `#/dev/things/calibration`, run `pixel_size`, and wait for its job. Back on `#/control` — expect *Pixel* calibrated, and the pad's buttons named *Right in the image*, *Left*, *Up* and *Down in the image*.
- [ ] Double-click a point, three times over, off to a side — expect it to come to the frame's middle, the stage's move as the simulator's truths have it (`/simulation/truths`: 20x's `pixel_um`, twice in the binned mode, turned by `mounting_angle_deg`), within the calibration's error, under 1 µm.
- [ ] Press each arrow — expect the stage to step 100 µm, and the picture to slide 100 µm the other way: → slides it left, ↑ down. Hold ↑ for a second — expect the stage to jog along its −y alone.
- [ ] Switch the histogram on, and double-click its *Logarithmic* button — expect the stage still.
- [ ] The accessibility tree — expect the pad's group with the image's names, and its hint.
- [ ] The browser's console — expect no failed request, and only headless Chromium's warnings of a GPU stall due to ReadPixels.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 630 passed. `npx playwright test e2e/centring.spec.ts` — expect 3 passed.
- [ ] `npm run screenshots -- p4.06c3` — expect the pad calibrated and the notice without a calibration, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/live/scale.ts`, take `* per.x` and `* per.y` out of `centring`, and `npm run build` — expect the spec *calibrated, a double-click in a binned mode…* to fail, the stage some 17 µm short. Put it back.

## Checkpoint E: the instrument controlled from the app

The owner runs this. The agent ran it once at P4.06c″, from a script driving Chromium, under the owner's standing approval.

- **Prerequisites:** `main` after P4.06c″; port 8310 free; some 45 GB free on C: for G2; a browser on Windows.
- [ ] `cargo xtask gate checkpoint` — expect G2 to pass on a fresh clone.
- [ ] `cargo xtask app` — expect the app's build, the release server's, then *tetera-server: listening on http://127.0.0.1:8310*. Open `http://localhost:8310/#/control` on Windows.
- [ ] *Start* the live view — expect live H&E at 20×, sharp and smooth, its numbers beside it: the rate, under 100 ms from exposure to paint, and *Pixel*. If the pixel size was calibrated here before, it says *calibrated*, and the arrows and a double-click go by the image from the start.
- [ ] **The camera:** change the exposure, then the mode — expect the picture to follow each, the live view going on. A notice may say *Degraded*, frames dropped as the mode changed: it stays until it is closed, and in a small window covers some of the overlays' switches.
- [ ] **The stage:** *Move to* an x 1 mm on — expect the position counting to it, and the picture sliding. Press → — expect a step of 100 µm; hold it — expect the stage to jog until it is let go. Start a long move, and press *Halt*, then again with Escape — expect it to stop at once each time.
- [ ] **The objective and the light:** choose 10x, then 20x — expect twice the field, then half. Dim the light and bring it back — expect the picture to follow.
- [ ] **Calibrate:** *Move to* x 2000, y 2000, where tissue fills the frame: over bare glass the job fails, saying it needs a sample with texture, in focus. On `#/dev/things/calibration`, run `pixel_size`, its input left empty (its wizard is P4.11b's), and wait some 5 s — expect, back on `#/control`, *Pixel* calibrated and the pad's buttons named for the image.
- [ ] **Centre:** double-click a nucleus near an edge — expect it to come to the middle. Press each arrow — expect the view to go the way it points.
- [ ] **The overlays:** the crosshair, the ROI, the histogram, saturation and the profiles, on and off — expect each over the picture, the nucleus just centred under the crosshair.
- [ ] **In both themes,** and zoomed in by the wheel and dragged — expect the same, the scale bar following the zoom.
- [ ] Ctrl-C in the terminal — expect the server stopped, and 8310 free.
- **Result:** see [P4.06c″'s notes](notes/P4.06c3-centring-and-checkpoint-e.md#checkpoint-e).

## P4.07a: The scan's form

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/scan` in a window of 1440 × 900 — expect both corners 2000, 2000, where the stage is, and beside the form *One tile, about 1 s.*
- [ ] On `#/control`, *Move to* x 4000, y 3000; back on `#/scan`, press *Here* at *The opposite corner* — expect 4000, 3000 there, and *12 tiles, 4 × 3, about 6 s.* a third of a second after.
- [ ] *Every few tiles*, 5 — expect about 34 s; *First tile* — about 15 s. Press ↑ five times on the settle — expect the plan asked once, in the browser's network panel.
- [ ] *A z range* — expect 992 to 1012, and *21 planes*. Type −5 for *From* — expect *At least 0* at the field, and *What it will take is said once every field is right.*; press *Here* beside it — expect 1002 and 11 planes.
- [ ] *Planes here*, 2.5 planes — expect *A whole number*; 21 planes of 0.5 µm — expect *21 planes*.
- [ ] *An area* again, from 0, 0 to 100000, 75000 — expect some 32,000 tiles at 10 % overlap and 20x, its time in hours and minutes. Fit 50x on `#/control` and come back — expect *This scan can't be done*, a scan taking at most 100,000 positions. *None fitted* — expect that a scan needs an objective fitted. 20x again — expect the tiles again, the form as it was left.
- [ ] The accessibility tree — expect each corner a group by its name, each number a spin button with its range, and the plan's line a status.
- [ ] The browser's console — expect no failed request.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 664 passed. `npx playwright test e2e/scan.spec.ts` — expect 5 passed. `cargo test -p tetera-workflows --lib scan::tests` — expect 16 passed.
- [ ] `npm run screenshots -- p4.07a` — expect an area, a z range with an end refused, and planes with no objective, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/scan/ScanTab.vue`, take `onMounted(() => void scan.ask())` out, and `npm run build` — expect the spec *come back to after a change made elsewhere…* to fail, the plan of before still shown. Put it back.

## P4.07a′: The plan's map

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/scan` in a window of 1440 × 900 — expect beside the form one tile, a dot in its middle, the stage, a black square, on it, and its field dotted round it; and to the right, the whole travel, with a mark near its top left corner.
- [ ] Type 3500 and 2700 for the opposite corner — expect six tiles, 3 × 2, each overlapping its neighbours by a tenth, and a line from the dot rightwards along the top row, down, and leftwards along the second; x 1830.7 to 3669.3 µm, y 1934.1 to 2765.9 µm, a tile 656.6 × 437.8 µm.
- [ ] On `#/control`, *Move to* x 3000, y 2600; back on `#/scan` — expect the stage's square and its field to the right and down from where they were, the tiles unmoved.
- [ ] Type 60 for *Overlap* — expect *At most 50* at the field, and the drawing faded, as it was. 10 again — expect it full.
- [ ] *A z range* — expect a ruler of 21 planes from 992.0 at its foot to 1012.0 µm at its top, and *The stage, 1002.0 µm* at its middle. Move z to 1030 on `#/control` — expect *The stage is above, at 1030.0 µm*, at the ruler's top; to 950 — *below*, at its foot. Back to 1002.
- [ ] *Planes here*, 1 plane — expect one line in the ruler's middle, 1002.5 and 1001.5 µm at its ends.
- [ ] *An area*, from 0, 0 to 100000, 75000 — expect some 32,000 tiles drawn as the area they cover, with no outlines, and the page as quick as before. *None fitted* on `#/control` — expect no drawing, only why; 20x again.
- [ ] `curl -N http://127.0.0.1:8312/scan/progress -H 'Accept: text/event-stream'`, and on `#/dev/things/scan` run `scan` over the area of six, its autofocus at the first, a project made first; `pause` it at its second tile, then `resume` — expect each event's `tile` with its `index` from 0, `of` 6 and where it is `planned`; *paused* with the tile it takes next; from the second on, z at the first's focus; and `null` with *written*.
- [ ] The accessibility tree — expect the map an image named *The plan's map: 6 tiles, in their order*, the travel an image, and what it covers a list of terms.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 687 passed. `npx playwright test e2e/scan.spec.ts` — expect 7 passed. `cargo test -p tetera-workflows --lib scan::tests` — expect 16 passed; `cargo test -p tetera-api --lib scan::tests` — expect 3.
- [ ] `npm run screenshots -- p4.07a2` — expect an area's map and a z range's ruler, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/scan/map.ts`, make `routePath` go through `[...positions].sort((a, b) => a.y - b.y || a.x - b.x)`, row by row, and `npm run build` — expect the spec *an area is drawn as the server plans it, in its order…* to fail at its fourth tile. Put it back.

## P4.07a″: The project, and the plan's warnings

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/scan` in a window of 1440 × 900 — expect *One tile, about 1 s, 38.1 MiB before compression.*, under it that 20x's pixel size isn't calibrated; and at the form's foot *Project*, *None yet*, which doesn't open.
- [ ] By the keyboard alone: Enter on *New project…* — expect the dialog, the focus in its field. `liver/2026` and Enter — expect the server's rule for a name at the field, the dialog still open. `Liver 2026` in its place — expect the refusal gone as it is typed; Enter — expect the dialog closed, *Liver 2026* chosen, and the focus on *New project…*.
- [ ] Tab, and type *Slide 4* as the dataset's name.
- [ ] Type 3500 and 2700 for the opposite corner — expect *6 tiles, 3 × 2, about 3 s, 228 MiB before compression.* On `#/control`, the camera's mode *binned 3 × 3* — expect the same on `#/scan`. The whole sensor again.
- [ ] *A z range* — expect no warning; *An area* — expect the pixel size's again.
- [ ] From 0, 0 to 100000, 75000 — expect 1.18 TiB; and, with less than that free where the data root is, that the scan needs it and the data's disk has less.
- [ ] On `#/dev/things/calibration`, run `pixel_size`, its input left empty, and wait some 5 s — expect, back on `#/scan`, its warning gone and the plan a little different.
- [ ] *None fitted* on `#/control` — expect that no objective is fitted, with a link that goes to the Control tab; 20x again — expect no warning, and the project and the name as they were.
- [ ] The accessibility tree — expect *Project* a combo box, the warnings in a status.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 722 passed. `npx playwright test e2e/scan.spec.ts` — expect 9 passed.
- [ ] `npm run screenshots -- p4.07a3` — expect a project's name refused, and an area with both warnings, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/scan/warnings.ts`, make `free` find the disk whose role is `scratch` — expect `npm test -- src/features/scan` to fail, in the disks' test and the tab's warnings. Put it back.

## P4.07b: A scan run

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/scan` in a window of 1440 × 900, and press *Start the scan* — expect nothing started, *Choose a project, or make one, for the scan to go in.* at its field, and the focus on *New project…*.
- [ ] Make *Liver 2026*; type 4500 and 3500 for the opposite corner — expect 20 tiles. Enter on *Start the scan* — expect *Scanning.*, the tile it is at and the time left; on the map, each tile filled as it is taken and the next outlined; the form greyed.
- [ ] Open the same address in a second window — expect the same scan there. *Pause* in the second — expect both windows paused within a tile, the stage's place still, and no tile more for as long as you wait.
- [ ] Load the first window again — expect the scan as it was. On its Control tab — expect that the scan job is using the instrument. Back, *Resume* — expect it to go on.
- [ ] At the end — expect *Done: 20 tiles in* its time, the date and time as its name, in *Liver 2026*; *Open in the Gallery* — expect the Gallery at `#/gallery/` and its id, a placeholder until P4.08a. Back on the Scan tab, *Back to the plan* — expect the plan.
- [ ] On `#/dev/things/autofocus`, run `autofocus`, and at once start the 20 tiles again — expect *Waiting for the job before it to end.*, then the scan. *Cancel* after a few tiles — expect *Cancelled.* and how many of the 20 are kept.
- [ ] Start again, and on `#/dev/things/simulation` run `inject` with `stage_alarm` — expect *Failed at tile …*, the server's reason, and that tile in red. Home the stage on the Control tab.
- [ ] Start again; stop the server with `kill -9` and its id, and start it again on the same data — expect *interrupted: the service stopped before it ended*, and *Nothing of it is kept.*
- [ ] *Planes here*, and start — expect the planes thicken on the ruler from the lowest, to *Done: 11 planes*.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 765 passed. `npx playwright test e2e/scan-run.spec.ts` — expect 6 passed.
- [ ] `npm run screenshots -- p4.07b` — expect a scan paused, failed and done, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/scan/runs.ts`, make Pause send `/scan/resume` — expect `npm test -- src/features/scan` to fail in the pause's tests, and, after `npm run build`, `npx playwright test e2e/scan-run.spec.ts -g paused` to fail. Put it back.

## P4.07b′: Autofocus, and its curve

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control` in two windows of 1440 × 900. In one, *Move to* z 1007, and scroll to *Autofocus* — expect the range's hint *1 to 100, each side of where the stage is*, and no curve.
- [ ] Enter on *Autofocus* — expect both windows to show a bar and the sweep's step, and the pane's other controls greyed but *Halt*. Then *The last to finish found focus at* some 1001.8 µm *with 20x, 5.2 µm below where it started*; the curve with its coarse sweep, its fine one over the peak, and the focus marked; and the hint *With 20x, 27.2 µm each side of the stage*.
- [ ] *Tenengrad*, and 12 for the range; to the Scan tab and back — expect both kept, and the hint 40.8 µm. *Autofocus* — expect *where it started*. Type 0 — expect it refused, and *Autofocus* greyed; then 8.
- [ ] *Move to* z 1042, and *Autofocus* — expect *found no focus: the peak is at the range's end*, the stage back at 1042.0 µm, and a curve with no focus marked.
- [ ] *Move to* z 1007, *Autofocus*, and *Cancel* at once — expect a notice that it was cancelled, the stage where the sweep had got to, and the search before it still said, as the last to finish.
- [ ] *None fitted* for the objective, and *Autofocus* — expect, in red, that it needs an objective fitted. Fit 10× — expect the hint without µm; *Autofocus* — expect it in µm, with 10x.
- [ ] On `#/dev/things/simulation`, run `unload`; *Move to* z 1010, and *Autofocus* — expect *found no focus: the curve is flat*, the curve a flat line at 0, and in *The curve's numbers* 17 rows.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 794 passed. `npx playwright test e2e/focus.spec.ts` — expect 5 passed.
- [ ] `npm run screenshots -- p4.07b2` — expect a focus found, none found, and one running, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/focus/curve.ts`, replace the sweep's filter and sort by `.filter(() => sweep === 'coarse')`, so that one line takes every point in the order taken — expect `npm test -- src/features/focus` to fail in the curve's tests. Put it back.

## P4.07b″: Halt ends the job

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/control`; *Move to* z 1007, and *Autofocus* — expect, under the title, *Halt stops the stage, and cancels this job and any waiting.*
- [ ] Escape in its sweep — expect the notice that it was cancelled, and the stage's z still from then on.
- [ ] Make a project on the Scan tab, and start a scan of 2500 × 1500 µm; on `#/dev/things/autofocus`, run `autofocus`, which waits behind it. *Halt* on the Control tab after some tiles — expect both cancelled, the autofocus never begun, the stage still, and the Scan tab to say how many tiles are kept.
- [ ] On `#/dev/things/calibration`, run `pixel_size`, and *Halt* at once — expect it cancelled, and the stage still: not back where it began, as it goes when it is cancelled by *Cancel*.
- [ ] *Move to* x 60000, and *Halt* on the way — expect it still within a tenth of a second, and a move after it taken.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-api --lib halt` — expect 3 passed. In `web/`, `npx playwright test e2e/focus.spec.ts` — expect 6 passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/stage.rs`, take the line that spawns `end_jobs` out of `halt` — expect `cargo test -p tetera-api --lib a_halt` to fail in both its tests and, after `cargo build -p tetera-server`, `npx playwright test e2e/focus.spec.ts -g Escape` to fail. Put it back.

## P4.07c: A form from a schema

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, the app, `npm run build` in `web/`, and the extensions packed: `cargo run -p tetera-kit -- pack extensions/rust/ext-scans extensions/rust/ext-zstack --into <a folder>`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/dev/gallery/schemas` — expect *every kind*: a field of each kind, and the value they make beside them.
- [ ] *Check* — expect *Needed* at each field that is empty and must not be, and the focus on *Name*. By keyboard alone, fill them — expect each *Needed* to go, the value to follow, and *Check* to say *It lacks nothing.*
- [ ] In *Points*, *Add* twice, and move the last up — expect the focus on its arrow, and what was typed to go with it. Remove one — expect the focus on the next one's cross.
- [ ] *More settings*, *Crop*, *Set* — expect its three fields; *Clear* — expect *Unset*, and null in the value. Empty *Settle, ms* — expect the same.
- [ ] `scans.raster`, *Autofocus*, *Every* — expect *Tiles* under it, and gone with *First*. Type `its settle is 0 ms or more, not -1` as a refusal — expect *More settings* to open, and *Settle* in the focus with those words; `the stage is busy` — expect it above the form.
- [ ] Install the packages (`curl -X POST -H 'content-type: application/octet-stream' --data-binary @<file> http://127.0.0.1:8312/extensions/packages`), start the server again by its id, and make a project on the Scan tab. Fill `scans.raster` with it and an area of 900 × 200 µm, and run `workflows.run` on `#/dev/things/workflows` with the value made — expect it accepted, and two frames.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 861 passed. `npx playwright test e2e/schemas.spec.ts` — expect 5 passed.
- [ ] `npm run screenshots -- p4.07c` — expect `scans.raster` and `scans.positions`, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/ui/schema/schema.ts`, have `resolved` return `[schema, within]` at once — expect `npm test -- src/ui/schema src/features/dev` to fail in 11 tests, `scans.raster`'s among them. Put it back.

## P4.07c′: The extensions' workflows and panels

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, the app, `npm run build` in `web/`, and the repository's extensions packed with `cargo run -p tetera-kit -- pack <each folder> --into <a folder>`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/scan` — expect the scan's form alone, with no *What to run*.
- [ ] Install the packages (`curl -X POST -H 'content-type: application/octet-stream' --data-binary @<file> http://127.0.0.1:8312/extensions/packages`), start the server again by its id, and load the page again — expect *What to run*, *A scan* chosen, with the extensions' eleven workflows under it.
- [ ] `scans.raster`, *Run* — expect *Needed* at each field it lacks, the focus on the first, and no job. Make a project on *A scan*, type its name, a name and an area of 900 × 200 µm, with an overlap of 0.1, and *Run* — expect its progress, *Done in* some seconds, and a link that opens its dataset in the Gallery. Back on the Scan tab, expect the workflow, its form and its run as they were.
- [ ] Set the overlap to 0.9, *Run* — expect the server's refusal at *Overlap*, in the focus, gone as it is typed again.
- [ ] Run `zstack.tiled` with 2 × 1 tiles, and load the page again as it runs — expect, once it is chosen, its progress. *Cancel* — expect *Cancelled.*
- [ ] `stitch.mosaic`, with the raster's dataset ID from its address in the Gallery — expect it to fail, saying that the calibration has no dark, or no flat. On `#/dev/things`, set `camera.exposure` to 8, and run `simulation.unload`, `calibration.dark`, `calibration.flat` and `simulation.load` with seed 1; run the raster and then the mosaic again — expect *Done*, and *What it gave* to open.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 883 passed. After `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow`, `npx playwright test e2e/workflows.spec.ts` — expect 5 passed.
- [ ] `npm run screenshots -- p4.07c2` — expect a workflow done and a panel refused, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/workflows/store.ts`, have `start` send `given(initial(offer.form))` in place of `given(mine.value)` — expect, after `npm run build`, all 5 of `npx playwright test e2e/workflows.spec.ts` to fail. Put it back.

## P4.08a: The datasets, kept current

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. In a terminal, `curl -N -H 'Accept: text/event-stream' http://127.0.0.1:8312/datasets/changed`.
- [ ] On `#/dev/things/datasets`, run `create_project` with `Tonsil 3` — expect its event, *made*. Start the live view, and capture a burst of 5 into it — expect one event more, as it ends, with the dataset's id.
- [ ] Capture a burst of 20, and run `rename_project` while it goes on — expect it refused, the job named.
- [ ] Once it has ended, `rename_project` to `Liver` — expect an event, the folder `projects/Liver` with both datasets in it and no `projects/Tonsil 3`, and each thumbnail at the same address.
- [ ] `rename` a dataset — expect its new name in `metadata.json`, and in `image.ome.zarr/zarr.json`'s `multiscales`. `export` it as PNG — expect an event, *files*.
- [ ] `get` it — expect no `frames` in its `metadata`; `frames` with `from` 3 and `count` 10 — expect two frames; with `count` 1001 — expect it refused.
- [ ] Put a file of your own in `projects/Liver`, and run `delete_project` — expect an event for each dataset and one for the project, and the folder left with your file alone.
- [ ] With `sensor = "tiny"` and a fresh data root, capture a burst of 1,000 — expect `get` to answer in well under a second, in a few kilobytes, as for a burst of 5.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] `cargo test -p tetera-store --lib changes` and `cargo test -p tetera-api --lib datasets` — expect 9 passed in each.
- [ ] **Broken on purpose:** in `crates/tetera-store/src/store.rs`, take `shared.finish_renaming()?` out of `open` — expect `a_renaming_cut_short_by_a_crash_is_finished_or_forgotten_as_the_store_opens` to fail. Put it back.

## P4.08a′: Projects and their datasets

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Open `http://127.0.0.1:8312/#/gallery` in two windows of 1440 × 900 — expect *None yet.* in the pane of both.
- [ ] *New project…*, `a/b` and Enter — expect it refused at the field, in the server's words. `Tonsil 3` and Enter — expect it chosen in both windows, with *Nothing here yet*.
- [ ] On `#/dev/things`, start the camera, and run `capture.capture` with `{"project": "Tonsil 3", "name": "a burst", "kind": {"kind": "burst", "count": 5}}` — expect its card in both windows as its job ends, with its thumbnail, *Capture, 5 frames*, its size and its date, and *One dataset* in the pane.
- [ ] On the Scan tab, scan into *Tonsil 3* — expect a second card, first. *Open in the Gallery* — expect the scan's name and thumbnail, and *Tonsil 3* chosen. *Back to Tonsil 3* — expect the focus on its card.
- [ ] Search `BURST cap` — expect *1 of 2 datasets*. Empty it; sort by *Size* — expect the larger first, and the same after a visit to the Control tab.
- [ ] By keyboard alone: Tab to the cards, the arrows, Home and End along them, Enter — expect the dataset opened, and the focus in it.
- [ ] On `#/dev/things/datasets`, run `rename` with the burst's id — expect its card's new name at once in both windows. Focus the scan's card, and run `delete` with its id in the other window — expect it gone, and the focus on the one that took its place.
- [ ] Windows of 1024 × 700 and 1920 × 1080 — expect the cards laid out again, and nothing to scroll sideways.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 913 passed. `npx playwright test e2e/gallery.spec.ts` — expect 6 passed.
- [ ] `npm run screenshots -- p4.08a2` — expect no project, a project's cards, and them searched, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/gallery/useDatasets.ts`, have the `changed` event take the dataset out of the list when it says `deleted`, in place of reading it again — expect `npm test -- src/features/gallery` to fail. Put it back.

## P4.08a″: A dataset's details

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8312 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Over HTTP: make *Tonsil 3*, start the camera, capture a burst of 60 into it, save a recipe that demosaics and displays a raw frame, and run it on the burst.
- [ ] On the Scan tab, scan into *Tonsil 3*. Open `http://127.0.0.1:8312/#/gallery` in two windows of 1440 × 900.
- [ ] Open the burst's card — expect *Capture*, 60 frames, 5,472 × 3,648, *Raw colour, RGGB, 12 bits*, a pixel's size, its size and ID; 50 frames, *1 to 50 of 60*, the first taken at 0.000. *The 50 after* — expect *51 to 60 of 60*.
- [ ] *The instrument as it was* — expect the objective, the stage, the light and the sample. Download `metadata.json` — expect the burst's ID in it.
- [ ] Its result — expect the recipe as it ran, each node with its version and parameters, its inputs and its key. *its source* — expect the burst again.
- [ ] The scan's card — expect *Scan*, one frame.
- [ ] Open the burst in both windows. *Rename…* in one — expect the name it had, and the new one in both windows. On its project, *Rename…* to `a/b` — expect it refused in the dialog, in the server's words; to `Kidney` — expect it in both windows.
- [ ] *Delete…* on the burst — expect its result named, and that it can't be undone. Escape — expect it kept, the focus on *Delete…*. Again, and *Delete* — expect it gone, and the other window to say there's no such dataset.
- [ ] Focus the scan's card and press Delete — expect the same question of it. Escape. *Delete…* on the project — expect its dataset named; *Delete* — expect *None yet.*, and `datasets/projects` empty.
- [ ] Nothing in either window's console, not even a 503.
- [ ] With `sensor = "tiny"` and a fresh data root, capture a burst of 1,000 and open its card — expect its first 50 frames in well under a second, and each page after as quick.
- [ ] Stop the server by its id — expect 8312 free.
- [ ] In `web/`, `npm test` — expect 934 passed. `npx playwright test e2e/gallery-dataset.spec.ts` — expect 6 passed.
- [ ] `npm run screenshots -- p4.08a3` — expect a burst and its result, the result, and a project about to be deleted, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/gallery/DeleteDialog.vue`, have the dialog list nothing that goes with what is deleted — expect `npx playwright test e2e/gallery-dataset.spec.ts` to fail. Put it back.

## P4.08b: Frames as deep zoom

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the fixture extension, `cargo build -p ext-fixture-artifacts`.
- [ ] A release server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, its process's id kept. Install `ext-fixture-artifacts` (`POST /extensions/packages`, as `web/e2e/extension.ts` packs it), and start the server again on the same data.
- [ ] Make *Zoom*, start the camera, and capture a burst of 5 into it. Ask for `/api/v1/datasets/<id>/frames/0/image.dzi` — expect *5472 × 3648*, tiles of 256, JPEG, and `Server-Timing: developed` in about half a second. Its tile `image_files/13/0_0.jpg` — expect it in a few ms, `read`.
- [ ] Ask for a dozen of frame 1's tiles at once — expect them all within about half a second, one `developed`, the rest `read` or `chunk`, and one file more in the scratch root's `frames-developed`.
- [ ] Ask for frame 5 of 5, a dataset that isn't, level 14, and tile 99_0 — expect a 404 for each, saying why. `?white=-1` — expect a 400.
- [ ] Capture a burst of 30 and ask for each frame's tile `image_files/0/0_0.jpg` in turn — expect `frames-developed` to hold 26 files, under 2 GiB. Frame 29 again — expect `kept`; frame 0 again — expect `developed`.
- [ ] Save a recipe that demosaics and displays a raw frame and makes labels with `fixture.makes`, an image of the frame's size, one channel of u16, and run it on the burst of 5. Ask for its first labels artifact's `/api/v1/zoom/<artifact>/labels.dzi` — expect `Format="png"`; a tile — expect a PNG of colour type 6, RGB and alpha. Its `image.dzi` — expect `Format="jpg"`.
- [ ] Delete the burst of 30 — expect its frames refused, *no dataset …*.
- [ ] Start the server again — expect `frames-developed` empty. Stop it by its id — expect 8313 free.
- [ ] `cargo test -p tetera-api --lib zoom` and `cargo test -p tetera-workflows --lib develop` — expect 23 and 7 passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/zoom/frames.rs`, keep each frame as if it took no bytes — expect `the_frames_used_least_lately_go_first_and_their_files_once_they_are_let_go` to fail. Put it back.

## P4.08b′: The viewer

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A release server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Over HTTP: make *Liver*, start the camera, capture one frame and a burst of 6, and scan a z range from 990 to 1010 µm by 5 (`scan/scan`).
- [ ] Open `http://127.0.0.1:8313/#/gallery` at 1440 × 900. Open the single frame's card and press *View* — expect `/view/1`, *Frame 1 of 1*, the frame within a second, a navigator, and a scale bar.
- [ ] Focus the picture and press plus until it is near — expect the scale bar shorter, to 0.5 µm. Move the pointer over it — expect where it is in µm, to a tenth. Press 0 — expect the whole frame again. Drag it, and use the wheel — expect it to move and zoom.
- [ ] Open the burst's card and press its third frame's number — expect `/view/3`, *Frame 3 of 6*. Wait a moment, and press Page Down — expect frame 4 within a third of a second, as it was read ahead. Press Page Up — expect frame 3.
- [ ] Focus the slider, press Home, then focus the picture and press Page Down five times at once — expect frame 6, with *After* disabled. In the network panel, expect the frames passed given up.
- [ ] Open the z range's card and press *View* — expect *Frame 1 of 5*, z *990.00 µm*. The slider's right arrow — expect z *995.00 µm*; End — expect *1010.00 µm*.
- [ ] Go to `#/gallery/<the z range's id>/view/99` — expect *The dataset has no frame 99.* Press *Back to …* — expect the dataset's page.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free.
- [ ] In `web/`, `npm test` — expect 966 passed. `npx playwright test e2e/viewer.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.08b2` — expect a burst's frame and a stack's plane, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/viewer/deepZoom.ts`, let the frame shown go as soon as another is asked for — expect `npx playwright test e2e/viewer.spec.ts` to fail at *the frame shown stays until the next one's tiles have come*. Put it back.

## P4.08b″: Over a frame

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`; the fixture extension, `cargo build -p ext-fixture-artifacts`; and the app, `npm run build` in `web/`.
- [ ] A release server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the fixture extension (`POST /extensions/packages`, as `web/e2e/extension.ts` packs it), and start the server again on the same data.
- [ ] Over HTTP: make *Liver*, start the camera, capture a burst of 3 as *a burst*. Save a recipe *labelled* that demosaics, displays, and keeps the fixture's labels (`fixture.makes`, an image of the frame's size, one channel, `u16`), and run it on the burst. Keep a pyramid of 3,000 × 2,000 with the burst by the workflow `fixture.keeps` (`regions`).
- [ ] Open `http://127.0.0.1:8313/#/gallery/<the burst's id>/view/1` at 1440 × 900 — expect *Over it* with *labelled: image, A result* and *labels, Labels*, neither chosen, and no sliders.
- [ ] Choose *labels* — expect a colour a pixel over the frame within a second, and a slider at 60 %. Press its left arrow four times — expect 40 %, and the labels fainter. Choose the result — expect it laid over the frame.
- [ ] Wait a moment, focus the picture and press Page Down — expect *Frame 2 of 3*, both still chosen and the labels at 40 %, within a second.
- [ ] Press plus until a pixel is several screen pixels across — expect each pixel a square, with sharp edges. Press 0 — expect the whole frame, smooth.
- [ ] Open the result's page — expect three *View it*, each of a frame. Press the first — expect *labels, of frame 1*, the labels by themselves, and nothing over them.
- [ ] Open the burst's page and press the pyramid's *View it* — expect *mosaic*, in deep zoom, with the cursor's place.
- [ ] Go to `#/gallery/<the burst's id>/view/00000000-0000-7000-8000-000000000000` — expect *The dataset has no such picture.*
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free.
- [ ] In `web/`, `npm test` — expect 977 passed. `npx playwright test e2e/over-a-frame.spec.ts` — expect 5 passed.
- [ ] `npm run screenshots -- p4.08b3` — expect a frame with its layers and labels by themselves, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/viewer/layers.ts`, leave the results' frames out of what lies over a frame, and `npm run build` — expect `npx playwright test e2e/over-a-frame.spec.ts` to fail at *a result and its labels over a frame*. Put it back, and build again.

## P4.08c: Uploads and import

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`. Pictures written by another program, a known pattern in each: here Windows' own encoders (WIC, through PowerShell's `PresentationCore`), 512 × 384 at 50,800 dpi: a 16-bit grey PNG, an RGBA PNG, a 16-bit grey TIFF of three pages and an RGB TIFF, both Deflate's, a grey TIFF in LZW, and a grey and a colour JPEG.
- [ ] A release server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, its process's id kept. Make *Imports* (`datasets/create_project`).
- [ ] Upload each picture (`POST /api/v1/uploads?name=<its name>`, the file as the body) and import it (`datasets/import`, the project and the upload's id) — expect 201 with its id, then a job that succeeds, and a dataset of kind *import* named by the file. The PNGs and TIFFs: their pixels the pattern, every one, exported again as PNG; the RGBA PNG as RGB; the TIFF's three pages three frames; 0.5 µm a pixel, known. The JPEGs: grey as one channel, colour as three, within JPEG's loss of the pattern; 1 µm, not known.
- [ ] Import the LZW TIFF — expect its job failed, saying *compression 5*, and the scratch root's `uploads` empty.
- [ ] Upload a text and import it — expect it refused at once, *not a PNG, a TIFF or a JPEG*, and `uploads` empty. Import a picture into *Nowhere* — expect it refused, *no project named*, and the upload still there.
- [ ] Upload as `../x.png`, `CON.png`, `a:b.png` and `x.` — expect a 422 for each, saying why.
- [ ] Ask to upload 4 GiB and a byte, said in its length, sending none — expect a 413 at once.
- [ ] Send 8 MiB of an upload said to be 100 MiB, and go — expect its file in `uploads` while it comes, and gone once the client has gone.
- [ ] Upload a gibibyte — expect a 201 within a few seconds; import it — expect it refused, and removed.
- [ ] Start the server again on the same data — expect `uploads` empty. Stop it by its id — expect 8313 free.
- [ ] `cargo test -p tetera-store --lib import::` and `cargo test -p tetera-api --lib uploads::` — expect 10 and 7 passed. `cargo run --release -p tetera-api --example import` — expect each format's pixels the same, exported again.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/uploads.rs`, keep a dropped upload's file (`Removed`'s `drop`) — expect `an_upload_cut_short_by_a_client_that_goes_leaves_nothing` to fail. Put it back.

## P4.08c′: Import and export on the page

- **Prerequisites:** the server built for release, `cargo build --release -p tetera-server`, and the app, `npm run build` in `web/`. Pictures written by another program: here P4.08c's, by Windows' own encoders, a 16-bit grey PNG, an RGB TIFF and a colour JPEG; a text; and a gibibyte of zeros named `big.png`.
- [ ] A release server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Over HTTP: make *Liver*, start the camera, and capture a burst of 3 as *a burst*.
- [ ] Open `http://127.0.0.1:8313/#/gallery` at 1440 × 900 and choose *Liver* — expect *Import pictures…* and, above the cards, *PNG, TIFF or JPEG pictures dropped here, or chosen, are imported into this project.*
- [ ] Hold the three pictures over the datasets — expect a dashed outline and *Drop them to import them into this project.* Drop them — expect each *Uploading*, then *Importing*, then *Imported* with *Open it*, and three cards more, each *Import, one frame*.
- [ ] *Import pictures…*, the text — expect *Couldn't be imported* and *not a PNG, a TIFF or a JPEG* at its file. *Put away* — expect it gone.
- [ ] *Import pictures…*, `big.png`, and press *Cancel big.png* while its bytes go — expect *Cancelled*, and the scratch root's `uploads` empty.
- [ ] Open *a burst*. *Export*, OME-TIFF — expect *Download image.ome.tif*, and `exports/image.ome.tif` among its files. *PNG, a frame*, frame 2 — expect *Download frame-00001.png*. Download it — expect the server's file, byte for byte.
- [ ] Back in *Liver*, import the PNG and the OME-TIFF just downloaded — expect *Import, one frame* and *Import, 3 frames*, the burst's frames.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free.
- [ ] In `web/`, `npm test` — expect 994 passed. `npx playwright test e2e/import-export.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.08c2` — expect a project's imports, files held over it, and a frame's export, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/api/uploads.ts`, never tell the bytes sent — expect `npx vitest run src/api/uploads.test.ts` to fail at *sends the file*. Put it back.

## Checkpoint F: the Gallery, from capture to deletion

The owner runs this. The agent ran it once at P4.08c′, from a script driving Chromium, under the owner's standing approval.

- **Prerequisites:** `main` after P4.08c′; port 8310 free; a browser on Windows; a PNG, a TIFF or a JPEG on Windows, from any program; Fiji, or another program that reads OME-TIFF, to open what is exported (optional).
- [ ] `cargo xtask app` — expect *tetera-server: listening on http://127.0.0.1:8310*. Open `http://localhost:8310/#/gallery` on Windows — expect *Projects*, and *New project…*.
- [ ] **Projects:** *New project…*, *Liver* — expect it listed, with nothing in it yet. Make *Skin* too.
- [ ] **Capture into it:** start the live view on `#/control`. On `#/dev/things/capture`, run `capture` with `{"project": "Liver", "name": "one frame", "kind": {"kind": "single"}}`, then with `{"project": "Liver", "name": "a burst", "kind": {"kind": "burst", "count": 5}}` — expect, back in the Gallery, two cards, each with its thumbnail, its kind and its frames, newest first.
- [ ] **Scan into it:** keep the Gallery open in another tab. On the Scan tab, scan four tiles into *Liver* (the opposite corner at 3000, 2700), then a z range of five planes from 1000 µm by 2 — expect two cards more in the other tab, each as its scan ends.
- [ ] **Find and sort:** type *burst* in the search — expect the burst alone; sort by name — expect the cards in order.
- [ ] **A dataset's details:** open the burst — expect its picture, who made it and when, its frames, pixels, format, a pixel's size and size on disk; its files; its frames' table, each with its time and place; and *The instrument as it was*.
- [ ] **The viewer:** press *View* — expect *Frame 1 of 5*, the frame in deep zoom, a navigator and a scale bar. Zoom with the wheel and the plus key until a pixel is several screen pixels — expect square pixels, and the pointer's place in µm. Page Down — expect *Frame 2 of 5*. Open the z range and *View* it — expect its z beside each plane.
- [ ] **Export:** on the burst's page, *Export*, OME-TIFF — expect its percent, then *Download image.ome.tif*. Download it, and open it in Fiji — expect five frames of 5,472 × 3,648, with their pixel size. *PNG, a frame*, frame 2 — expect *Download frame-00001.png*; open it in Windows' Photos — expect the frame, its raw colours as measured.
- [ ] **Import:** drag the picture from Windows' Explorer onto *Skin*'s datasets — expect a dashed outline as it is held, then its upload, then its import, then *Imported* and its card. Drop the PNG just exported too, and a text file — expect the PNG imported, and the text *Couldn't be imported*, saying why at its file.
- [ ] **Rename:** rename the burst, and *Skin* — expect each new name at once, on its card and on its page.
- [ ] **Delete:** delete the single frame — expect a dialog saying what goes with it; confirm — expect its card gone. Delete *Skin* — expect a dialog listing its datasets; confirm — expect it gone, with its datasets.
- [ ] **In both themes:** the Gallery, a dataset's page and the viewer — expect each legible, the cards' thumbnails and the viewer's frame the same in each.
- [ ] Ctrl-C in the terminal — expect the server stopped, and 8310 free.
- **Result:** see [P4.08c′'s notes](notes/P4.08c2-import-and-export-on-the-page.md#checkpoint-f).

## P4.09a: Recipes, edited as a list: the server's part and the editor's model

- **Prerequisites:** the server built, `cargo build -p tetera-server`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, its process's id kept.
- [ ] `GET /pipeline/catalogue` — expect 15 entries, each with its id, version, summary, inputs, outputs, parameters, backends, `fusable` and `stateful`, and none `unavailable`.
- [ ] `POST /pipeline/check` with `crates/tetera-pipeline/recipes/crop-and-measure.json` as its `recipe`, the crop's width 0, and follow the invocation to its end — expect one problem, *node `crop`, parameters at `/width`*, *a crop is at least 1 × 1, not 0 × 256*, its place `{"kind": "parameters", "node": "crop", "pointer": "/width"}`.
- [ ] Check `denoise.json` with its display's first white level -1, a statistics step `measure` fed by `nowhere.image`, and an output `table` from `gone.table` — expect three problems at once, placed at `{"kind": "parameters", "node": "show", "pointer": "/levels/0/white"}`, `{"kind": "port", "node": "measure", "port": "image"}` and `{"kind": "output", "name": "table"}`.
- [ ] Check crop-and-measure with its measure's node `tetera.measure`, and a crop's field `depth` — expect `{"kind": "node", "node": "measure"}`, *no node `tetera.measure` is registered*, and *node `crop`, parameters at `/depth`*, *unknown field `depth`…*.
- [ ] Check crop-and-measure as it is — expect no problems.
- [ ] Stop the server by its id — expect 8313 free, and no warnings in its log.
- [ ] In `web/`, `npm test` — expect 1,010 passed.
- [ ] **Broken on purpose:** in `web/src/features/recipes/ports.ts`, take out the types' filter, `.filter(({ type }) => accepts(wanted, type))` in `sourcesFor` — expect `npx vitest run src/features/recipes` to fail at *filter what a step’s input is offered*. Put it back.

## P4.09a′: The library and the editor's list

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Open `http://127.0.0.1:8313/#/workspace` at 1440 × 900 — expect *Recipes*: under *Tetera's own*, *live chain*, *crop and measure*, *denoise*, *denoise and colour* and *raw-to-colour*, each *Read only*; under *Yours*, *None saved yet.*; *New recipe*; and beside them *Open a recipe from the library, or begin a new one.*
- [ ] Over HTTP, save a copy of `denoise` as *mine* — expect *mine* under *Yours*, *Changed* and the time, at the library's next read, within six seconds, without a reload.
- [ ] Open *crop and measure* — expect `#/workspace/crop%20and%20measure`, its link marked, *Tetera's own, read only: what you change here is a copy.*, the input *frame*, the steps *crop* then *measure*, each input *from* what feeds it, and nothing marked.
- [ ] By keyboard alone: Tab to *Add a step*, Enter, type `bilat`, Down, Enter — expect *bilateral* added last, the focus in its id, its *image* marked *Nothing feeds it*.
- [ ] Alt+Up twice — expect *bilateral* first, the focus still in it, and nothing else marked.
- [ ] *Remove crop* — expect *measure*'s *image* marked *crop.image isn't there*, and so the output *cropped*; the focus in *measure*'s id.
- [ ] Click the heading and press Ctrl+Z — expect *crop* back and its marks gone. Ctrl+Shift+Z — removed again. *Undo* until it is disabled — expect the recipe as it was opened, and the focus on the heading.
- [ ] Rename the input *frame* to `a.b` — expect *A name can't be empty or hold a dot*. Escape — expect *frame* again. Rename it *crop* — expect *Another has this name*. Rename it *picture* — expect *crop*'s *image* from *picture*.
- [ ] Retype *picture* as *Raw frame* — expect its channels and samples gone; as *Image* — expect *Three, colour* and *16-bit*.
- [ ] Open the Gallery, then the Workspace — expect `#/workspace/crop%20and%20measure`, as it was left.
- [ ] *New recipe* — expect `#/workspace`, *A new recipe*, *No inputs yet.*, *No steps yet: add one from the nodes.* and *No outputs yet.*, and no link marked.
- [ ] Open `#/workspace/nothing` — expect *nothing couldn't be opened:* and the server's words.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free, and no warnings in its log.
- [ ] In `web/`, `npm test` — expect 1,024 passed. `npx playwright test e2e/recipes.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.09a2` — expect the library, a recipe open with a step marked, and the palette, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/recipes/RecipeEditor.vue`, give every step `:unfed="NONE"` — expect `npx vitest run src/features/recipes` to fail at the inputs', the palette's, the moves' and the removal's tests. Put it back.

## P4.09a″: A step's inputs and parameters

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Open `http://127.0.0.1:8313/#/workspace/raw-to-colour` at 1440 × 900 — expect each step's inputs chosen (*rgb*'s *raw* is *even.raw*), each step's version *The latest, 1*, *Parameters* and *Takes none* for the dark and the flat, the demosaicking's and the colour's parameters as JSON, the output *image* from *colour.image*, and nothing marked.
- [ ] Open *raw of rgb* — expect *Nothing*, *dark*, *flat*, *raw*, *less_dark.raw* and *even.raw*: the raw frames above it, and not *rgb.image* or *colour.image*. Open *image of colour* — expect *Nothing* and *rgb.image* alone.
- [ ] Choose *Nothing* for *image of colour* — expect *Nothing feeds it* under it, and `{}` as its inputs in *The recipe as JSON*. Click the heading and press Ctrl+Z — expect *rgb.image* again and the mark gone.
- [ ] Open *crop and measure*, and the crop's *Parameters*. Give *Width* 128 — expect `"width":128` in the summary. *Undo* — expect 256 in the summary and the field.
- [ ] The crop's *Version* — expect *The latest, 1* and *1*, *1* chosen. Choose *The latest, 1* — expect no `version` in the crop's JSON.
- [ ] *Remove crop* — expect *measure*'s *image* and the output *cropped* still showing *crop.image*, each marked *crop.image isn't there*. *Undo*.
- [ ] *Add an output* — expect *output*, from *measure.table*, the focus in its name. Again — expect *output_2*.
- [ ] *New recipe* — expect *Add an output* disabled. Build *crop and measure* from nothing: the input *frame*; a crop and a statistics step from the palette, the statistics renamed *measure*; the crop fed from *frame* and *measure* from *crop.image*; the crop at version 1; its *x*, *y* and *Width* given — expect the summary still `{}` and *Not yet an edit: it lacks Height.*; its *Height* — expect `{"x":64,"y":64,"width":256,"height":256}`; the outputs *statistics* from *measure.table* and *cropped* from *crop.image*. Expect nothing marked, and *The recipe as JSON* the same as `get_recipe`'s *crop and measure*, step for step.
- [ ] Open *crop and measure*, add a *bilateral* step and move it first — expect *image of crop* to offer *Nothing* and *frame*. Feed the bilateral from *frame* — expect *bilateral.image* offered too, and chosen, nothing marked.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free, and no warnings in its log.
- [ ] In `web/`, `npm test` — expect 1,028 passed. `npx playwright test e2e/recipes.spec.ts` — expect 5 passed.
- [ ] `npm run screenshots -- p4.09a3` — expect a step's parameters half given, a choice's list, and the recipe as JSON, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/recipes/RecipeEditor.vue`, offer every step's input `outputSources` as well as `sourcesFor`'s — expect `npx vitest run src/features/recipes` to fail at the choices' test. Put it back.

## P4.09a‴: The check, placed, and saving

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Open `http://127.0.0.1:8313/#/workspace/crop%20and%20measure` at 1440 × 900 — expect, once it is checked, *Save* disabled with *One of Tetera's own has this name: save it as another.*, *Save as…* enabled, and no *Delete*.
- [ ] Open the crop's *Parameters* and give *Width* 0 — expect, within a second, *a crop is at least 1 × 1, not 0 × 256* under *Width*, *a problem* in the summary, *It has a problem, shown where it is.*, and both *Save* and *Save as…* disabled. *Undo* — expect the problem gone.
- [ ] *Remove crop* — expect *measure*'s *image* and the output *cropped* marked *crop.image isn't there*, the check's own words not said again there, and *It has 2 problems, each shown where it is.* *Undo*.
- [ ] Name the recipe `` (nothing) — expect *Give it a name first.*; ` x` — expect *A recipe's name is 1 to 64 characters…*; `denoise` — expect *One of Tetera's own has this name…*. Name it *crop and measure* again.
- [ ] *Save as…* — expect a dialog, its name *crop and measure*. Give `denoise` — expect *Another recipe has this name.* at the field. Give `mine` — expect `#/workspace/mine`, the heading *mine*, *mine* under *Yours* within six seconds, *Nothing to save: it is as it was saved.*, and *Delete*.
- [ ] Change what it does — expect *Save* enabled, with no reason. Open *denoise* from the library — expect *Drop the changes to mine?*. *Cancel* — expect *mine*, the change kept. *Save* — expect *Nothing to save*. Open *denoise* — expect no question.
- [ ] Open *mine* — expect the saved change. Change it again, and press *New recipe* — expect *Drop the changes to mine?*. *Drop them* — expect `#/workspace` and *A new recipe*.
- [ ] Open *mine*, change it, and reload the page — expect the browser's own question before it leaves. Stay.
- [ ] *Delete* — expect *Delete mine?* and *It is deleted from the library, and can't be brought back.* *Delete* — expect `#/workspace`, *Open a recipe from the library, or begin a new one.*, and *mine* gone from *Yours* within six seconds.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free, and no warnings in its log.
- [ ] In `web/`, `npm test` — expect 1,038 passed. `npx playwright test e2e/recipes.spec.ts` — expect 7 passed.
- [ ] `npm run screenshots -- p4.09a4` — expect a problem at its parameter, *Save as*'s dialog, and the question before changes are dropped, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/recipes/check.ts`, ask the check at once, `void ask(now)`, not after `PAUSE` — expect `npx vitest run src/features/recipes` to fail at the check's test and *Save*'s reasons'. Put it back.

## P4.09b: Runs and their results

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Make a project *slides*, and capture one frame into it as *first*, then as *second* (`capture.capture`). Save the recipe `developed` of `web/e2e/runs.spec.ts` (`pipeline.save_recipe`): a raw frame demosaiced and shown.
- [ ] Open `http://127.0.0.1:8313/#/workspace/denoise` at 1440 × 900. *Run on…* — expect it enabled, and a dialog offering *slides*' *second* and *first*, the newest first. Choose *first*, *Run on one* — expect, at *first*, *invalid_argument: recipe `denoise` takes an image of 3 channels of u16 …; the dataset's frames are a raw frame*, *One couldn't be run: it says why.*, and *first* still chosen. *Cancel*.
- [ ] Open *developed*, and change what it does — expect *Run on…* disabled, with *Save it to run it: a run runs the recipe as saved.* *Undo* — expect it enabled.
- [ ] *Run on…*: choose both, *Whole*, *Run on 2* — expect the dialog closed, and under *Runs*, *developed on first* and *developed on second*, each *Done in … s: one result*, with a link to its results.
- [ ] The library's ▷ beside *developed* — expect *Run developed on…*, nothing chosen. Choose *first*, leave *In tiles*, *Run on one* — expect *Reused: the same recipe had run on the same inputs*: a run's tiles aren't in its key.
- [ ] Open *developed*'s *show* parameters, give the first level's white 2047, change what it does, and *Save*. Run it on *first* from its ▷ — expect *Done in … s: one result*.
- [ ] *Results of first* — expect `#/results/<first's id>`, *Results of first*, and two runs, the newest first, the older marked *Reused by a run just now*. Open each *Where it came from* — expect *Recipe* developed, *Frames* Whole, *Given* raw, the frames, *Calibration* None, Tetera's version, the backend, the key, and the steps `rgb` and `show` at version 1, the newest's white 2047, the older's 4095.
- [ ] *View “image”* on the newest — expect the result's frame 1 in the viewer. Back.
- [ ] Beside the newest's *Run again*, expect *developed as it is saved now, in the same tiles or whole frames.* *Run again* — expect it marked *Reused by a run just now*, and a fourth run under *Runs*, reused, none of them linked.
- [ ] Open *second* in the Gallery, and *Its results in the Workspace* — expect *Results of second*, one run.
- [ ] Open the results of one of *first*'s results — expect *It is a result: a recipe runs on its source, whose results these aren't.*, and a link to *first*'s.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free, and in its log no warnings, and no errors but the refusal of `denoise`.
- [ ] In `web/`, `npm test` — expect 1,055 passed. `npx playwright test e2e/runs.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.09b` — expect *Run on…*'s dialog, the runs, and a dataset's results, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/recipes/runs.ts`, don't read a run's end once its job leaves the active jobs (`else void settle(run)` taken out of `follow`) — expect `npx vitest run src/features/recipes/runs.test.ts` to fail at the runs followed to their end. Put it back.

## P4.09b′: A result's tables, and two compared

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Make a project *Kidney*, and capture a series of five frames into it as *cortex* (`capture.capture`, `series`, 50 ms apart). Save the recipe `measured` of `web/e2e/results.spec.ts` at a white of 4095 (`pipeline.save_recipe`): each frame developed, and its statistics.
- [ ] Open `http://127.0.0.1:8313/#/workspace/measured` at 1440 × 900. *Run on…*, *cortex*, *Whole*, *Run on one* — expect *Done in … s: one result*.
- [ ] Open *show*'s parameters, give the first level's white 2047, change what it does, and *Save*. The library's ▷ beside *measured*: *cortex*, *Whole*, *Run on one* — expect a second run, done.
- [ ] *Results of cortex* from the newer run, and its *Its values* — expect five rows, *5 of 5 frames*, and thirteen columns: `table.max.0` … `table.std.2`, and `table.pixels`.
- [ ] Sort by `table.mean.0` — expect it ascending, the frames in the order of their means as `datasets.frames` gives them. Again — expect it descending.
- [ ] *Two runs compared* — expect the older first and the newer second, *One thing differs*, `show.parameters.levels.0.white` 4095 and 2047. *At frame, of 5*: 3 — expect `table.mean.0` marked *differs*, and `table.pixels` alike.
- [ ] Give *show*'s white 1023 and *Save*. Back to *Results of cortex* — expect beside each *Run again*, *measured has changed since it ran, and runs as it is saved now:*, the newer's `show.parameters.levels.0.white` *2047 then, 1023 now*, the older's *4095 then, 1023 now*.
- [ ] *Run again* on the older — expect a third run at the top, *measured as it is saved now, in the same tiles or whole frames.*, and the comparison still on the two it had.
- [ ] Delete `measured` (`pipeline.delete_recipe`), and reload — expect *measured is no longer saved, so it can’t be run again.*, and *Run again* disabled.
- [ ] Nothing in the console throughout.
- [ ] Stop the server by its id — expect 8313 free, and in its log no warnings, and no errors but `measured` not found once it is deleted.
- [ ] In `web/`, `npm test` — expect 1,088 passed. `npx playwright test e2e/results.spec.ts` — expect 4 passed.
- [ ] `npm run screenshots -- p4.09b2` — expect a run's values sorted, and two runs compared, light and dark, in `docs/m4/notes/img/`.
- [ ] **Broken on purpose:** in `web/src/features/recipes/compare.ts`, make `leaves` blind to nested parameters (`if (true) put(…)`) — expect `npx vitest run src/features/recipes/compare.test.ts` to fail at the nested parameter that differs. Put it back.

## P4.10a: Annotations and measurements: the server's part, and the shapes' model

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Make a project *Kidney*, and capture one frame into it as *cortex* (`capture.capture`, `burst` of 1). Read its pixel's size, *p*, from `datasets.get`.
- [ ] Follow `GET /workspace/changed` in another terminal (`curl -N`).
- [ ] `workspace.save_annotations` on frame 0: a box at (40, 30), 100 × 50, labelled *a nucleus*; and a triangle (300, 200), (300, 320), (460, 200) — expect them back with an artifact's id, and one `changed` event, the dataset and frame 0.
- [ ] `workspace.measure` with the two — expect the box's area 5,000 px and 5,000 *p*² µm², its perimeter 300 px; the triangle's area 9,600 px, its perimeter 480 px; each with three channels' mean, deviation, least and most, over 5,000 and about 9,600 pixels.
- [ ] Again with the triangle's points the other way round — expect the same area.
- [ ] Open `http://127.0.0.1:8313/#/gallery`, then *cortex* — expect among its artifacts *shapes*, of frame 1, annotations by user, and its `annotations.json`.
- [ ] Stop the server by its id, and start it again on the same data root. `workspace.annotations` of *cortex* — expect frame 0, the same two shapes, the same artifact.
- [ ] `workspace.delete_annotations` of frame 0 — expect `true`, and a `changed` event. Again — expect `false`, and no event.
- [ ] A box at (5470, 0), 20 × 20, saved — expect it refused, *invalid_argument*, the box beyond the frame, whichever sensor the simulator took. Frame 1 measured — expect *not_found*, there is no frame 1.
- [ ] Stop the server by its id — expect 8313 free, and in its log no warnings, and no errors but the two refusals.
- [ ] `cargo run -p tetera-api --example annotations -- --smoke` — expect the box's and the triangle's areas, the shapes back after the restart, and *smoke: ok*.
- [ ] `cargo test -p tetera-store -- annotations measures` — expect 18 passed; `cargo test -p tetera-api workspace` — expect 3 passed. In `web/`, `npx vitest run src/features/annotations` — expect 15 passed.
- [ ] **Broken on purpose:** in `crates/tetera-store/src/annotations/measure.rs` and `web/src/features/annotations/shapes.ts`, take the absolute value off the area (`twice / 2.0`, `twice / 2`) — expect the polygon's unit to fail on the server, and the two either-way-round units in the browser's. Put them back.

## P4.10a′: Drawing on the viewer

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Make a project *Kidney*, and capture a burst of two frames into it as *cortex* (`capture.capture`). Read its pixel's size, *p*, from `datasets.get`.
- [ ] Open `http://127.0.0.1:8313/#/gallery`, then *cortex*, then *View* — expect frame 1 in deep zoom, and in the pane *Shapes*: the tools *Choose*, *Point*, *Line*, *Polygon* and *Box*, *Choose* pressed, and *No shapes drawn on this frame.*
- [ ] Press *Box*, and drag across a nucleus — expect a dashed box to the pointer, and under the tools *Drawing:* its area in µm² and its perimeter in µm as it goes; let go — expect *Box 1* drawn and labelled over the frame, listed and chosen, its area and perimeter beside it.
- [ ] Turn the wheel over the frame — expect it nearer about the pointer, the box larger on the page and its measures the same. Press *Point*, and press on the frame — expect *Point 2*, at its place in µm.
- [ ] Press *Line*, press at one end and then at the other — expect *Line 3*, its length in µm.
- [ ] Press *Polygon*, Tab to the frame, and press Space — expect a crosshair at the frame's middle, and a point at it. Move the frame by the arrows and press Space twice more, then Enter — expect *Polygon 4*, its area and perimeter. Begin another, press Space once and then Escape — expect it let go.
- [ ] Press *Choose*, then *Box 1* in the list — expect it chosen, with a handle at each corner. Type *a nucleus* in *Label* — expect the label over the frame to follow. Drag the box by its middle, and its bottom right handle outward — expect it moved and larger, its area larger.
- [ ] Focus the frame, and press the right arrow, then Shift and the down arrow — expect the box nudged one pixel of the frame, then ten, and the frame not moved. Press Escape — expect none chosen, and the arrows moving the frame again.
- [ ] Choose *Point 2*, and press Delete — expect it gone from the frame and the list.
- [ ] Page Down to frame 2 — expect no shapes; Page Up to frame 1 — expect the three still there.
- [ ] Switch the theme to dark — expect the shapes, their labels and the handles as clear over the frame, a light line on a dark halo.
- [ ] Stop the server by its id — expect 8313 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/annotations src/features/viewer` — expect 157 passed; `npx playwright test e2e/drawing.spec.ts` — expect 4 passed.
- [ ] **Broken on purpose:** in `web/src/features/annotations/ShapesLayer.vue`, nudge by a CSS pixel rather than a frame's, `(event.shiftKey ? SHIFTED : NUDGE) / props.view.scale` — expect the nudge's units at zooms 0.5 and 4 to fail, and at 1 to pass. Put it back.

## P4.10a″: Kept, and the measurements' table

- **Prerequisites:** the server built, `cargo build -p tetera-server`, and the app, `npm run build` in `web/`.
- [ ] A server on 8313 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Make a project *Kidney*, and capture a burst of two frames into it as *cortex* (`capture.capture`).
- [ ] Open `http://127.0.0.1:8313/#/gallery`, then *cortex*, then *View* — expect under the picture *Measurements* and *Draw a shape to measure it.*
- [ ] Press *Box*, and drag across a nucleus — expect *Saved.* under the tools, and in *Measurements* a row: *Box 1*, *Box*, its length and area in µm as the list says, its pixels, and a mean and a deviation for each channel. The picture doesn't move as the row comes.
- [ ] Type *a nucleus* in *Label*, and Tab away — expect *Saving…*, then *Saved.*, and the row's label *a nucleus*.
- [ ] Reload the page — expect the box back where it was, labelled *a nucleus*, and its row.
- [ ] Press *Choose*, focus the frame, and press the right arrow three times; wait a second, and reload — expect the box three pixels of the frame to the right of where it was.
- [ ] Drag the box by its middle, and let go; draw a point beside it — expect two rows, the box's area the same and its intensity changed. Page Down to frame 2 — expect no rows, and *Draw a shape to measure it.*; Page Up — expect the two rows again.
- [ ] Open the same frame in a second tab, remove the point there — expect the first tab to follow within a second: the point gone from the picture, the list and the table.
- [ ] Press *Export as CSV* — expect `measurements-frame-1.csv`, its first line `label,kind,length_um,area_um2,pixels,` and the channels' means and deviations, and a line for each row, the numbers whole.
- [ ] Install the artifacts' fixture extension (`POST /extensions/packages`, packed as `web/e2e/extension.ts` packs it), then stop the server by its id and start it again on the same data root. Save a recipe that develops the frame and has `fixture.makes` make a table *nuclei* with columns `x` and `y`: two points inside the box and one outside it. Run it on *cortex* (`pipeline.run`), and reload once its result is listed — expect *Count the points of* over the table; choose *nuclei* — expect a *Count* column, 2 for the box and none for the point, as only a polygon or a box holds points.
- [ ] Type a label of 65 characters — expect only 64 taken.
- [ ] Choose the box, focus the frame, press the right arrow, and at once stop the server by its id — expect *The server isn't answering* in place of the tab. Start it again on the same data root — expect the tab back as it was within ten seconds or so, *Saved.*, the table measured again, and after a reload the box a pixel of the frame further right.
- [ ] Switch the theme to dark — expect the table as clear.
- [ ] Stop the server by its id — expect 8313 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/annotations src/features/viewer` — expect 205 passed; `npx playwright test e2e/drawing.spec.ts` — expect 6 passed.
- [ ] **Broken on purpose:** in `web/src/features/annotations/ShapesLayer.vue`, take out `resting = setTimeout(rested, REST)`, so that nudges' change never ends — expect the spec *a shape nudged by the keys is kept once they rest* to fail, the server's box where it was, and two of the layer's units to fail. Put it back.

## P4.10b: Outlines over the frame

- **Prerequisites:** the server and the fixture extensions built, `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow`, and the app, `npm run build` in `web/`.
- [ ] A server on 8314 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Install the artifacts' fixture extension (`POST /extensions/packages`, packed as `web/e2e/extension.ts` packs it), then stop the server by its id and start it again on the same data root.
- [ ] Make a project *Kidney*, and capture a frame into it as *cortex* (`capture.capture`, single). Save a recipe that develops the frame and has `fixture.makes` make a table *nuclei*, annotations *outlines* of 2,000 circles of 20 points in a grid across the frame, labelled from 1, and a report *summary* that shows both. Run it on *cortex* (`pipeline.run`), and wait for its result.
- [ ] Open `http://127.0.0.1:8314/#/gallery`, then *cortex*, then *View* — expect under *Over it* *outlines*, *Outlines*, unchosen, after the result.
- [ ] Choose *outlines* — expect no slider for it; the circles drawn across the whole frame, a light line on a dark halo, under the navigator and the scale bar; and over the picture's top left *outlines: 2,000 in view, … per mm²; 2,000 in the frame, … per mm²*, the densities the count over the frame's area at its pixel's size.
- [ ] Focus the frame and press + six times — expect fewer in view, the count in the frame the same, and each circle labelled with its number above it once it is wide enough to read.
- [ ] Click inside a circle — expect it drawn again, thicker, in the accent colour. Click between circles — expect none chosen. Drag the picture — expect it to move and the choice to stay.
- [ ] Draw a box with the shapes' tools — expect *Over it* not to offer the shapes drawn by hand.
- [ ] Press 0, and pan the picture across the frame with the arrows and by dragging — expect it to follow at once, the circles moving with it.
- [ ] Unchoose *outlines* — expect the circles and the counts gone.
- [ ] Switch the theme to dark, and choose *outlines* again — expect the circles and the counts as clear.
- [ ] With 10,000 circles in place of 2,000, pan and zoom — expect panning at 60 frames a second, and no frame of a zoom much over 70 ms.
- [ ] Stop the server by its id — expect 8314 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/results src/features/viewer` — expect all passed; `npx playwright test e2e/outlines.spec.ts` — expect 4 passed.
- [ ] **Broken on purpose:** in `web/src/features/results/outlines.ts`, shift `seen`'s box by a field of view: `left: (width - x) / scale` and `right: (2 * width - x) / scale` — expect the culling's, the drawing's, the layer's and the counts' units to fail, and the spec *are all drawn across the frame* to find 0 drawn of 240. Put it back.

## P4.10b′: Recognition's table, and its summary

- **Prerequisites:** the server and the fixture extensions built, `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow`, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Install the artifacts' fixture extension (`POST /extensions/packages`, packed as `web/e2e/extension.ts` packs it), then stop the server by its id and start it again on the same data root.
- [ ] Make a project *Kidney*, and capture a frame into it as *cortex* (`capture.capture`, single). Save a recipe that develops the frame and has `fixture.makes` make a table *nuclei* of columns *nucleus*, *x* and *y* in px and *area* in px², annotations *outlines* of 2,000 circles of 20 points and sizes that differ, in a grid across the frame, labelled from 1, the table's rows theirs, and a report *summary* that shows both. Run it on *cortex* (`pipeline.run`), and wait for its result.
- [ ] Open `http://127.0.0.1:8315/#/gallery`, then *cortex*, then *View* — expect under the picture *Measurements* alone, no switch.
- [ ] Choose *outlines* under *Over it* — expect under the picture a switch of *Measurements*, *nuclei* and *summary*, *Measurements* chosen, and the measurements' table as before.
- [ ] Choose *nuclei* — expect a table headed *nucleus*, *x (px)*, *y (px)*, *area (px²)*; *Rows 1 to 100 of 2,000*; the rows from 1, each number a button; the numbers to four figures.
- [ ] Press *The rows after* twice, then *The rows before* — expect rows 101 to 200.
- [ ] Press *area (px²)* — expect the smallest first, its heading's arrow up; again — the largest first, the arrow down; *Rows 1 to 100 of 2,000* still.
- [ ] Press the first row's number — expect the view centred on its circle, the circle some 64 CSS pixels across and drawn in the accent colour, and the row marked.
- [ ] Zoom out (press 0), and click another circle — expect its row marked, on its page, scrolled to; *nuclei* chosen in the switch.
- [ ] Zoom in until the circles are wider than 64 CSS pixels, then press another row's number — expect the view centred on its circle at the same scale.
- [ ] Tab from the picture to the table — expect the switch, the headings, the scroll region and each row's number reached in order, each with a visible focus; Enter on a number shows its circle.
- [ ] Choose *summary* — expect its Markdown as the text it is, its lines kept.
- [ ] Choose *Measurements*, draw a box with the shapes' tools and save it — expect it measured in its table as before.
- [ ] Unchoose *outlines* — expect the switch gone, and the measurements shown.
- [ ] Switch the theme to dark, choose *outlines* and *nuclei*, and press a row's number — expect the table, its marked row and its focus as clear.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/results src/features/viewer` — expect all passed; `npx playwright test e2e/outlines.spec.ts` — expect 9 passed.
- [ ] **Broken on purpose:** in `web/src/features/results/useOutlines.ts`, match a row to the next outline: `all.findIndex((one) => one.label === label) + 1` — expect the units of choosing by a label to fail, and the spec *a row centres the view on its outline* to find the next outline chosen. Put it back.

## P4.10c: The volume in 3D

- **Prerequisites:** the server, the fixture extensions and the volume extension built, `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow -p ext-volume`, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept.
- [ ] Install the volume extension (`target/debug/libext_volume.so` with `extensions/rust/ext-volume/manifest.toml`, packed as `web/e2e/extension.ts` packs it) and the artifacts' fixture, then stop the server by its id and start it again on the same data root — expect both extensions loaded in its log.
- [ ] Make a project *Tonsil 3*, start streaming, move to (2000, 2000, 1002), and scan *A stack*, a z range from 982 to 1022 µm by 2. Save a recipe *colour*: `tetera.demosaic`, then `tetera.colour` with levels 0 to 4095 and the sRGB curve. Run `volume.make` on the stack with it, once in colour and once as absorbance — expect two volume artifacts, *volume* and *absorbance*.
- [ ] Open `http://127.0.0.1:8315/#/gallery`, *Tonsil 3*, then *A stack* — expect *In 3D* beside each volume, and VTK.js's chunk (`render-*.js`) not yet loaded.
- [ ] Choose *In 3D* beside *volume* — expect VTK.js's chunk loaded; its size, 5472 × 3648 × 21 voxels; the level that fits the stage; its voxel in µm; what is kept, of 256 MiB; its own colours, with no preset to choose; the tissue seen and the glass clear.
- [ ] Drag across it, then turn the wheel — expect it turned, then nearer.
- [ ] On the stage, press ←, →, Shift+↑, ↓, + and − — expect each to change it; then 0 — expect it as it opened. The same with the pane's buttons, then *From in front*.
- [ ] Move *Clear up to* to 0, then *Dense from* to 0 and *Clear up to* past it — expect each to change it, the last with the ramp turned over.
- [ ] Back to *A stack*, then *In 3D* beside *absorbance* — expect a preset to choose; *Hot* and *Cool to warm* each to change it, and *Grey* to bring it back.
- [ ] Back, and *In 3D* beside *volume* again — expect no brick asked for: it is kept.
- [ ] Make the window 800 × 600 — expect a coarser level read; back to 1440 × 900 — expect the finer one, from what is kept, and the ramp's ends as they were.
- [ ] Switch the theme to dark — expect it drawn again on the stage's dark background.
- [ ] Ask the server for six bricks of *volume* at once (`/api/v1/volume/{id}/brick?raw=true`) — expect all six, in three waves of two, each a little later than one asked for alone.
- [ ] Throughout, the page's console — expect no warnings and no errors.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/volume` — expect all passed; `npx playwright test e2e/volume.spec.ts` — expect 6 passed. `cargo test -p tetera-api volume` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/volume/cache.ts`, ignore the budget: `if (true) break` in `put`'s loop — expect the cache's units of eviction to fail. Put it back. In `crates/tetera-api/src/volume.rs`, make a brick without its turn — expect `bricks_past_the_limit_wait_their_turn` and `a_brick_given_up_while_it_waits_is_never_made` to fail. Put it back.

## P4.10c′: Slices, and a clipping box

- **Prerequisites:** as P4.10c's: the server, the fixture extensions and the volume extension built, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the volume extension and the artifacts' fixture, then stop it by its id and start it again on the same data root — expect both extensions loaded in its log.
- [ ] Make a project *Tonsil 4*, start streaming, move to (2000, 2000, 1002), and scan *A stack*, a z range from 982 to 1022 µm by 2. Save the recipe *colour* as P4.10c's entry does, and run `volume.make` on the stack with it, once in colour and once as absorbance — expect *volume* and *absorbance*.
- [ ] Open *A stack* in the Gallery, *In 3D* beside *volume*, then *Slices* — expect the stage hidden; three slices, from above top left, along x to its right with z across, along y below; *Sliced at* the finest level whose sides fit the view from above; the side views stretched deeper than the stack's 42 µm; each slice crossed at the volume's middle, its caption and *Across x*, *y* and *z* saying where; each slice's pixels the slice route's at its plane and level.
- [ ] Click a cell in the view from above — expect the other two slices read again through it, the crosshairs crossing there, the view from above's plane kept, and the sliders saying so; each slice still the route's.
- [ ] Tab to *Across z*, press End, then Home — expect the view from above at the last plane, then the first, its caption saying which.
- [ ] Choose *In 3D* — expect the volume as it was, fitted to its stage. Move *x to* to 50 % — expect half of it cut away; *z from* to 50 % — expect it cut again; both back — expect it whole, as it was.
- [ ] Move *x to* to 50 % again and make the window 800 × 600 — expect a coarser level read, still cut; *x to* back to 100 % — expect it whole. The window back to 1440 × 900.
- [ ] Back to *A stack*, *In 3D* beside *absorbance*, *Slices*, then *Hot* — expect the slices coloured as the volume is.
- [ ] Switch the theme to dark — expect the slices' captions and crosshairs readable on them.
- [ ] Open the same volume in a Chromium started with `--disable-webgl --disable-3d-apis` — expect the note that there is no WebGL2, no *Shown* to choose, no stage, the three slices, and no brick asked for.
- [ ] Throughout, the page's console — expect no warnings and no errors.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/volume` — expect all passed; `npx playwright test e2e/volume.spec.ts` — expect 9 passed.
- [ ] **Broken on purpose:** in `web/src/features/volume/SlicesView.vue`, read each slice at the next plane, `at: plane + 1` — expect the specs *shows its slices, each the route's…* and *shows its slices alone…* to fail, each slice not the route's. Put it back.

## P4.10c″: A depth map as a surface

- **Prerequisites:** the server, the artifacts' fixture and the depth extension built, `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-depth`; and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the depth extension, its manifest and its library from the debug build, and the artifacts' fixture; then stop it by its id and start it again on the same data root — expect both extensions loaded in its log.
- [ ] Make a project *Tonsil 5*, start streaming, move to (2000, 2000, 1002), and scan *A stack*, a z range from 982 to 1022 µm by 2. Save the recipe *colour* as P4.10c's entry does, and run `depth.map` on the stack with it — expect *depth*, *confidence* and *all in focus*.
- [ ] Open *A stack* in the Gallery — expect *In 3D* beside *depth* and *confidence*, not beside *all in focus*, which is in colour; *View it* beside all three.
- [ ] *In 3D* beside *depth* — expect the map read once, whole; the surface drawn tilted from above, x to the right and its first row at the back, filling most of the stage, its gaps left out where the tissue isn't; the facts: its size, a pixel's, its heights, its gaps, and *a point every 11 pixels*; *Heights exaggerated* so that the heights' middle 98 % are a quarter of its narrower side; below it, the map as an image in cool to warm, its gaps clear, the same shape as the surface.
- [ ] Move *Heights exaggerated* to 100, then to 1 — expect the surface taller, then flatter, staying where it is in the stage, without being read again.
- [ ] On the stage, the arrows, Shift with them, plus and minus, then 0 — expect it turned, turned further, zoomed, and shown from above again as at first; the pane's buttons the same.
- [ ] Choose *Grey* — expect the surface and the image in grey, the lowest black and the highest white.
- [ ] Switch the theme to dark — expect the stage's background to follow, the surface as it was.
- [ ] Make the window 800 × 600 — expect the surface fitted to the smaller stage, and no brick read again. The window back to 1440 × 900.
- [ ] Back to *A stack*, *In 3D* beside *confidence* — expect its values, from 0 to 1, drawn as heights in µm, as the notes say.
- [ ] Open *depth* in a Chromium started with `--disable-webgl --disable-3d-apis` — expect the note that there is no WebGL2, no stage, and the map's image alone, filling the view.
- [ ] Throughout, the page's console — expect no warnings and no errors.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/volume` — expect all passed; `npx playwright test e2e/surface.spec.ts` — expect 7 passed.
- [ ] **Broken on purpose:** in `web/src/features/volume/surface.ts`, keep a square unless all four of its corners are gaps, `&&` for `||` — expect the mesh's units *leaves out each square…*, *takes neither infinity…* and *takes every n-th pixel…*, and the page's *reads the map whole…* and *says its size…*, to fail. Put it back.

## P4.10c‴: A depth map's profile

- **Prerequisites:** as P4.10c″'s: the server, the artifacts' fixture and the depth extension built, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the depth extension and the artifacts' fixture; then stop it by its id and start it again on the same data root — expect both extensions loaded in its log.
- [ ] Make a project *Tonsil 6*, start streaming, move to (2000, 2000, 1002), and scan *A stack*, a z range from 982 to 1022 µm by 2. Save the recipe *colour* as P4.10c's entry does, and run `depth.map` on the stack with it — expect *depth*, *confidence* and *all in focus*.
- [ ] Open *A stack* in the Gallery, *In 3D* beside *depth* — expect, below the surface, the map with a line across its middle row, and beside it *Its profile*: the distance along the line in µm against the heights, its gaps unjoined, round numbers along both axes; under it the ends' heights and their rise. Open *Its … samples* — expect a row a pixel of the line, each height the map's own at its pixel, as the volume routes give it.
- [ ] Drag across the map, from the tissue's upper left to its middle — expect the line drawn as the pointer moves, and the profile of the line drawn, its samples a pixel a step along the line's longer side.
- [ ] Tab to the map, press the up arrow, then Shift with the down arrow — expect the line a pixel up, then ten down; at the map's edge, kept on it.
- [ ] Tab to the chart, press Home, then the right arrow a few times, Shift with it, and End — expect the sample chosen read out, its distance, its pixel and its height, or *a gap*; a dashed line at it on the chart, and a dot at its pixel on the map. Move the pointer over the chart — expect the sample under it chosen.
- [ ] Switch the theme to dark — expect the line, its dot and the chart readable.
- [ ] Back to *A stack*, *In 3D* beside *confidence* — expect its profile from 0 to 1, with no gaps, round numbers up it a fifth apart.
- [ ] In the address bar, change *confidence*'s id for *depth*'s — expect *depth* drawn in view, as it was first, its facts, its line across its middle and its profile.
- [ ] Open *depth* in a Chromium started with `--disable-webgl --disable-3d-apis` — expect the note, no stage, and the map and its profile, a line drawn on it by the pointer as before.
- [ ] Throughout, the page's console — expect no warnings and no errors.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] In `web/`, `npx vitest run src/features/volume src/ui/ticks.test.ts src/features/focus` — expect all passed; `npx playwright test e2e/surface.spec.ts e2e/focus.spec.ts` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/volume/profile.ts`, take each sample a row below its line, `Math.min(Math.round(y0 + share * dy) + 1, h - 1)` — expect 5 of the profile's units and 2 of the page's to fail, and the specs *is the map's own heights along its line…*, *has its line moved by the arrows…* and *shows its image alone…*. Put it back.

## P4.10d: A report's page, and Markdown

- **Prerequisites:** as P4.10b′'s: the server and the fixture extensions built, `cargo build -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow`, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the artifacts' fixture extension, then stop the server by its id and start it again on the same data root.
- [ ] Make a project *Kidney*, capture *cortex* into it, and run P4.10b′'s recipe on it, its report *summary*'s Markdown holding each part of the subset: a heading of each level from 1 to 3 and a 6 with closing `#`s; `**strong**`, `*emphasis*` and `__strong__`; a `<script>` and a `[link](https://…)` in a paragraph; a numbered list, an item of two lines; a list with a `snake_case_name` and `2 * 3`; a table of 120 rows, its first column aligned left and the rest right.
- [ ] `curl -i http://127.0.0.1:8315/api/v1/reports/<summary's id>` — expect 200, `text/html; charset=utf-8`, `Content-Security-Policy: sandbox allow-same-origin allow-modals; default-src 'none'; img-src data:; style-src 'unsafe-inline'`, `X-Content-Type-Options: nosniff`, no `Content-Disposition`; a page titled *summary*, with no `<script` and no `href=` or `src=` in it.
- [ ] The same for the table *nuclei*'s id, and for `no-such-id` — expect 404, saying it is a table, not a report, and that there is no such artifact. The summary's file from the dataset's files — expect `report.md`, an attachment, as before.
- [ ] Open the result's frame in the viewer, choose *outlines* and then *summary* — expect a frame titled *summary*, sandboxed, showing the heading *Nuclei in cortex*, the strong and emphasised words, the `<script>` and the link as their text, no dialog; the lists, the numbered one's second item one line; the snake_case name and `2 * 3` as written; the table, its numbers to the right, 120 rows; *The end* without its `#`s.
- [ ] Tab from the switch — expect the frame focused, and Page Down scrolling it.
- [ ] Print the report's page on its own (Chromium's PDF of the route) — expect A4 pages, the table's head on each, no row broken across two.
- [ ] Switch the theme to dark — expect the report's page light, as paper, in the dark app, its border the theme's.
- [ ] Throughout, the page's console, and what it fetched — expect no warnings, no errors, and nothing from anywhere but the server.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] `cargo test -p tetera-report -p tetera-store`, `cargo test -p tetera-api --lib reports` — expect all passed. In `web/`, `npx vitest run src/features/results` — expect all passed; `npx playwright test e2e/outlines.spec.ts e2e/fixtures.spec.ts` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-report/src/markdown.rs`, a paragraph's text not escaped, `writeln!(out, "<p>{}</p>", paragraph.join(" "))` — expect 6 of the crate's tests to fail, among them *text is escaped and links, pictures and code stay as written* and *a page of every block holds no address outside itself*, and the route's two that read a page made. Put it back.

## P4.10d′: Pictures and charts in a report

- **Prerequisites:** as P4.10d's: the server and the fixture extensions built, and the app, `npm run build` in `web/`. A report is made by the server's ignored test, as no route makes one until P4.10d″.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the artifacts' fixture extension, then stop the server by its id and start it again on the same data root.
- [ ] Make a project *Kidney*, capture *cortex* into it, and run P4.10b′'s recipe on it, its outlines 2,000 — expect a result, 5472 × 3648, with *nuclei*, *outlines* and *summary*.
- [ ] Save four shapes of the user's on the result's frame (`workspace.save_annotations`): a box *Tissue*, a polygon *A gland*, a line *Across* and a point *Here*; measure them (`workspace.measure`) and keep what it says. Stop the server by its id.
- [ ] `TETERA_REPORT_ROOT=<the data root> TETERA_REPORT_DATASET=<the result's id> TETERA_REPORT_PAGE=<a file> cargo test -p tetera-api --lib reports::figures::tests::a_real_ -- --ignored --nocapture` — expect the page written and kept, nothing outside it, showing *nuclei*, *outlines* and the user's shapes.
- [ ] Start the server again on the same data root, and open `/api/v1/reports/<the kept report's id>` in Chromium — expect the route's policy, and:
  - the frame, 1,368 × 912, with white at 4,095, and its region at (2000, 1200), 1,200 × 800, with γ 2.2, each with its caption;
  - the outlines over their frame, 2,000 in yellow on a dark halo, no labels;
  - the histogram of *area (px²)*, its counts in whole numbers, and its series, a line, round numbers along both axes;
  - the shapes' measurements, a row each, as `workspace.measure` said them;
  - the table's first 1,000 rows of 2,000.
- [ ] Print it (Chromium's PDF) — expect A4 pages, no picture or chart broken across two.
- [ ] Throughout, the page's console, and what it fetched — expect no warnings, no errors, and nothing but the page.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings and no errors.
- [ ] `cargo test -p tetera-report -p tetera-store`, `cargo test -p tetera-api --lib reports` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-report/src/figure.rs`, leave a picture as an address, `src="picture.jpg"`, not a `data:` one — expect the crate's two picture tests to fail, and the server's *a report of every figure holds its pictures…*. Put it back.

## P4.10d″: Templates, and the job

- **Prerequisites:** as P4.10d′'s: the server and the fixture extensions built, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 with `configs/tetera.toml`, its port, data root, fresh, and `dry_run = true` changed, serving `web/dist`, its process's id kept. Install the artifacts' fixture extension, then stop the server by its id and start it again on the same data root.
- [ ] Make a project *Kidney*, capture *cortex* into it, and run P4.10b′'s recipe on it, its outlines 500 — expect a result with *nuclei*, *outlines* and *summary*. Save two shapes of the user's on the result's frame, a box *Tissue* and a line *Across*.
- [ ] `GET /reports/templates` — expect *A dataset's summary* and *Recognition's summary*, both stock.
- [ ] `reports.make` of *Recognition's summary* on the result, then on the capture, and of *A dataset's summary* on the result — expect each a job named *report …* that succeeds, its result an artifact, and `/api/v1/reports/<id>` 200 `text/html` under P4.10d's policy:
  - on the result: titled *What was found in* the result's name; *Of project Kidney, made on* today; the extension's summary, its headings under the title; the outlines over frame 1; the histogram of *area (px²)*; the table *nuclei*;
  - on the capture: four lines saying no artifact is named *summary*, *outlines* or *nuclei*, the last twice;
  - *A dataset's summary*: the frame, and the two shapes measured.
- [ ] `reports.save_template` a template *Mine*: a heading *In {project}, {frames} frame*, a region of frame 0 with `white` 4,095, and a series of *nuclei*'s area; make it on the result — expect its title filled, the region 800 × 600 and the chart. Save it under *Recognition's summary*, with `{name` in its title, and with a heading of level 7 — expect each refused, saying why. Delete *A dataset's summary* — expect it refused; delete *Mine* — expect the two stock ones left.
- [ ] `reports.make` and `jobs.cancel` at once — expect the job cancelled, and the result's artifacts as many as before.
- [ ] Open each report in Chromium, and print *Recognition's summary* — expect it as on the screen; the page's console quiet, nothing fetched but the page.
- [ ] Stop the server by its id — expect 8315 free, and in its log no warnings, and no errors but the four refusals asked for.
- [ ] `cargo test -p tetera-store --lib`, `cargo test -p tetera-api --lib reports` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/reports/thing.rs`'s `make`, begin the report, an empty page, before its blocks and finish it whatever happens — expect *a report stopped at any block keeps nothing* and *a report cancelled or that fails keeps nothing…* to fail. Put it back.

## P4.10d‴: Templates edited

- **Prerequisites:** as P4.10d″'s: the server and the artifacts' fixture extension built, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 as P4.10d″'s, its data root fresh, serving `web/dist`, its process's id kept; the fixture installed; a project *Kidney*, a capture *cortex*, and P4.10b′'s recipe run on it — expect a result with *nuclei*, *outlines* and *summary*.
- [ ] In Chromium, the Workspace, then *Reports* — expect `#/reports`, the rail marking the Workspace, Tetera's two templates with what each makes, and none of the user's.
- [ ] Open *Recognition's summary* — expect its address, its five blocks, the text's Markdown in lines, Save disabled saying it is one of Tetera's own, and no Delete.
- [ ] Save it as *Mine* — expect its address `#/reports/Mine`, and *Mine* in the library with when it changed.
- [ ] Change its title to *In {project}: {name}, {frames} frame*; add a heading, its level 2, its hint *from 2 to 6*, its text *What was found*, and move it to the top by Alt+↑; add a frame, a region of 800 × 600 at (2,000, 1,200) and white at 4,095; remove the table; give the chart 400 bins and save, then 24 — expect the focus with the heading as it moves, the blocks heading, text, report, annotations, chart, frame, and 400 refused by the server, saying 1 to 100.
- [ ] Undo by its button, redo by Ctrl+Shift+Z; in the heading's text, type and press Ctrl+Z — expect the bins 400 again, then 24, and in the text the browser's own undo, the blocks untouched.
- [ ] Save — expect `reports.get_template` of *Mine* as the page shows it, and after a reload the same.
- [ ] `reports.make` of *Mine* on the result — expect the job to succeed, its result a report.
- [ ] Give the title `{name` and save — expect the server's refusal in its words. Open *A dataset's summary* — expect to be asked; cancel — expect *Mine* still open, changed. Leave the page — expect the page to ask the browser.
- [ ] In a new page, open *Mine*, delete it — expect to be asked, then `#/reports`, and the two stock templates left.
- [ ] Stop the server by its id — expect 8315 free, the page's console quiet, nothing fetched but the server's, and in the log no warnings, and no errors but the two refusals asked for.
- [ ] `npx vitest run src/features/reports src/ui` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/reports/editor.ts`, make `unsaved` always false — expect the editor's and the page's units of saving and of leaving with changes, and four of `e2e/reports.spec.ts`'s five, to fail. Put it back.

## P4.10d⁗: Reports made, seen and printed

- **Prerequisites:** as P4.10d‴'s: the server and the artifacts' fixture extension built, and the app, `npm run build` in `web/`.
- [ ] A server on 8315 as P4.10d‴'s, its data root fresh, serving `web/dist`, its process's id kept; the fixture installed; a project *Kidney*, a capture *cortex*, and P4.10b′'s recipe run on it — expect a result *nuclei: image* with *nuclei*, *outlines* and *summary*.
- [ ] In Chromium, `#/reports`, and *Recognition's summary*'s ▷ — expect *Make Recognition's summary on…*, *Kidney*'s capture and its result offered, each with its frames and when it was made, the result said to be one, and *Make* disabled.
- [ ] Choose both, and *Make 2* — expect the dialog closed, and under *Reports made*, the newest first, each followed until *Made*, with *See the report*.
- [ ] *A dataset's summary* on the capture, cancelled at once by its ■ — expect *Cancelled: nothing was kept*.
- [ ] *See the report* of the result's — expect `#/report/<result>/<report>`, the rail marking the Workspace, *What was found in nuclei: image* over the report's page in its frame, sandboxed `allow-same-origin allow-modals`, its two figures and two tables.
- [ ] *Print* — expect the browser's print dialog, the report's page, A4, its picture and its caption on one page; save it as PDF and look at it.
- [ ] *Download its HTML* — expect `report.html`, which opens alone as the same page.
- [ ] The result's details in the Gallery — expect *See the report* by each report kept as a page, leading to the same address.
- [ ] `#/report/<result>/nothing-here` — expect *The report couldn't be read: the dataset has no such report*, and no frame.
- [ ] Open *Recognition's summary* in the editor, save it as *Mine*, and change its title — expect *Make on…* disabled, saying to save it first; save — expect it enabled; make *Mine* of the result — expect it made. *New template* — expect it disabled, saying to save it.
- [ ] Stop the server by its id — expect 8315 free, the page's console quiet, nothing fetched but the server's, and in the log no warnings or errors.
- [ ] `npx vitest run src/features/reports src/features/gallery` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-report/src/page.rs`, leave `figure, img, svg` out of the print stylesheet's `break-inside: avoid`, and build the server — expect `e2e/reports-made.spec.ts`'s PDF spec to fail, the first figure's picture on page one and its caption on page two. Put it back.

## P4.11a: Settings: the server's part, and the system

- **Prerequisites:** the server and the artifacts' fixture extension built, `cargo build -p tetera-server -p ext-fixture-artifacts`; the app built, `npm run build` in `web/`.
- [ ] A server on 8315, its data root fresh, serving `web/dist`, its log filter `info`, power as dry runs, its process's id kept.
- [ ] In Chromium, `#/settings` — expect *Settings*, its sections listed beside it, *System* current, no *A restart is needed*, and the log filter's field empty, *In force now: info. The configuration's: info.*
- [ ] Type `debug` in *Log filter*, and Enter — expect *In force now: debug*, and `GET /logs/filter` `debug`. *Reset* — expect the field empty, *In force now: info*, and `/logs/filter` `info`.
- [ ] Type a folder in *Scratch folder*, and *Apply* — expect *A restart is needed*, *The scratch root moves to <folder> at the next start: it is <the scratch in use> now.*, the field's hint saying the change is taken at the next start, and *Data folder* still empty.
- [ ] Install the fixture extension — expect within 5 s a second reason, *org.example.artifacts 0.1.0 is installed: it loads at the next start.*
- [ ] *Restart Tetera…* — expect *Restart Tetera?*, *A dry run: the server only logs what it would run.*, and `systemctl restart --no-block tetera.service`; *Restart* — expect *A dry run: nothing restarted.* as a notice, and the server's log saying nothing was run.
- [ ] Fit 10×, set the light to 40 % and 4,200 K and the camera to 12.5 ms and gain 2; stop the server by its id and start it again in the same folder — expect 10× fitted, the light and the camera as set, the scratch root the folder kept, and nothing waiting for a restart.
- [ ] *Reset* the scratch folder — expect *The scratch root goes back to the configuration's at the next start*; start the server again — expect the configuration's scratch root, and nothing waiting.
- [ ] Set the log filter to `debug` and start the server again — expect `debug` in force, the configuration's `info`; *Reset* — expect `info` in force.
- [ ] Stop the server by its id — expect 8315 free, the page's console quiet, and in the log no warnings or errors.
- [ ] `cargo test -p tetera-api --lib -- settings:: kept::` and `npx vitest run src/features/settings src/api/power.test.ts` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/settings.rs`, make `set_roots` set both roots, the one not given to none, as it did before — expect `settings::tests`' two root tests to fail, the root not given cleared. Put it back.

## P4.11a′: Settings: the display, the camera and the stage

- **Prerequisites:** the server built, `cargo build -p tetera-server`; the app built, `npm run build` in `web/`.
- [ ] A server on 8316, its data root fresh, serving `web/dist`, power as dry runs, its process's id kept.
- [ ] In Chromium, `#/settings/display` — expect *Settings*, its sections *System*, *Display*, *Camera* and *Stage*, *Display* current, and *Reset* disabled, the look the app's own. Choose *Dark* and *Harbor blue* — expect them drawn at once, and *Reset* enabled; reload — expect them kept.
- [ ] Open `#/dev/gallery` — expect no chooser, the gallery drawn in the look chosen, and a link, *The look is chosen in Settings, under Display.*, back to the section. *Reset* there — expect the computer's theme and *Magenta*, *Reset* disabled, and the same after a reload.
- [ ] Start the camera streaming, and open *Camera* — expect the white balance to three places, as `GET /camera/white_balance` has it, and the live view's defaults, quality 80 and 60 frames a second.
- [ ] Set *Blue* to 1.2, *JPEG quality* to 40 and *Most frames a second* to 5, each by Enter — expect each in `/camera/white_balance` and `/preview/defaults` at once, the rest of each as it was. Type 0 in *JPEG quality* — expect *At least 1* at the field, and nothing sent.
- [ ] In a second tab, `#/control` — expect the live view's line to say *quality 40*.
- [ ] Set the light to 5,500 K, and *Reset* the white balance — expect a balance for the cooler light, with less blue than the start's, shown and in `/camera/white_balance`. *Reset* the defaults — expect 80 and 60, and the live view's line *quality 80*.
- [ ] Open *Stage* — expect the speed, 5000, and its hint. Set 12000 — expect it in `/stage/speed` and in the Control tab's pane. Start a dark calibration of 400 frames and set 9000 while it runs — expect it taken, the job still running; cancel the job. *Reset* — expect 5000.
- [ ] `PUT /preview/defaults` with a quality of 0, or a rate of 0, and `PUT /camera/white_balance` with a gain of 0 — expect each a 422 naming the field, nothing changed, and the live view still drawing.
- [ ] Set the speed to 7000; stop the server by its id and start it again in the same folder — expect the balance, the defaults and the speed as set, in the API and in the sections.
- [ ] Stop the server by its id — expect 8316 free, the page's console quiet, and in the log no warnings or errors.
- [ ] `cargo test -p tetera-api --lib -- the_white_balance_is_balanced defaults_and_a_balance` and `npx vitest run src/features/settings src/features/theme src/features/dev` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/settings/StageSection.vue`, make the reset read the speed instead of posting `/stage/speed/reset` — expect the Stage section's two tests of its reset to fail, the speed left. Put it back.

## P4.11b: Calibration's wizard

- **Prerequisites:** the server built, `cargo build -p tetera-server`; the app built, `npm run build` in `web/`.
- [ ] A server on 8317, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] In Chromium, `#/settings/calibration` — expect *Calibration* among the sections, *For the 20x objective.*, the steps *Dark*, *Flat field*, *Pixel size* and *Colour*, each *Not done*, *Dark* the place and shown, with the app's words for it, not the server's, and *No version yet for this objective.*
- [ ] Set the live view's exposure to 8 ms (`PUT /camera/exposure`), so the blank field is under 90 % of full scale, and *Run* — expect the dark's progress and what it is doing, then *Done*, and the place on to *Flat field*.
- [ ] Take the sample off (`simulation.unload`), and *Run* the flat field — expect *Done*, and the place on to *Pixel size*.
- [ ] *Run* the pixel size over the bare glass — expect *Failed*, the job's reason, and *Retry*. Put a sample on (`simulation.load`, seed 7), and *Retry* — expect *Done*, and what it found, a pixel within 0.5 % of `simulation.truths`' for 20x.
- [ ] *Run* the colour — expect the colour chart on the stage while it runs (`simulation.target`), and off once it ends; *Done*, the white balance and the colours' ΔE said, and *Every step is done for this objective.*
- [ ] Choose *Dark*, *Run again*, and reload while it runs — expect the wizard at the dark, its progress shown, and *Done* after.
- [ ] *Run again* and *Cancel* — expect *Cancelled*, *It was cancelled.*, and *Retry*, which runs it to *Done*.
- [ ] Choose an older version and *Use this version* — expect it in use, its parts said, and the steps it lacks *Not done*; the newest again — expect every step *Done*.
- [ ] Fit 10x (`PUT /objective/fitted`) — expect *For the 10x objective.*, every step *Not done*, and no version; fit 20x again — expect its steps as they were.
- [ ] Stop the server by its id — expect 8317 free, the page's console quiet, and in the log no warnings or errors.
- [ ] `npx vitest run src/features/calibration src/features/settings` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/calibration/CalibrationWizard.vue`, keep the place in the page, the dark at first and then the step last run, instead of reading it from the server's steps and jobs — expect `e2e/calibration.spec.ts`' reload test to fail at its first check after the reload, the place the dark. Put it back.

## P4.11b′: The simulator

- **Prerequisites:** the server built, `cargo build -p tetera-server`; the app built, `npm run build` in `web/`.
- [ ] A server on 8318, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] In Chromium, `#/settings/simulator` — expect *Simulator* last among the sections; *On the stage: seed 7, a section 4 µm thick.*, the form 7 and 4; *The stage* and *The camera* each *OK*, with the status' reasons.
- [ ] Capture a frame (`capture.capture`, single) into a project; *Unload* — expect *No slide on the stage.*, `simulation.sample` null, *Unload* disabled, and a frame captured now an even field, its thumbnail a fraction of the tissue's bytes.
- [ ] Seed 11, thickness 3.5, *Folded in places*, *Load* — expect *On the stage: seed 11, a section 3.5 µm thick, folded in places.*, the same in the API, and a frame captured tissue again.
- [ ] Thickness 6 — expect *At most 5* at its field, and nothing sent.
- [ ] *Target* the colour chart, x 2500, y 1500, *Load the target* — expect *On the stage: the colour chart, in the sample's place, centred at 2500, 1500 µm.*, and `simulation.sample` null. The micrometer, x and y empty — expect it centred where the stage is.
- [ ] Open `#/control` in a second tab; *Inject: The stage in alarm* — expect *Injected: The stage in alarm.*, *The stage* at *Fault*, *in alarm: home it to clear it*, the stage panel's alarm in the stage's words with *Home*, and the status indicator at Fault. *Home* there — expect the alarm gone, and *The stage* *OK*.
- [ ] *Inject: The stage at a limit* — expect the same, *a hard limit stopped the stage*; home it.
- [ ] *Inject: The stage stalls*, then *Move to* x 3000 in Control — expect *Moving*, the stage short of 3000, then *In alarm*, *the stage stalled*, in Control and in the section; home it.
- [ ] Start the camera streaming (`camera.start_streaming`); *Inject: The camera stalls* — expect *The camera* at *Fault*, *streaming, but no frame for 2.0 s*, and the status indicator at Fault. *Clear* — expect *The camera's stall is cleared.*, and *The camera* no longer at Fault. Stop the streaming.
- [ ] Reload — expect the sample as it is on the stage, and the form from it.
- [ ] Stop the server by its id — expect 8318 free, the page's console quiet but for headless Chromium's notices of a GPU stall from the live view's WebGL, and in the log no errors but the actions refused while the stage was in alarm.
- [ ] `npx vitest run src/features/simulator src/features/settings` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/simulator/SimulatorSection.vue`, read the camera's line from the stage's part of the status — expect `e2e/simulator.spec.ts`' camera stall test to fail at *The camera*'s level, *ok* where *fault* is expected. Put it back.

## P4.11b″: Extensions, and a package uploaded

- **Prerequisites:** the server and the fixture built, `cargo build -p tetera-server -p ext-fixture-artifacts`; the app built, `npm run build` in `web/`; the fixture's package written to a file, as `web/e2e/extension.ts`' `fixturePackage()` makes it; power as dry runs.
- [ ] A server on 8318, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] In Chromium, `#/settings/extensions` — expect *Extensions* between *Calibration* and *Simulator*, *No extension is installed.*, and the chooser taking `.tetx`.
- [ ] *Choose a package…*, the fixture's — expect *Artifacts 0.1.0 is installed, for the next start.*; its row *Example · MIT · Rust*, its nodes and workflows, *Waits for a restart*, this start *Installed since this start*, the next *Loads it*; and the restart above, *org.example.artifacts 0.1.0 is installed: it loads at the next start.*
- [ ] The same package again — expect *… is installed already: nothing changed.*
- [ ] A file of 400 MB — expect *Sending …*, its bytes told, *Choose a package…* disabled. *Cancel* — expect the progress gone, nothing said, and nothing installed.
- [ ] A file that isn't a zip — expect *Not installed:* and the server's words.
- [ ] *Restart Tetera…* — expect the dialog to say it is a dry run, and what it would run. Cancel it.
- [ ] Stop the server by its id, and start it again on the same data root — expect the page to find it, this start *Loaded*, nothing waiting, and no restart above.
- [ ] *Disable Artifacts* — expect the next start *Disabled*, *Waits for a restart*, and the restart above saying so. *Enable Artifacts* — expect nothing waiting.
- [ ] *Remove Artifacts* — expect the next start *Removes it*, its name kept, *Keep* alone. *Keep Artifacts* — expect it as it was.
- [ ] Remove it again, and start the server again — expect *No extension is installed.*
- [ ] Stop the server by its id — expect 8318 free; the page's console quiet but for the refused package's 422 and the sockets while the server was away; and the log without errors.
- [ ] `npx vitest run src/features/extensions src/api/uploads.test.ts` in `web/` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/api/uploads.ts`, send `install()`'s package to the uploads' route — expect `e2e/extensions.spec.ts`' upload test to fail at *Artifacts 0.1.0 is installed, for the next start.* Put it back.

## P4.11c: The log, read and followed

- **Prerequisites:** the server built, `cargo build -p tetera-server`; the app built, `npm run build` in `web/`; the server's configuration with `[log] file = { dir = "logs", name = "tetera.log" }`; power as dry runs.
- [ ] A server on 8318, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] In Chromium, `#/logging` — expect the filters *Level*, *Target* and *Text*; the counts by level; the ring's records, oldest first, each with its time, level, target and message, the newest at the bottom; and *Log files* with `tetera.log`, its size and when it was written.
- [ ] The settings written, `POST /settings/set_log_filter {"filter": null}` — expect *the settings changed* at the tail within a second, in view, and *Info* counted one more.
- [ ] Forty more, at once — expect each listed, the list at its end, and *Info* forty more; any *Could not pass a notification…* warning teta-wot logs listed too.
- [ ] Scrolled to the top — expect the list to stay there, and *No new record* with *Follow*. Three more written — expect *3 new records* (or more, with the warnings), the list where it was. *Follow* — expect the end in view, and the count gone.
- [ ] A record clicked — expect it marked, and its time, level, target, message and fields beside the list. *Close* — expect them gone.
- [ ] *Target* `tetera_api` — expect only `tetera_api` and its modules, a moment after the last key. *Text* `SETTINGS changed` — expect only those records. Another written — expect it at the tail. *Level* *Warning* — expect *No record is listed: none the filters ask for.* *Every level* — expect them back.
- [ ] `tetera.log` clicked — expect a download, its lines JSON.
- [ ] Opened without a log file in the configuration — expect *The server keeps no files: the configuration's [log] file isn't set.*
- [ ] Stop the server by its id — expect 8318 free; the page's console quiet but for the sockets while the server was away; and the log without errors.
- [ ] `npx vitest run src/features/logging src/ui/VirtualList.test.ts` in `web/`, and `cargo test -p tetera-api --lib logs` — expect all passed.
- [ ] **Broken on purpose:** in `web/src/features/logging/LoggingTab.vue`, take out `if (gap) void fill()` — expect `LoggingTab.test.ts`' three gap tests to fail. Put it back.

## P4.11c′: About

- **Prerequisites:** the server built, `cargo build -p tetera-server`, from a clone with its history; the app built, `npm run build` in `web/`; power as dry runs.
- [ ] A server on 8318, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] `GET /system/build` — expect the commit, `git rev-parse HEAD`'s; its date, `git log -1 --format=%cI`'s; and the repository, `https://github.com/lucaswewa/Tetera`. `GET /system/uptime` twice, a few seconds apart — expect whole seconds, counting.
- [ ] In Chromium, `#/about` — expect *Tetera* with the version, *Built from* the commit's first seven, linked to its page, and when it was committed, and *Running for*, counting each second; *The user's guide*, linked to `docs/user-guide` in the repository at that commit.
- [ ] Expect *Platform* with the distribution, the kernel and WSL's version; *Compute* with the GPU, its memory and CUDA's versions, or *On the CPU* and why; the camera's sensor; *Memory and disks* with the memory available, and the data and scratch roots, each free of its size, with its path.
- [ ] *Licences* — expect *The server's crates*, two hundred or more, counted by licence, none *None given*; *Each of the …* opened — expect each with its version and licence, `teta-wot` MIT, and none of Tetera's own. Expect *The app's packages*, as many as `web/dist/.packages.json` lists, `vue` MIT among them.
- [ ] *Third-party notices* opened — expect `THIRD_PARTY_NOTICES.md`, libjpeg-turbo's notice.
- [ ] `web/dist/.packages.json` renamed, the tab opened again — expect *They aren't listed: the app's .packages.json can't be read: …*, and the crates still. Named back — expect the packages back.
- [ ] Stop the server by its id — expect 8318 free; the page's console quiet but for the sockets while the server was away; and the log without errors.
- [ ] `npx vitest run src/features/about src/api/about.test.ts vite` in `web/`, and `cargo test -p tetera-api --lib about` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/about.rs`, read the app's `.packages.json` from beside its folder, `web.path().parent().unwrap_or(web.path()).join(PACKAGES)` — expect `the_licences_are_the_builds_crates_and_notices_and_the_apps_packages_as_now` to fail, listing the decoy `elsewhere`. Put it back.

## P4.11d: Power

- **Prerequisites:** the server built, `cargo build -p tetera-server`; the app built, `npm run build` in `web/`; power as dry runs.
- [ ] A server on 8318, its data root fresh, serving `web/dist`, its process's id kept.
- [ ] In Chromium, `#/power` — expect *Power*, *The server makes every action a dry run…*, and four actions, each with what it does and the commands it runs: *Restart the service*, `systemctl restart --no-block tetera.service`; *Restart WSL*, `schtasks.exe /Run /TN 'Tetera restart WSL'`; *Reboot the PC*, `shutdown.exe /r /t 5 …`; *Shut the PC down*, `shutdown.exe /s /t 5 …`.
- [ ] *Restart the service…* — expect *Restart Tetera's service?*, *A dry run…*, its command, and *Confirm within 30 seconds.*, counting down each second. *Restart the service* — expect the dialog closed, *Done as a dry run…* under the action, the sidebar still *Online*, and the command in the server's log, not run.
- [ ] *Reboot the PC…*, and wait 30 s — expect *The time to confirm is up: cancel, and ask again.*, and *Reboot* disabled. *Cancel*.
- [ ] Start a scan of 31 planes, a project made first (`/datasets/create_project`, then `/scan/scan` with a z range from 100 to 400 by 10). *Reboot the PC…* — expect no dialog, and under the action *busy: reboot is refused while a hardware job is queued or running: scan (running, job …)*, with *Force it*. *Force it* — expect the dialog, *Forced: a hardware job queued or running is cut short.*; *Reboot* — expect *Done as a dry run…*, and the server's log warning that the reboot was forced past the scan. Cancel the scan.
- [ ] *Restart the service…*, then the scan started again, then *Restart the service* — expect the confirmation refused, naming the scan, with *Force it*. Cancel the scan.
- [ ] Stop the server by its id. Start it again in the same folder, its power acting, `dry_run = false`, on the user's unit `tetera-manual.service`, with a stand-in `systemctl` first on its `PATH` that records its call and says it ran. *Restart the service…* — expect no dry run in the dialog, and `systemctl --user restart --no-block tetera-manual.service`; confirm — expect *Confirmed: the server restarts, and the app comes back by itself.*, the stand-in's words, and its call recorded.
- [ ] Stop the server by its id — expect the sidebar *Restarting* at once, and *Tetera is restarting…* in the tab's place 2 s after. Start it again on the same port — expect *Online*, and the Power tab back by itself, its outcome kept. Stop it again — expect *Lost*, and *The server isn't answering*, the restart having come back.
- [ ] Stop the server by its id — expect 8318 free; the page's console quiet but for the sockets while the server was away; and the log without errors but the two refusals, which teta-wot logs as an action's error, and two warnings for the forced reboot, at its request and at its confirmation.
- [ ] `npx vitest run src/features/power src/api/connection.test.ts src/features/shell` in `web/`, and `cargo test -p tetera-api --lib power::` — expect all passed.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/power.rs`, take `guard(action, force, hardware)?;` out of `request_during` — expect `a_hardware_job_refuses_an_action_naming_it_unless_it_is_forced` and `the_power_thing_refuses_while_a_hardware_job_runs_naming_it_unless_forced` to fail. Put it back.

## Checkpoint G: Settings, Logging, About and Power

The owner runs this. The agent ran it once at P4.11d, from a script driving Chromium, under the owner's standing approval.

- **Prerequisites:** `main` after P4.11d; port 8310 free; a browser on Windows. `cargo xtask app` runs `configs/tetera.toml`, whose power acts: tick *As a dry run* on the Power tab before asking for anything there, or a reboot confirmed is a real one. The tick lasts while the tab is open: tick it again each time you come back, and confirm nothing whose dialog doesn't say *A dry run*.
- [ ] `cargo xtask app` — expect *tetera-server: listening on http://127.0.0.1:8310*. Open `http://localhost:8310/#/settings` on Windows — expect *Settings*, its sections listed beside it, *System* current.
- [ ] **Settings, the system:** type `debug` in *Log filter*, and Enter — expect *In force now: debug*. *Reset* — expect *In force now: info*.
- [ ] **Settings, the display:** *Display*, *Dark* and *Harbor blue* — expect them drawn at once, and kept after a reload. *Reset* — expect the computer's theme and *Magenta*.
- [ ] **Settings, the camera and the stage:** *Camera*, *JPEG quality* 40 by Enter — expect the live view's line on `#/control` to say *quality 40*; *Reset* the defaults. *Stage*, speed 12000 — expect it in the Control tab's pane; *Reset*.
- [ ] **Calibration:** *Calibration* — expect the four steps for the objective fitted; *Run* the dark — expect its progress, then *Done*.
- [ ] **The simulator:** *Simulator*, *Inject: The stage in alarm* — expect *The stage* at *Fault*, and the stage panel's alarm on `#/control` with *Home*; *Home* — expect it cleared.
- [ ] **Extensions:** *Extensions* — expect those installed, or *No extension is installed.*, and *Choose a package…*.
- [ ] **Logging:** `#/logging` — expect the ring's records, the newest at the bottom, and the counts by level. Change the log filter in Settings, and come back — expect *the settings changed* at the tail. *Level* *Warning* — expect only warnings and errors; *Every level*. Click a record — expect its fields beside the list.
- [ ] **About:** `#/about` — expect the version, *Built from* the commit linked to its page, *Running for* counting each second, and *The user's guide*; the platform, the compute, the sensor, the memory and the disks; *Licences*, the server's crates and the app's packages counted by licence, and the third-party notices.
- [ ] **Power:** `#/power` — tick *As a dry run*. *Restart the service…* — expect *A dry run…*, the command, and *Confirm within 30 seconds.* counting down; confirm — expect *Done as a dry run…*.
- [ ] **Power, a job running:** start a scan of a z range on the Scan tab, some thirty planes. *Reboot the PC…*, the dry run still ticked — expect it refused, naming the scan, with *Force it*; *Force it*, then *Reboot* — expect *Done as a dry run…*. Cancel the scan.
- [ ] **Power, the time up:** *Shut the PC down…*, and wait 30 s — expect *The time to confirm is up…*, and *Shut down* disabled. *Cancel*.
- [ ] **In both themes:** Settings, Logging, About and Power, each legible, and the Power tab's dialog, *Cancel*led.
- [ ] Ctrl-C in the terminal — expect the server stopped, and 8310 free. The restart itself, *Restarting…* and the app back, is run against a stand-in in P4.11d's entry, and by `e2e/power.spec.ts`.
- **Result:** see [P4.11d's notes](notes/P4.11d-power.md#checkpoint-g).

## P4.12a: Workflow tests, and the keyboard's paths

- **Prerequisites:** `main` after P4.12a; port 8318 free.
- [ ] `cargo xtask web workflows` — expect the debug server, the fixture extensions and the app built, then *6 passed*, in under a minute.
- [ ] In `web/`, `npm run e2e -- --list` — expect *Total: 278 tests in 47 files*, the specs alone; `npm run e2e:workflows -- --list` — expect *Total: 6 tests in 3 files*, E, F and G, each by pointer and by keyboard alone.
- [ ] `npm run e2e:workflows` twice more — expect *6 passed* each time.
- [ ] **A fault caught:** in `src/features/viewer/ViewerPage.vue`, make the frame's record's key `props.dataset`, not `` `${props.dataset}/${frame.value}` ``; `npm run build`; `npm run e2e:workflows -- checkpoint-f` — expect both of F's to fail at the stack's second plane, *Expected: "1002.00 µm"*, *Received: "1000.00 µm"*. Put it back, and `npm run build`.
- [ ] **The restart from Settings, the server gone before it answers:** the debug server on 8318 in a folder of its own, serving `web/dist`, its power acting on the user's unit `tetera-manual.service`, with a stand-in `systemctl` first on its `PATH` that records its call, then kills the server by its parent's id, as systemd stopping the service may before the answer is sent. In Chromium, `#/settings`: a new folder as *Scratch folder*, *Apply* — expect *A restart is needed*. *Restart Tetera…*, *Restart* — expect the server gone, the stand-in's call recorded, the notice *Tetera is restarting.*, the sidebar *Restarting*, and after 2 s *Tetera is restarting…*; never *Lost*.
- [ ] Start the server again in its folder on 8318 — expect the app back by itself, *Online*, the banner gone, and About's scratch root the new folder. Stop the server by its id.
- **Result:** see [P4.12a's notes](notes/P4.12a-workflows.md#manual-test).

## P4.12a′: axe on every route and dialog, and Firefox

- **Prerequisites:** `main` after P4.12a′; port 8318 free; Firefox on Windows for the last check.
- [ ] `cargo xtask doctor` — expect *chromium* and *firefox* each *ok* with its build: *build 1248, for the app's specs* and *build 1555, for the workflows in Firefox*.
- [ ] `cargo xtask web firefox` — expect the debug server, the fixture extensions and the app built, then *4 passed*: E and F, each by pointer and by keyboard alone, in Firefox.
- [ ] `cargo xtask web axe` — expect *96 passed*: every route and every dialog, light and dark.
- [ ] In `web/`, `npm run e2e -- --list` — expect *Total: 279 tests in 47 files*; `npm run e2e:firefox -- --list`, *4 tests in 2 files*; `npm run e2e:axe -- --list`, *96 tests in 2 files*.
- [ ] **Broken on purpose, a dialog without its name:** in `src/ui/Dialog.vue`, empty the `DialogTitle`; `npm run build`; `npm run e2e:axe -- dialogs -g light` — expect the 9 dialogs built on it to fail, each with *aria-dialog-name*, and the 9 alert dialogs to pass. Put it back, and `npm run build`.
- [ ] **Broken on purpose, the doctor:** rename `~/.cache/ms-playwright/firefox-1555` to `firefox-1555.away`; `cargo xtask doctor` — expect *MISSING firefox build 1555 isn't installed: `npx playwright install firefox` in web/*, *Something needed now is missing.*, and exit 1. Rename it back — expect *ok*.
- [ ] **In Firefox:** the debug server on 8318 in a folder of its own, serving `web/dist`. In Firefox on Windows, `http://localhost:8318/#/control`: *Start* — expect the live view drawn. Click the heading, then press 3 — expect the Gallery, its heading focused. Tab to *New project…*, Enter — expect its dialog, the focus in *Its name*; Escape — expect the dialog gone and the focus back on *New project…*. Again in the system's dark theme — expect each legible. Stop the server by its id.
- **Result:** see [P4.12a′'s notes](notes/P4.12a2-axe-and-firefox.md#manual-test).

## P4.12b: Baselines, budgets, the user's guide, and the close

- **Prerequisites:** `main` after P4.12b; the GPU; port 8318 free.
- [ ] `cargo xtask web baselines` — expect the debug server, the fixture extensions and the app built, then *16 passed*: each tab in each theme.
- [ ] Run it twice more — expect *16 passed* each time.
- [ ] **Broken on purpose, a token's colour:** in `web/src/ui/tokens.css`, make `--danger` `light-dark(#2b6cc4, #7aa7ff)`; `npm run build` in `web/`; `npx --no-install playwright test --project=baselines` — expect the tabs that use it to fail with their pictures' differences, Control, Gallery and Power in each theme, and the rest to pass. Put it back, and `npm run build`.
- [ ] `cargo xtask perf --app` — expect the app and the release server built, the server started on a port of its own, then the table: six budgets *met*, and two *explained*, the entry's size and the live view's rate after a capture, each with its reason; and exit 0.
- [ ] `cargo xtask links` — expect *The Markdown's links hold.*
- [ ] **Broken on purpose, a link:** in `docs/user-guide/README.md`, change a link's anchor to `#nowhere`; `cargo xtask links` — expect the file, its line, and *no heading #nowhere in …*, and exit 1. Put it back.
- [ ] **The viewer, sharp:** the release server on 8318 in a folder of its own, serving `web/dist`. In a browser on Windows, `http://localhost:8318/#/control`: *Start*. On `#/dev/things/capture`, run `capture` with `{"project": "Demo", "name": "a burst", "kind": {"kind": "burst", "count": 5}}`, the project made first in the Gallery. Open the burst and *View* it. Press + four times — expect the view five times as near, sharp at once to the eye. Press 0, then Page Down — expect *Frame 2 of 5*, whole. Stop the server by its id.
- [ ] **The guide:** open `docs/user-guide/README.md` — expect a page for each of the eight tabs and one for the keys; follow each link from it.
- **Result:** see [P4.12b's notes](notes/P4.12b-the-close.md#manual-test).

## Milestone 4's demo

The owner runs this after G3, with Checkpoints [E](#checkpoint-e-the-instrument-controlled-from-the-app), [F](#checkpoint-f-the-gallery-from-capture-to-deletion) and [G](#checkpoint-g-settings-logging-about-and-power) if they haven't been run. It is a session at the instrument, from the live view to a report, on the simulator, in the browser alone but for two extensions packed first. The [user's guide](../user-guide/README.md) says how to do each step; each step links its page. Altogether some 45 minutes.

**You need:** `main` after P4.12b; the CUDA toolkit in WSL, and the GPU; a browser on Windows. Run everything in Tetera's folder.

### 1. The app

```bash
cargo xtask perf --app
cargo xtask web baselines
cargo xtask ext pack extensions/rust/ext-volume extensions/rust/ext-depth
cargo xtask app
```

- [ ] `perf --app` — expect its table: six budgets *met* and two *explained*, with their reasons.
- [ ] `web baselines` — expect *16 passed*.
- [ ] `app` — expect *tetera-server: listening on http://127.0.0.1:8310*. Open `http://localhost:8310/` — expect the Control tab, the status *OK* and the connection *Online*.
- [ ] **Power acts for real under `cargo xtask app`:** on [Power](../user-guide/power.md#ask-for-a-dry-run), expect *As a dry run* unticked each time the tab opens. Tick it before asking for anything there.

### 2. The live view and the instrument

- [ ] [Start the live view](../user-guide/control.md#start-and-stop-the-live-view), and [look closer](../user-guide/control.md#look-closer) — expect the slide at the camera's rate, square pixels when near, and µm.
- [ ] Switch on the [overlays](../user-guide/control.md#the-overlays): the histogram, saturation and the profiles — expect each to follow the frame.
- [ ] [Move the stage](../user-guide/control.md#move-the-stage) by the pad, by the arrows held, and by **Move to** 2000, 2000; press Escape mid-jog — expect the stage still at once.
- [ ] [Choose 20x and set the light](../user-guide/control.md#choose-the-objective-and-set-the-light), then [autofocus](../user-guide/control.md#autofocus) — expect its curve, and the section sharp.

### 3. A scan, a stack, and what they hold

- [ ] Run [a first scan](../user-guide/scan.md#a-first-scan) into a project *Demo*: the four tiles, then a z range from 1000 to 1010 µm by 0.5 µm, 21 planes — expect the map filled tile by tile, and each in the Gallery as it ends.
- [ ] Capture a burst of 20 [from the page of Things](../user-guide/gallery.md#where-datasets-come-from), into *Demo*.
- [ ] In the [Gallery](../user-guide/gallery.md#the-viewer), view the burst: zoom in with + four times — expect it sharp at once; Page Down through its frames. [Draw a box and a line](../user-guide/gallery.md#draw-and-measure) — expect their measures in µm, kept as *Saved.*, and the measurements' table.
- [ ] [Export](../user-guide/gallery.md#export) the burst as OME-TIFF, and [import](../user-guide/gallery.md#import-pictures) a PNG from Windows — expect each.

### 4. Volumes and depth

- [ ] In [Settings, Extensions](../user-guide/settings.md#extensions), install `extensions/rust/ext-volume/dist/org.tetera.volume-0.1.0.tetx` and `extensions/rust/ext-depth/dist/org.tetera.depth-0.1.0.tetx`; restart from Settings with Power's dry run off — expect *Tetera is restarting…*, then both *Loaded*.
- [ ] On Scan, run [each extension's workflow](../user-guide/scan.md#the-extensions-workflows) on the z range — expect *Done in …* and what each made.
- [ ] Open the volume [in 3D](../user-guide/gallery.md#a-volume-in-3d), turn it, and show its slices; open the depth map [as a surface](../user-guide/gallery.md#a-depth-map-as-a-surface), and draw its profile — expect the section's tilt in both.

### 5. A recipe and a report

- [ ] In the [Workspace](../user-guide/workspace.md#run-a-recipe-on-datasets), run a recipe of Tetera's own on the burst — expect *Done in … s*, and [its results](../user-guide/workspace.md#a-datasets-results) with their provenance.
- [ ] [Make a report](../user-guide/workspace.md#make-a-report) of the burst and its results from a stock template, [see and print it](../user-guide/workspace.md#see-and-print-a-report) — expect its page light as paper in either theme, and a PDF from the browser.

### 6. The rest of the instrument

- [ ] [Logging](../user-guide/logging.md#read-the-log): follow the log through a capture — expect its records as they come. [About](../user-guide/about.md): expect the build's commit, and *The user's guide* opening this guide on GitHub.
- [ ] In [Settings, Display](../user-guide/settings.md#display), switch the theme and an accent — expect every tab legible in each.
- [ ] Ctrl-C in the terminal — expect the server stopped, and 8310 free.

- **Result:** the owner's, recorded in [P4.12b's notes](notes/P4.12b-the-close.md#follow-ups-and-known-gaps) when it is told.
