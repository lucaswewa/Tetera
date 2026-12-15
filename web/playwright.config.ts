// Playwright's configuration (ADR-0036): on Chromium, each test with a server of its own
// (e2e/fixtures.ts). Each run writes into a results folder of its own, so runs side by side
// don't clear each other's (OScope's W0.1). Two projects, each named by its npm script, as
// Playwright runs every project when none is named:
// - `specs`, the specs in e2e/: `npm run e2e`, which the gates' specs' step runs;
// - `workflows`, the checkpoints' workflows in e2e/workflows/, each walked by pointer and by
//   keyboard from clean data (P4.12a): `npm run e2e:workflows`, which G3 runs.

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
    { name: 'specs', testIgnore: 'workflows/**' },
    // A workflow goes through a whole checkpoint, so it takes minutes, not seconds; each of its
    // actions, though, fails in half a minute, as a control not there won't come.
    {
      name: 'workflows',
      testDir: 'e2e/workflows',
      timeout: 300_000,
      use: { actionTimeout: 30_000 },
    },
  ],
})
