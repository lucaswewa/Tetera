// The Gallery's page as its specs use it: its cards, and datasets captured for it over HTTP.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import type { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'

type Dataset = components['schemas']['datasets_list_output'][number]

export const cards = (page: Page) => page.locator('a[data-dataset]')
export const card = (page: Page, name: string) => cards(page).filter({ hasText: name })

/** What `look` finds, once it finds it. */
export async function once<T>(what: string, look: () => Promise<T | undefined>): Promise<T> {
  const until = Date.now() + 60_000
  while (Date.now() < until) {
    const found = await look()
    if (found !== undefined) return found
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  throw new Error(`no ${what} in a minute`)
}

/** Captures `frames` frames into `project`, as `name`: the dataset, once it is listed. The capture
 * is waited for as long as it takes, within the test's own time: a burst of 60 takes 10 s alone,
 * and more than a minute beside the whole suite. */
export async function captured(api: Api, project: string, name: string, frames = 1) {
  await act(api, '/camera/start_streaming', {})
  const kind =
    frames === 1 ? { kind: 'single' as const } : { kind: 'burst' as const, count: frames }
  const job = await act(api, '/capture/capture', { project, name, kind })
  for (;;) {
    const { state, error } = await act(api, '/jobs/get', { id: job.id })
    if (state === 'succeeded') break
    if (state === 'failed' || state === 'cancelled')
      throw new Error(`the capture ${state}: ${error}`)
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  const made = await once<Dataset>(name, async () =>
    (await act(api, '/datasets/list', { project })).find((one) => one.name === name),
  )
  await act(api, '/camera/stop_streaming', {})
  return made
}
