// Playwright's configuration (ADR-0036): on Chromium, each test with a server of its own
// (e2e/fixtures.ts). Each run writes into a results folder of its own, so runs side by side
// don't clear each other's (OScope's W0.1). Four projects, each named by its npm script, as
// Playwright runs every project when none is named:
// - `specs`, the specs in e2e/: `npm run e2e`, which the gates' specs' step runs;
// - `workflows`, the checkpoints' workflows in e2e/workflows/, each walked by pointer and by
//   keyboard from clean data (P4.12a): `npm run e2e:workflows`, which G3 runs;
// - `firefox`, E's and F's workflows in Firefox (P4.12a′): `npm run e2e:firefox`, which G3 runs;
// - `axe`, every route and every dialog in both themes, in e2e/axe/ (P4.12a′): `npm run e2e:axe`,
//   which G3 runs.

import { defineConfig } from '@playwright/test'

// Set once, in the run's first process: its workers inherit it.
process.env.TETERA_E2E_RUN ??= `${new Date().toISOString().replace(/[:.]/g, '-')}-${process.pid}`

export default defineConfig({
  testDir: 'e2e',
  outputDir: `test-results/${process.env.TETERA_E2E_RUN}`,
  fullyParallel: true,
  forbidOnly: true,
  retries: 0,
  reporter: [['list']],
  // A test's time includes its server's start.
  timeout: 60_000,
  use: {
    browserName: 'chromium',
    viewport: { width: 1440, height: 900 },
    // Every spec asks for less motion, as a reader may (ADR-0035): nothing waits on a transition.
    reducedMotion: 'reduce',
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'specs', testIgnore: ['workflows/**', 'axe/**', 'baselines/**'] },
    // A workflow goes through a whole checkpoint, so it takes minutes, not seconds; each of its
    // actions, though, fails in half a minute, as a control not there won't come.
    {
      name: 'workflows',
      testDir: 'e2e/workflows',
      timeout: 300_000,
      use: { actionTimeout: 30_000 },
    },
    // The main paths, Checkpoints E's and F's, in Firefox too.
    {
      name: 'firefox',
      testDir: 'e2e/workflows',
      testMatch: /checkpoint-[ef]\.spec\.ts$/,
      timeout: 300_000,
      use: { browserName: 'firefox', actionTimeout: 30_000 },
    },
    // axe on every route and every dialog, in both themes.
    { name: 'axe', testDir: 'e2e/axe' },
    // Each tab's picture in each theme, against the one kept (P4.12b).
    { name: 'baselines', testDir: 'e2e/baselines' },
  ],
})
