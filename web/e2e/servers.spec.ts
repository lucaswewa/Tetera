// Covers: e2e/
// Servers side by side, each with its own data: what one keeps, another doesn't see.

import type { APIRequestContext } from '@playwright/test'
import { expect, test } from './fixtures.ts'
import { removeServer, startServer } from './server.ts'

/** Project `name`, made on the server at `url`, once its action has completed. */
async function createProject(request: APIRequestContext, url: string, name: string) {
  const asked = await request.post(`${url}/datasets/create_project`, { data: { name } })
  expect(asked.status(), await asked.text()).toBe(201)
  const { id } = (await asked.json()) as { id: string }
  await expect
    .poll(async () => {
      const invocation = await request.get(`${url}/action_invocations/${id}`)
      return ((await invocation.json()) as { status: string }).status
    })
    .toBe('completed')
}

/** The names of the projects on the server at `url`. */
async function projects(request: APIRequestContext, url: string): Promise<string[]> {
  const answer = await request.get(`${url}/datasets/projects`)
  expect(answer.ok(), await answer.text()).toBe(true)
  return ((await answer.json()) as { name: string }[]).map((project) => project.name)
}

test('two servers side by side keep their data apart', async ({ page, request, server }) => {
  const other = await startServer()
  try {
    expect(other.url).not.toBe(server.url)
    await createProject(request, server.url, 'only-here')
    expect(await projects(request, server.url)).toContain('only-here')
    expect(await projects(request, other.url), 'the other server has its own data').not.toContain(
      'only-here',
    )
    await page.goto(`${other.url}/`)
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Control and Live View')
  } finally {
    expect(await other.stop(), 'the other server stops when asked').toBe(0)
    await removeServer(other)
  }
})
