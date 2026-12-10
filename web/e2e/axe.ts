// axe-core in the page (ADR-0038): WCAG 2.2's rules at levels A and AA, and axe's best
// practices, run against the page as it stands. Each fault is named by its rule, its impact,
// where it is and what is wrong, so a failing spec says what to fix. What opens over the page
// and hides the rest from a screen reader, as a select's list does, is checked by itself: the
// page's own rules then have no page to judge.

import { createRequire } from 'node:module'
import type { Page } from '@playwright/test'
import type { AxeResults, RunOptions } from 'axe-core'

const source = createRequire(import.meta.url).resolve('axe-core/axe.min.js')

const OPTIONS: RunOptions = {
  runOnly: {
    type: 'tag',
    values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22a', 'wcag22aa', 'best-practice'],
  },
  resultTypes: ['violations'],
}

/**
 * What axe finds wrong in `page` now, one line for each element, none when all is well: in the
 * whole page, or only in what `within` selects.
 */
export async function axeFaults(page: Page, within?: string): Promise<string[]> {
  if (!(await page.evaluate(() => 'axe' in window))) await page.addScriptTag({ path: source })
  const results = await page.evaluate(
    ([options, selector]) =>
      (
        window as unknown as {
          axe: { run: (c: Document | { include: string[] }, o: RunOptions) => Promise<AxeResults> }
        }
      ).axe.run(selector === undefined ? document : { include: [selector] }, options),
    [OPTIONS, within] as const,
  )
  return results.violations.flatMap((rule) =>
    rule.nodes.map(
      (node) =>
        `${rule.id} (${rule.impact ?? 'no impact'}) at ${node.target.join(' ')}: ${node.failureSummary ?? rule.help}`,
    ),
  )
}
