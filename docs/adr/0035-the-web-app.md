# ADR-0035: The web app: its layers, state, routing and checks

- Status: Accepted
- Date: 2026-12-09; amended 2026-12-09, 2026-12-17
- Phase: P4.01a; P4.01a′ the licences and advisories, items 12 to 15; the unit tests' clock in item 9, a fix found in P5.03a″'s gates

## Context

- **M4 builds Tetera's app in the browser** (plan §6.13): Vue 3 and TypeScript, served by the instrument's own server (P4.01b), on the API teta-wot describes.
- **The gates are local, and GitHub runs nothing** (ADR-0005). The Rust is checked from its first commit; the app should be too, by the same commands.
- **An app's code drifts across its concerns** unless something holds it: a component that fetches, a feature that writes to storage, a page that builds a server's URL. Each is easy to write and hard to test.
- **OScope's app** (its ADRs 0039 and 0040, read under ADR-0002) kept five layers by lint, hash routes and a relative base, and its checks as npm scripts. Its notes record a bare `npx` fetching a newer Playwright, which removed the pinned browser.

## Decision

1. **The app is its own npm package, `web/`,** beside the cargo workspace. It runs on Node 24 or later, with npm and a committed `package-lock.json`, installed with `npm ci`. Packages are added with `npm install --before=<two weeks ago>`, each named in its phase's notes (ADR-0002).
2. **Five layers, as folders of `src/`:** `ui/` (tokens, icons, components), `api/` (the client and the sockets), `host/` (the browser's platform), `features/<name>/` (each tab and panel), `app/` (the shell, the router, the strings). An ESLint rule of the app's own, `tetera/layers`, refuses an import across them that the table doesn't allow:
   - `ui/`, `api/` and `host/` import only themselves;
   - a feature imports `ui/`, `api/`, `host/` and its own folder, never `app/` nor another feature;
   - `app/` and `src/main.ts` import everything;
   - only `ui/` imports reka-ui.
3. **What only one layer may use,** refused elsewhere by ESLint's own rules:
   - only `api/` uses the network: `fetch`, `WebSocket`, `EventSource`, `XMLHttpRequest`, on their own or through `window`, `globalThis` or `self`, and absolute `http(s)://` or `ws(s)://` URLs;
   - only `host/` uses the browser's platform: `localStorage`, `sessionStorage`, `window.open` and `document.title`.
4. **A feature takes what it needs as arguments,** a client or a store, so its test hands it fakes.
5. **Hash routes and a relative base:** the server needs no route but the page and its files, and the same build runs at a server's root or under a folder. Each tab is its own chunk, loaded when first opened.
6. **State in pinia,** a store per Thing or concern; a component's own state stays in it. **Strings through vue-i18n,** by key, in English (Q50), with the Composition API only.
7. **TypeScript strict,** with `noUncheckedIndexedAccess`, and `exactOptionalPropertyTypes` off. vue-tsc checks three projects: the app, the configuration, and the tests with the lint rule's JavaScript, checked from its JSDoc.
8. **The checks are npm scripts:** `lint` (ESLint, then Prettier's check), `format`, `typecheck`, `test` (Vitest) and `build`. Prettier owns the code's layout; Markdown follows the repository's docs. Tools run through the scripts or `npx --no-install`, never fetched on the fly.
9. **A unit test fails on any console output,** where Vue and its libraries say what is wrong, and what it mounts is unmounted after it. Its `Date.now()` is the monotonic clock, set from the wall clock once: WSL steps its wall clock back when it runs fast (R11), and Vue drops an event that comes no later, by `Date.now()`, than its handler was attached.
10. **The gates run the app's steps when a change reaches it (G1w):**
    - any file under `web/` reaches them, and so does what reaches every check, such as the gates' own code;
    - G0: `npm ci` when `node_modules` wasn't made from the lock, then `lint`, `typecheck` and `test`;
    - G1 adds `build`; G2 and G3 run them all on the fresh clone;
    - the gate knows `node_modules` was made from the lock by a copy of the lock it leaves there, `node_modules/.tetera-lock.json`, after its own `npm ci`;
    - a change that doesn't reach the app says so, in one skipped step.
11. **`cargo xtask doctor` needs Node 24 and npm now.**
12. **The bundle's packages are recorded** by the build: a Vite plugin of the app's own, `vite/packages.ts`, writes each package a module of the bundle came from, by name and version, to `dist/.packages.json`.
13. **Licences in two tiers,** by `cargo xtask web licences`:
    - **what ships,** the packages in that record, follows deny.toml's list, with 0BSD and MIT-0 read as public domain (Q80); a test keeps the two lists alike;
    - **the tools,** everything else in the lock, may also be MPL-2.0, unmodified, or BlueOak-1.0.0, by the owner's word of 2026-12-09: minimatch and glob, which ESLint needs, and their helpers; or Python-2.0, by the owner's word of 2026-12-10 (P4.03a): argparse, which js-yaml's own command line needs, in openapi-typescript's tree;
    - each package's licence is read from its `package.json` in `node_modules`, or from the lock when it isn't installed, as another platform's isn't. An SPDX `OR` is met by any side, an `AND` by all, a licence `WITH` an exception by the licence; a `LicenseRef-` isn't;
    - anything else is named, with its tier, and goes to the owner.
14. **Advisories,** by `cargo xtask web advisories`, from `npm audit --json`:
    - none is allowed in a package that ships, listed or not;
    - a tool's is ignored only when `web/advisories.toml` lists it, a section by its GHSA id, with a `reason` and the owner's date, `approved`, and perhaps an `until`, after which it is refused again;
    - a listed advisory no longer reported is said so, so the list shrinks.
15. **The gate's steps:** from G1, after the build, the licences and the advisories; at G1, Vitest three times side by side, each pinned to two CPUs, beside the test binaries' stress runs.

## Consequences

- **Gains:**
  - The app is checked from its first commit, by the commands that check the Rust, and a change to Rust alone costs it one skipped line.
  - A test of a feature needs no network and no browser's storage: what it would use arrives as an argument.
  - The layers hold without review: a `fetch` in a feature, or an import of `api/` from `ui/`, fails lint.
- **Costs:**
  - A second package manager and its lock, kept up to date by hand, as `Cargo.lock` is.
  - `npm ci` reinstalls everything when the lock changes, some seconds; and on every fresh clone.
  - The layer rule is the app's own code, with its own tests, rather than a plugin's.
  - The licences are read from what is installed: a check needs `npm ci` and `npm run build` first, as the gate runs them.
- **To watch:**
  - **The lock's own dev flag isn't the tier:** vue-router's peers, Vite and its compilers, are production dependencies in the lock, 120 packages against the bundle's 10, lightningcss's MPL-2.0 among them.
  - **ESLint's flat configuration replaces a rule's options rather than merging them:** each layer's restrictions are given once a file, from one place, or a layer loses a refusal.
  - **`npm ci` made outside the gate,** by hand, leaves no record, and the gate's next run makes `node_modules` again, once.

## Alternatives considered

- **A JavaScript workspace tool,** pnpm or Yarn. npm comes with Node, and one package needs no workspace.
- **History-mode routes.** Every route would need the server to answer with the page, and a build under a folder would need its base set at build time.
- **The layers by a plugin,** such as eslint-plugin-boundaries. A new dependency, configured in its own terms, for a rule of some 100 lines whose table the app's README shows as it is.
- **Restricting imports by path patterns** in ESLint's `no-restricted-imports`. Relative paths make the patterns depend on depth, and one feature importing another can't be told apart from importing itself.
- **A licence checker from npm,** such as license-checker. A new dependency, which reads the lock's dev flag for what ships; and its output still needs the tiers applied.
- **`npm audit --omit=dev`** for what ships. The same dev flag: it would count Vite's compilers as shipped, and leave nothing to tell the bundle's packages apart.
- **The gate's own record of `node_modules` left out,** running `npm ci` every time: some seconds on every G0, and the network on each. npm's own hidden lock, `node_modules/.package-lock.json`, isn't the lock byte for byte, so it can't be compared as it is.
