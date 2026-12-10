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
