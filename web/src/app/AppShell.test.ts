import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick, ref, shallowRef, type Component } from 'vue'
import { RouterView, type Router } from 'vue-router'
import { createMemoryHistory } from 'vue-router'
import answers from '../../test/answers.json'
import { answering, type Recorded } from '../../test/fetch'
import { job } from '../../test/jobs'
import { fakePreviews } from '../../test/preview'
import { eventOf, fakeSockets } from '../../test/sockets'
import things from '../../test/things.json'
import { API } from '../api/client'
import { CONNECTION, type ConnectionState } from '../api/connection'
import { PREVIEWS } from '../api/preview/client'
import { SOCKETS } from '../api/sockets'
import type { Job } from '../features/jobs/jobs'
import { useJobs } from '../features/jobs/store'
import { AWAY_AFTER } from '../features/shell/away'
import { nameWindow } from '../host/title'
import { createStrings } from './i18n'
import { createAppRouter } from './router'
import en from './strings/en'
import { TABS, type TabName } from './tabs'
import { useNotices } from '../ui/notices'

/** Gives a tab another page than its own: the route's record holds the page until loaded. */
function replace(router: Router, name: TabName, page: () => Promise<Component>) {
  const record = router.getRoutes().find((route) => route.name === name)!
  record.components = { default: page }
}

/** A page with a field and a count of its mountings, to tell a tab kept from one mounted anew. */
function stateful(title: string) {
  let mounted = 0
  const page: Component = {
    setup() {
      mounted += 1
      const typed = ref('')
      return () => [
        h('h1', title),
        h('input', {
          value: typed.value,
          onInput: (event: Event) => (typed.value = (event.target as HTMLInputElement).value),
        }),
      ]
    },
  }
  return { page, mounts: () => mounted }
}

const json = (body: unknown): Recorded => ({ status: 200, type: 'application/json', body })

/** The instrument's status as the server says it: degraded by the clock. */
const STATUS = {
  level: 'degraded',
  subsystems: [
    { name: 'camera', level: 'ok', reasons: [] },
    { name: 'wsl', level: 'degraded', reasons: ['the wall clock has drifted +4.8 s'] },
  ],
  at: '2026-12-11T09:05:07Z',
}

/** A server with the Things' descriptions, the status, and jobs `listed`, newest first, none active. */
function server(listed: Job[]) {
  return answering((request) => {
    const path = new URL(request.url).pathname
    if (path === '/thing_descriptions/') return json(things.descriptions)
    if (path === '/status/status') return json(STATUS)
    if (path === '/jobs/active') return json([])
    if (path === '/jobs/list')
      return { ...json({ ...answers.completed.body, output: listed }), status: 201 }
    return answers.notFound
  }).api
}

/** The app's routes at `path`, on a connection the test sets, attached to the document. */
async function shell(
  path: string,
  first: ConnectionState = 'online',
  before?: (router: Router) => void,
  listed: Job[] = [],
) {
  const state = shallowRef<ConnectionState>(first)
  const restarting = shallowRef(false)
  const fake = fakeSockets()
  const router = createAppRouter(createMemoryHistory())
  const pinia = createPinia()
  before?.(router)
  const wrapper = mount(defineComponent({ render: () => h(RouterView) }), {
    global: {
      plugins: [router, createStrings(), pinia],
      provide: {
        [CONNECTION as symbol]: { state, start: () => undefined, restarting },
        [API as symbol]: server(listed),
        [SOCKETS as symbol]: fake.sockets,
        [PREVIEWS as symbol]: fakePreviews().previews,
      },
    },
    attachTo: document.body,
  })
  await router.push(path)
  await vi.waitFor(() => {
    if (wrapper.find('main h1').exists()) return
    throw new Error('the tab is still loading')
  })
  const heading = () => wrapper.find('main h1')
  const alert = () => wrapper.find('[role="alert"]')
  return { wrapper, router, pinia, state, restarting, fake, heading, alert }
}

/** Presses a key where `on` is, as the keyboard would. */
function press(on: Element, key: string, more: KeyboardEventInit = {}) {
  const pressed = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })
  on.dispatchEvent(pressed)
  return pressed
}

// The window's title is the host's: its name, as the shell gives it.
vi.mock('../host/title', () => ({ nameWindow: vi.fn() }))

afterEach(() => vi.useRealTimers())

describe('the shell', () => {
  it('opens Control at #/, and each tab at its address: marked, headed, the window named', async () => {
    const { wrapper, router, heading } = await shell('/')
    expect(router.currentRoute.value.fullPath).toBe('/control')
    for (const tab of TABS) {
      await router.push(`/${tab.name}`)
      await vi.waitFor(() => expect(heading().text()).toBe(en.tabs[tab.name].title))
      expect(wrapper.get('nav [aria-current="page"]').text()).toBe(en.tabs[tab.name].label)
      expect(nameWindow).toHaveBeenLastCalledWith(`${en.tabs[tab.name].title} · Tetera`)
      // The working tabs have a control pane, the instrument's own none.
      expect(wrapper.find('.pane').exists(), tab.name).toBe(tab.place === 'top')
    }
    expect(wrapper.findAll('nav a').map((link) => link.text())).toEqual(
      TABS.map((tab) => en.tabs[tab.name].label),
    )
    expect(wrapper.get('[role="status"]').text()).toBe('The server: Online')
  })

  it('opens the Gallery at a dataset’s address too, its own link going back to the tab’s', async () => {
    const { wrapper, router, heading } = await shell('/gallery/0198c5d2')
    expect(heading().text()).toBe(en.tabs.gallery.title)
    expect(router.currentRoute.value.params).toEqual({ dataset: '0198c5d2' })
    const current = wrapper.get('nav [aria-current="page"]')
    expect([current.text(), current.attributes('href')]).toEqual([
      en.tabs.gallery.label,
      '/gallery',
    ])
  })

  it("moves the focus to the tab's heading after a change of tab, but not as the app opens", async () => {
    const { router, heading } = await shell('/control')
    expect(document.activeElement).toBe(document.body)
    await router.push('/scan')
    await vi.waitFor(() => expect(heading().text()).toBe(en.tabs.scan.title))
    expect(document.activeElement).toBe(heading().element)
    expect(heading().attributes('tabindex')).toBe('-1')
  })

  it('opens the tabs with the digits 1 to 8, but not in a field, a list or a dialog, nor with a modifier', async () => {
    const { wrapper, router } = await shell('/control')
    for (const [index, tab] of TABS.entries()) {
      const pressed = press(document.body, String(index + 1))
      await flushPromises()
      expect(router.currentRoute.value.name).toBe(tab.name)
      expect(pressed.defaultPrevented).toBe(true)
    }
    // Power is the eighth; none is the ninth, nor a digit typed elsewhere.
    const elsewhere = document.createElement('div')
    elsewhere.innerHTML =
      '<input><textarea></textarea><select></select><p contenteditable="true"></p><ul role="listbox"><li></li></ul><div role="dialog"><button></button></div>'
    document.body.append(elsewhere)
    try {
      for (const target of elsewhere.querySelectorAll('input, textarea, select, p, li, button')) {
        expect(press(target, '1').defaultPrevented, target.tagName).toBe(false)
      }
      for (const [key, more] of [
        ['9', {}],
        ['0', {}],
        ['1', { altKey: true }],
        ['1', { ctrlKey: true }],
        ['1', { metaKey: true }],
        ['1', { repeat: true }],
      ] as const) {
        expect(
          press(document.body, key, more).defaultPrevented,
          `${key} ${JSON.stringify(more)}`,
        ).toBe(false)
      }
      const handled = new KeyboardEvent('keydown', { key: '1', bubbles: true, cancelable: true })
      handled.preventDefault()
      document.body.dispatchEvent(handled)
      await flushPromises()
      expect(router.currentRoute.value.name).toBe('power')
    } finally {
      elsewhere.remove()
    }
    // And once the shell is gone, the digits are no longer its.
    wrapper.unmount()
    expect(press(document.body, '1').defaultPrevented).toBe(false)
  })

  it("skips to the content: the tab's heading", async () => {
    const { wrapper, heading } = await shell('/settings')
    const skip = wrapper.get('button.skip')
    expect(skip.text()).toBe(en.shell.skip)
    expect(wrapper.element.querySelector('button, a')).toBe(skip.element)
    await skip.trigger('click')
    expect(document.activeElement).toBe(heading().element)
  })

  it('puts the page without a server over the tab after 2 s, and gives back the tab as it was', async () => {
    const control = stateful('Kept')
    const { wrapper, state, heading } = await shell('/control', 'online', (router) =>
      replace(router, 'control', async () => control.page),
    )
    await wrapper.get('main input').setValue('typed')
    vi.useFakeTimers()
    state.value = 'lost'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER - 1)
    await nextTick()
    expect(heading().text()).toBe('Kept')
    vi.advanceTimersByTime(1)
    await nextTick()
    expect(heading().text()).toBe(en.shell.away.title)
    expect(wrapper.get('main').text()).toContain(en.shell.away.lost)
    expect(wrapper.get('main input').isVisible()).toBe(false)
    expect(wrapper.get('[role="status"]').text()).toBe('The server: Lost')
    state.value = 'online'
    await nextTick()
    expect(heading().text()).toBe('Kept')
    expect(wrapper.get('main input').isVisible()).toBe(true)
    expect((wrapper.get('main input').element as HTMLInputElement).value).toBe('typed')
    expect(control.mounts()).toBe(1)
  })

  it('says the server is restarting while it is away for a restart the app asked for', async () => {
    const { state, restarting, heading, wrapper } = await shell('/control')
    vi.useFakeTimers()
    state.value = 'lost'
    restarting.value = true
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER)
    await nextTick()
    expect(heading().text()).toBe(en.shell.away.restartingTitle)
    expect(wrapper.get('main').text()).toContain(en.shell.away.restarting)
    expect(wrapper.get('main').text()).not.toContain(en.shell.away.lost)
    expect(wrapper.get('[role="status"]').text()).toBe('The server: Restarting')
    restarting.value = false
    await nextTick()
    expect(heading().text()).toBe(en.shell.away.title)
    expect(wrapper.get('main').text()).toContain(en.shell.away.lost)
  })

  it("puts the focus on the page's heading, not the hidden tab's, while the server is away", async () => {
    const { wrapper, router, state, heading } = await shell('/control')
    await TABS.find((tab) => tab.name === 'scan')!.page()
    vi.useFakeTimers()
    state.value = 'lost'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER)
    await nextTick()
    await router.push('/scan')
    await flushPromises()
    expect(router.currentRoute.value.name).toBe('scan')
    expect(document.activeElement).toBe(heading().element)
    expect(heading().text()).toBe(en.shell.away.title)
    ;(document.activeElement as HTMLElement).blur()
    await wrapper.get('button.skip').trigger('click')
    expect(document.activeElement?.textContent).toBe(en.shell.away.title)
  })

  it('waits 2 s at the start for the first answer, and says that none came', async () => {
    // Loaded before, the page is opened at once: Vitest's `waitFor` moves faked time on.
    await TABS.find((tab) => tab.name === 'about')!.page()
    vi.useFakeTimers()
    const started = Date.now()
    const { wrapper, heading } = await shell('/about', 'waiting')
    const taken = Date.now() - started
    expect(taken).toBeLessThan(AWAY_AFTER / 2)
    vi.advanceTimersByTime(AWAY_AFTER - 1 - taken)
    await nextTick()
    expect(heading().text()).toBe(en.tabs.about.title)
    vi.advanceTimersByTime(1)
    await nextTick()
    expect(heading().text()).toBe(en.shell.away.title)
    expect(wrapper.get('main').text()).toContain(en.shell.away.waiting)
  })

  it("asks again for a tab whose page couldn't load while the server was away, once it is back", async () => {
    let away = true
    let asked = 0
    const control = stateful('Kept')
    const { wrapper, router, state, heading, alert } = await shell(
      '/control',
      'online',
      (router) => {
        replace(router, 'control', async () => control.page)
        replace(router, 'gallery', () => {
          asked += 1
          return away
            ? Promise.reject(new Error('Failed to fetch dynamically imported module'))
            : Promise.resolve(stateful('The gallery').page)
        })
      },
    )
    state.value = 'lost'
    await wrapper.get('nav a[href="/gallery"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.name).toBe('control')
    expect(alert().text()).toContain(
      `${en.tabs.gallery.title} couldn't be loaded: Failed to fetch dynamically imported module`,
    )
    expect(wrapper.get('main input').isVisible()).toBe(false)
    away = false
    state.value = 'online'
    await vi.waitFor(() => expect(heading().text()).toBe('The gallery'))
    expect(router.currentRoute.value.name).toBe('gallery')
    expect(alert().exists()).toBe(false)
    expect(asked).toBe(2)
  })

  it("tries a page that couldn't load again when asked, and forgets it once another tab is chosen", async () => {
    let asked = 0
    const { wrapper, router, heading, alert } = await shell('/control', 'online', (router) =>
      replace(router, 'gallery', () => {
        asked += 1
        return Promise.reject(new Error('gone'))
      }),
    )
    router.push('/gallery').catch(() => undefined)
    await flushPromises()
    expect(alert().text()).toContain(`${en.tabs.gallery.title} couldn't be loaded: gone`)
    await alert().get('button').trigger('click')
    await flushPromises()
    expect(asked).toBe(2)
    expect(alert().exists()).toBe(true)
    // The tab shown before, chosen again, is back.
    await wrapper.get('nav a[href="/control"]').trigger('click')
    await flushPromises()
    expect(alert().exists()).toBe(false)
    expect(heading().text()).toBe(en.tabs.control.title)
    await wrapper.get('nav a[href="/scan"]').trigger('click')
    await vi.waitFor(() => expect(heading().text()).toBe(en.tabs.scan.title))
    expect(asked).toBe(2)
  })

  it('stops a tab that throws there, said with its name, and the next tab is whole', async () => {
    const broken: Component = {
      render: () =>
        h(
          'p',
          [0].map(() => {
            throw new Error('broken on purpose')
          }),
        ),
    }
    const { wrapper, router, heading, alert } = await shell('/control', 'online', (router) =>
      replace(router, 'scan', async () => broken),
    )
    await router.push('/scan')
    await flushPromises()
    expect(alert().text()).toContain(
      `Something went wrong in ${en.tabs.scan.title}: broken on purpose`,
    )
    await router.push('/workspace')
    await vi.waitFor(() => expect(heading().text()).toBe(en.tabs.workspace.title))
    expect(alert().exists()).toBe(false)
    expect(wrapper.find('nav [aria-current="page"]').text()).toBe(en.tabs.workspace.label)
  })

  it("shows the instrument's level at the rail's foot, and opens the status beside the rail", async () => {
    const { wrapper } = await shell('/control')
    const indicator = () => wrapper.get('nav .status-indicator')
    await vi.waitFor(() => expect(indicator().attributes('data-level')).toBe('degraded'))
    expect(indicator().text()).toContain(en.status.levels.degraded)
    expect(indicator().attributes('aria-expanded')).toBe('false')
    await indicator().trigger('click')
    const panel = wrapper.get('#status-panel')
    expect(indicator().attributes('aria-expanded')).toBe('true')
    expect(indicator().attributes('aria-controls')).toBe('status-panel')
    expect(document.activeElement).toBe(panel.get('h2').element)
    expect(panel.get('[data-subsystem="wsl"]').text()).toContain('the wall clock has drifted')
    expect(panel.findAll('h3').map((h) => h.text())).toEqual([
      en.status.instrument,
      en.jobs.title,
      en.history.title,
    ])
    // The tab stays as it was, beside it.
    expect(wrapper.get('main h1').text()).toBe(en.tabs.control.title)
  })

  it('closes the status by Escape, by its button, or by the indicator, the focus back on it', async () => {
    const { wrapper } = await shell('/control')
    const indicator = () => wrapper.get('nav .status-indicator')
    const panel = () => wrapper.find('#status-panel')
    for (const close of [
      () => expect(press(panel().get('h2').element, 'Escape').defaultPrevented).toBe(true),
      () => (panel().get(`button[aria-label="${en.status.close}"]`).element as HTMLElement).click(),
      () => (indicator().element as HTMLElement).click(),
    ]) {
      await indicator().trigger('click')
      expect(panel().exists()).toBe(true)
      close()
      await nextTick()
      expect(panel().exists()).toBe(false)
      expect(document.activeElement).toBe(indicator().element)
    }
    // An Escape something in it has handled leaves it open.
    await indicator().trigger('click')
    panel().element.addEventListener('keydown', (event) => event.preventDefault(), {
      capture: true,
    })
    press(panel().get('h2').element, 'Escape')
    await nextTick()
    expect(panel().exists()).toBe(true)
  })

  it('counts the notices not yet read, and reads them as the status opens, and while it is', async () => {
    const { wrapper, pinia } = await shell('/control')
    const notices = useNotices(pinia)
    const indicator = () => wrapper.get('nav .status-indicator')
    const count = () => wrapper.find('nav .unread')
    expect(count().exists()).toBe(false)
    notices.raise('info', 'one')
    notices.raise('warning', 'two')
    await nextTick()
    expect(count().text()).toBe('2')
    expect(indicator().attributes('aria-label')).toMatch(/, 2 new notices$/)
    await indicator().trigger('click')
    expect(count().exists()).toBe(false)
    expect(wrapper.get('#status-panel ol').text()).toContain('two')
    notices.raise('success', 'three')
    await nextTick()
    expect(count().exists()).toBe(false)
    await indicator().trigger('click')
    notices.raise('failure', 'four')
    await nextTick()
    expect(count().text()).toBe('1')
  })

  it("raises a job's end while the status is closed, once, and none that ended before", async () => {
    const listed = [job({ state: 'succeeded', name: 'capture' })]
    const { wrapper, pinia, fake } = await shell('/control', 'online', undefined, listed)
    await vi.waitFor(() => expect(useJobs(pinia).ended).toHaveLength(1))
    fake.last('jobs').open()
    const ended = job({ state: 'succeeded', name: 'workflow', kind: 'compute' })
    listed.unshift(ended)
    for (let told = 0; told < 2; told += 1) {
      fake.last('jobs').tell(eventOf('changed', ended))
      await vi.waitFor(() => expect(useJobs(pinia).ended).toHaveLength(2))
    }
    await useJobs(pinia).readEnded()
    expect(useNotices(pinia).history.map((n) => [n.level, n.text])).toEqual([
      ['success', 'The job workflow is done.'],
    ])
    expect(wrapper.find('#status-panel').exists()).toBe(false)
    expect(wrapper.get('nav .unread').text()).toBe('1')
  })
})
