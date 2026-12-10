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
