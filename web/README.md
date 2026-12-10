# Tetera's app

The app in the browser (M4): Vue 3, TypeScript strict, Vite, pinia, vue-router and vue-i18n. Its decisions are [ADR-0035](../docs/adr/0035-the-web-app.md); its phases, [M4's specs](../docs/m4/phases.md).

## Running it

On Node 24 or later, in WSL, from `web/`:

```bash
npm ci
npm run dev
```

Then `http://localhost:8380/` in Windows' browser. Vite serves the app on 8380 and reloads it as you edit.

## Its checks

| Script | What it does |
|---|---|
| `npm run lint` | ESLint, with the layers' rules, then Prettier's check |
| `npm run format` | Prettier, then ESLint's fixes |
| `npm run typecheck` | vue-tsc over the app, the configuration and the tests |
| `npm test` | Vitest, once |
| `npm run build` | the app, built into `dist/` |

The gates run them when a change reaches `web/` (G1w): `cargo xtask gate quick` lints, type-checks and tests it, after `npm ci` when the lock changed since `node_modules` was made; `cargo xtask gate phase` builds it too. Tools run through these scripts or `npx --no-install`, never fetched on the fly.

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

## Its rules

- **Routes are hashes,** `#/…`, and the build's base is relative: the same build runs at a server's root or under a folder. Each tab is its own chunk, loaded when first opened.
- **Every string goes through vue-i18n,** by its key, from [`src/app/strings/en.ts`](src/app/strings/en.ts).
- **A unit test fails on any console output,** as Vue and its libraries say there what is wrong, and what it mounts is unmounted after it ([`test/setup.ts`](test/setup.ts)).
- **Packages are added** with `npm install --before=<two weeks ago>`, each under a licence the owner allows (ADR-0002), and named in the phase's notes.
