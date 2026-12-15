// The developer's page of Things (P4.03a′): the Things listed, the chosen one's properties read,
// a write refused in the server's words, and an action run to its end, failing, and cancelled,
// against a server that answers as a real one did; and the connection's state (P4.03b).
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter } from 'vue-router'
import answers from '../../../test/answers.json'
import { answering, response, type Recorded } from '../../../test/fetch'
import things from '../../../test/things.json'
import { API, type Api } from '../../api/client'
import { CONNECTION, Connection } from '../../api/connection'
import { SOCKETS } from '../../api/sockets'
import { API_VERSION } from '../../api/version'
import { fakeSockets, valueOf } from '../../../test/sockets'
import { useNotices } from '../../ui/notices'
import ThingsPage from './ThingsPage.vue'

/** Strings as their keys, but those with values, which the test reads. */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        thingsPage: {
          unknown: 'unknown {name}',
          unread: 'unread {message}',
          unreadValue: 'unread value {message}',
          notJson: 'not JSON {why}',
          status: { completed: 'completed {output}', failed: 'failed {message}' },
          connection: {
            label: 'connection {state}',
            waiting: 'waiting',
            online: 'online',
            lost: 'lost',
            mismatch: 'mismatch {server} {app}',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** The answers every test's server gives, unless it gives its own. */
const DEFAULTS: Record<string, Recorded> = {
  'GET /thing_descriptions/': json(things.descriptions),
  'GET /camera/exposure': answers.read,
  'GET /camera/pixel_format': json({ kind: 'mono8' }),
  'GET /status/status': json({ overall: 'ok' }),
  'GET /openapi.json': json({ info: { version: API_VERSION } }),
}

/** A server: the descriptions recorded, and the answers a test gives, by "METHOD /path"; each
 * call kept in `asked`, with its body. */
function server(given: Record<string, Recorded | (() => Recorded)> = {}) {
  const asked: string[] = []
  const { api } = answering(async (request) => {
    const call = `${request.method} ${new URL(request.url).pathname}`
    const body = request.method === 'GET' ? '' : await request.text()
    asked.push(body === '' ? call : `${call} ${body}`)
    const answer = given[call] ?? DEFAULTS[call] ?? answers.notFound
    return response(typeof answer === 'function' ? answer() : answer)
  })
  return { api, asked }
}

/** The page at `path`, on the app's route for it, given `api` and fake sockets; its
 * connection's sockets are `fake`'s. */
async function show(api: Api, path = '/dev/things/camera', fake = fakeSockets()) {
  const routes = [{ path: '/dev/things/:thing?', name: 'things', component: ThingsPage }]
  const router = createRouter({ history: createMemoryHistory(), routes })
  await router.push(path)
  const connection = new Connection(api, fake.sockets)
  const page = mount(ThingsPage, {
    global: {
      plugins: [router, keys(), createPinia()],
      provide: {
        [API as symbol]: api,
        [SOCKETS as symbol]: fake.sockets,
        [CONNECTION as symbol]: connection,
      },
    },
  })
  await flushPromises()
  return page
}

afterEach(() => {
  vi.useRealTimers()
})

/** Turns the clock `ms` on, the status Thing telling its status each half second through
 * `fake`'s socket, which it opens: the connection is Lost after 3 s without one, and nothing is
 * read while it is. */
function beating(fake: ReturnType<typeof fakeSockets>) {
  fake.last('status').open()
  return async (ms: number) => {
    for (let left = ms; left > 0; left -= 500) {
      fake.last('status').tell(valueOf('status', { level: 'ok' }))
      await vi.advanceTimersByTimeAsync(Math.min(500, left))
    }
    await flushPromises()
  }
}

describe('the page of Things', () => {
  it("lists the Things as links, and reads the chosen one's properties", async () => {
    const { api, asked } = server()
    const page = await show(api)
    const links = page.findAll('nav a')
    expect(links.map((a) => [a.text(), a.attributes('href')])).toEqual([
      ['camera', '/dev/things/camera'],
      ['stage', '/dev/things/stage'],
      ['status', '/dev/things/status'],
      ['jobs', '/dev/things/jobs'],
      ['preview', '/dev/things/preview'],
      ['objective', '/dev/things/objective'],
      ['illumination', '/dev/things/illumination'],
      ['calibration', '/dev/things/calibration'],
      ['datasets', '/dev/things/datasets'],
      ['system', '/dev/things/system'],
      ['scan', '/dev/things/scan'],
      ['autofocus', '/dev/things/autofocus'],
      ['workflows', '/dev/things/workflows'],
      ['extensions', '/dev/things/extensions'],
      ['pipeline', '/dev/things/pipeline'],
      ['workspace', '/dev/things/workspace'],
      ['reports', '/dev/things/reports'],
      ['settings', '/dev/things/settings'],
      ['logs', '/dev/things/logs'],
      ['simulation', '/dev/things/simulation'],
      ['power', '/dev/things/power'],
    ])
    expect(links[0]?.attributes('aria-current')).toBe('page')
    expect(page.get('h2').text()).toBe('camera')
    expect(page.get('[data-property="exposure"] output').text()).toBe('10')
    expect(page.get('[data-property="pixel_format"] output').text()).toBe('{"kind":"mono8"}')
    // A property that is only read can't be written; one that can starts from its value.
    expect(page.find('[data-property="pixel_format"] input').exists()).toBe(false)
    expect(page.get('[data-property="pixel_format"]').text()).toContain('thingsPage.readOnly')
    const draft = page.get('[data-property="exposure"] input').element as HTMLInputElement
    expect(draft.value).toBe('10')
    expect(asked.sort()).toEqual([
      'GET /camera/binning',
      'GET /camera/bit_depth',
      'GET /camera/capabilities',
      'GET /camera/config',
      'GET /camera/configured',
      'GET /camera/exposure',
      'GET /camera/gain',
      'GET /camera/mode',
      'GET /camera/pixel_format',
      'GET /camera/roi',
      'GET /camera/streaming',
      'GET /camera/white_balance',
      'GET /thing_descriptions/',
    ])
  })

  it('asks for a Thing when none is chosen, and says when one is unknown', async () => {
    const { api } = server()
    expect((await show(api, '/dev/things')).text()).toContain('thingsPage.choose')
    expect((await show(api, '/dev/things/lamp')).text()).toContain('unknown lamp')
  })

  it('shows a Thing with no actions as having none, and a value it could not read', async () => {
    const { api } = server({ 'GET /status/status': answers.notFound })
    const page = await show(api, '/dev/things/status')
    expect(page.text()).toContain('thingsPage.noActions')
    const value = page.get('[data-property="status"] output')
    expect(value.text()).toBe('unread value Not Found')
    expect(value.classes()).toContain('unread')
  })

  it("says when the Things' descriptions can't be read", async () => {
    const { api } = server({ 'GET /thing_descriptions/': json({ detail: 'down' }, 503) })
    const page = await show(api)
    expect(page.get('[role="alert"]').text()).toBe('unread down')
  })

  it("writes a value, then reads it again; a refusal shows in the server's words", async () => {
    let exposure = 10
    const { api, asked } = server({
      'GET /camera/exposure': () => json(exposure),
      'PUT /camera/exposure': () => {
        exposure = 20
        return answers.written
      },
    })
    const page = await show(api)
    await page.get('[data-property="exposure"] input').setValue('20')
    await page.get('[data-property="exposure"] form').trigger('submit')
    await flushPromises()
    expect(asked).toContain('PUT /camera/exposure 20')
    expect(page.get('[data-property="exposure"] output').text()).toBe('20')

    let refuse = true
    const refusing = server({
      'PUT /camera/exposure': () => (refuse ? answers.refusedValue : answers.written),
    })
    const refused = await show(refusing.api)
    await refused.get('[data-property="exposure"] input').setValue('50000')
    await refused.get('[data-property="exposure"] form').trigger('submit')
    await flushPromises()
    const row = refused.get('[data-property="exposure"]')
    expect(row.get('.error').text()).toBe('the camera exposes 0.1 to 10000 ms, not 50000')
    expect(row.get('input').attributes('aria-invalid')).toBe('true')
    // A value it takes clears the refusal.
    refuse = false
    await row.get('input').setValue('20')
    await row.get('form').trigger('submit')
    await flushPromises()
    expect(row.find('.error').exists()).toBe(false)
    expect(row.get('input').attributes('aria-invalid')).toBeUndefined()
  })

  it("says a value that isn't JSON, and sends nothing", async () => {
    const { api, asked } = server({ 'PUT /camera/exposure': answers.written })
    const page = await show(api)
    await page.get('[data-property="exposure"] input').setValue('twenty')
    await page.get('[data-property="exposure"] form').trigger('submit')
    await flushPromises()
    expect(page.get('[data-property="exposure"] .error').text()).toMatch(/^not JSON /)
    expect(asked.filter((call) => call.startsWith('PUT'))).toEqual([])
    // JSON clears it.
    await page.get('[data-property="exposure"] input').setValue('20')
    await page.get('[data-property="exposure"] form').trigger('submit')
    await flushPromises()
    expect(page.find('[data-property="exposure"] .error').exists()).toBe(false)
  })

  it('runs an action with its input to its end, then reads the Thing again', async () => {
    const { api, asked } = server({
      'POST /camera/start_streaming': answers.started,
      [`GET /action_invocations/${answers.started.body.id}`]: answers.completed,
    })
    const page = await show(api)
    const action = page.get('[data-action="start_streaming"]')
    await action.get('form').trigger('submit')
    expect(action.get('output').text()).toBe('thingsPage.status.running')
    await vi.waitFor(() => expect(action.get('output').attributes('data-status')).toBe('completed'))
    expect(action.get('output').text()).toBe('completed null')
    expect(asked).toContain('POST /camera/start_streaming {}')
    expect(asked.filter((call) => call === 'GET /camera/exposure')).toHaveLength(2)
  })

  it("shows a failed action's reason, raised as a notice too, and an input that isn't JSON", async () => {
    const { api } = server({
      'POST /camera/start_streaming': answers.started,
      [`GET /action_invocations/${answers.started.body.id}`]: answers.failed,
    })
    const page = await show(api)
    const action = page.get('[data-action="start_streaming"]')
    await action.get('form').trigger('submit')
    await vi.waitFor(() => expect(action.get('output').attributes('data-status')).toBe('failed'))
    expect(action.get('output').text()).toBe(`failed ${answers.failed.body.error.detail}`)
    expect(action.get('output').classes()).toContain('failed')
    const raised = () => useNotices().history.map((n) => [n.level, n.text])
    expect(raised()).toEqual([['failure', answers.failed.body.error.detail]])

    // An input that isn't JSON is the page's to say, not the server's: no notice.
    await action.get('input').setValue('{')
    await action.get('form').trigger('submit')
    expect(action.get('output').text()).toMatch(/^failed not JSON /)
    expect(raised()).toHaveLength(1)
  })

  it('cancels a running action on the server, which then ends cancelled', async () => {
    let cancelled = false
    const id = answers.started.body.id
    const { api, asked } = server({
      'POST /camera/start_streaming': answers.started,
      [`GET /action_invocations/${id}`]: () => (cancelled ? answers.cancelled : answers.running),
      [`DELETE /action_invocations/${id}`]: () => {
        cancelled = true
        return answers.cancel
      },
    })
    const page = await show(api)
    const action = page.get('[data-action="start_streaming"]')
    const buttons = () => action.findAll('button').map((b) => b.text())
    expect(buttons()).toEqual(['thingsPage.run'])
    await action.get('form').trigger('submit')
    await flushPromises()
    expect(buttons()).toEqual(['thingsPage.run', 'thingsPage.cancel'])
    await action.findAll('button')[1]?.trigger('click')
    await vi.waitFor(() => expect(action.get('output').text()).toBe('thingsPage.status.cancelled'))
    expect(asked).toContain(`DELETE /action_invocations/${id}`)
    expect(buttons()).toEqual(['thingsPage.run'])
    // Cancelled as asked: nothing refused, so no notice.
    expect(useNotices().history).toEqual([])
  })

  it('cancels on the server what it still follows when it is left', async () => {
    const id = answers.started.body.id
    const { api, asked } = server({
      'POST /camera/start_streaming': answers.started,
      [`GET /action_invocations/${id}`]: answers.running,
      [`DELETE /action_invocations/${id}`]: answers.cancel,
    })
    const page = await show(api)
    await page.get('[data-action="start_streaming"] form').trigger('submit')
    await vi.waitFor(() => expect(asked).toContain(`GET /action_invocations/${id}`))
    page.unmount()
    await vi.waitFor(() => expect(asked).toContain(`DELETE /action_invocations/${id}`))
    await flushPromises()
    // Left, not refused: no notice.
    expect(useNotices().history).toEqual([])
  })

  it('shows each value live: polled, told, put back when refused, and marked stale', async () => {
    vi.useFakeTimers()
    let exposure = 10
    let down = false
    const fake = fakeSockets()
    const { api } = server({
      'GET /camera/exposure': () => (down ? json({ detail: 'down' }, 503) : json(exposure)),
      'PUT /camera/exposure': answers.refusedValue,
    })
    const page = await show(api, '/dev/things/camera', fake)
    const heartbeat = beating(fake)
    const row = () => page.get('[data-property="exposure"]')
    expect(row().get('output').text()).toBe('10')
    // Another client sets it: shown within a second.
    exposure = 12
    await heartbeat(1_000)
    expect(row().get('output').text()).toBe('12')
    // A refused write shows at once, then goes back, with the server's reason.
    await row().get('input').setValue('50000')
    await row().get('form').trigger('submit')
    expect(row().get('output').text()).toBe('50000')
    await flushPromises()
    expect(row().get('output').text()).toBe('12')
    expect(row().get('.error').text()).toBe('the camera exposes 0.1 to 10000 ms, not 50000')
    // Unconfirmed for 5 s: the value stays, marked stale in words.
    down = true
    await heartbeat(5_000)
    expect(row().get('output').text()).toBe('12')
    expect(row().get('output').attributes('data-stale')).toBe('true')
    expect(row().get('span.stale').text()).toBe('thingsPage.stale')
    down = false
    await heartbeat(1_000)
    expect(row().find('span.stale').exists()).toBe(false)

    // The status Thing's status is told by its socket.
    const status = await show(api, '/dev/things/status', fake)
    fake.last('status').open()
    await flushPromises()
    fake.last('status').tell(valueOf('status', { overall: 'busy' }))
    await flushPromises()
    expect(status.get('[data-property="status"] output').text()).toBe('{"overall":"busy"}')
  })

  it('shows a property only written as such, never reads it, and writes it', async () => {
    const described = structuredClone(things.descriptions) as Record<
      string,
      { properties: Record<string, unknown> }
    >
    described.camera!.properties.secret = {
      title: 'secret',
      writeOnly: true,
      readOnly: false,
      forms: [{ href: '/camera/secret', op: ['readproperty', 'writeproperty'] }],
    }
    const { api, asked } = server({
      'GET /thing_descriptions/': json(described),
      'PUT /camera/secret': answers.written,
    })
    const page = await show(api)
    const row = page.get('[data-property="secret"]')
    expect(row.get('output').text()).toBe('thingsPage.writeOnly')
    await row.get('input').setValue('"x"')
    await row.get('form').trigger('submit')
    await flushPromises()
    expect(asked).toContain('PUT /camera/secret "x"')
    expect(asked.filter((call) => call.startsWith('GET /camera/secret'))).toEqual([])
  })

  it('reads a Thing only while it is chosen, and nothing once the page is left', async () => {
    vi.useFakeTimers()
    const fake = fakeSockets()
    const { api, asked } = server()
    const page = await show(api, '/dev/things/camera', fake)
    const heartbeat = beating(fake)
    const reads = () => asked.filter((call) => call === 'GET /camera/exposure').length
    await heartbeat(1_000)
    expect(reads()).toBe(2)
    await page.vm.$router.push('/dev/things/status')
    await heartbeat(3_000)
    expect(reads()).toBe(2)
    await page.vm.$router.push('/dev/things/camera')
    await heartbeat(0)
    expect(reads()).toBe(3)
    page.unmount()
    await heartbeat(3_000)
    expect(reads()).toBe(3)
  })

  it("shows the connection's state: waiting, online, lost, and a mismatch with both versions", async () => {
    const fake = fakeSockets()
    let version = API_VERSION
    const { api } = server({ 'GET /openapi.json': () => json({ info: { version } }) })
    const page = await show(api, '/dev/things/camera', fake)
    const said = () => {
      const shown = page.get('.connection')
      return [shown.attributes('data-state'), shown.text(), shown.attributes('role')]
    }
    expect(said()).toEqual(['waiting', 'connection waiting', 'status'])
    fake.last('status').open()
    await flushPromises()
    fake.last('status').tell(valueOf('status', { level: 'ok' }))
    await flushPromises()
    expect(said()).toEqual(['online', 'connection online', 'status'])
    vi.useFakeTimers()
    fake.last('status').drop(1001)
    await flushPromises()
    expect(said()).toEqual(['lost', 'connection lost', 'status'])
    version = '0.2.0'
    await vi.advanceTimersByTimeAsync(250)
    fake.last('status').open()
    await vi.advanceTimersByTimeAsync(0)
    fake.last('status').tell(valueOf('status', { level: 'ok' }))
    await flushPromises()
    expect(said()).toEqual(['mismatch', `connection mismatch 0.2.0 ${API_VERSION}`, 'status'])
  })
})
