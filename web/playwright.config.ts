// Playwright's configuration (ADR-0036): the specs in e2e/, on Chromium, each test with a
// server of its own (e2e/fixtures.ts). Each run writes into a results folder of its own, so
// runs side by side don't clear each other's (OScope's W0.1).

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
})
