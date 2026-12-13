// The Gallery tab (P4.08a′) over a server by hand: the projects, the chosen one's datasets as cards,
// read again after each change and never patched; an answer out of order let go; searched, sorted,
// and moved along by keyboard; a project made; a dataset opened at its address, and come back from.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { datasetOf, galleryWorld, projectOf } from '../../../test/gallery'
import { eventOf } from '../../../test/sockets'
import Button from '../../ui/Button.vue'
import Dialog from '../../ui/Dialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import GalleryTab from './GalleryTab.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        datasets: {
          noProjects: 'no projects',
          count: '{n} in all',
          kinds: { capture: 'Capture', scan: 'Scan' },
          frames: '{n} frames',
          reading: 'reading',
          empty: 'empty',
          matching: '{n} of {of}',
          noMatch: 'no match',
          unread: 'unread: {why}',
          again: 'again',
          opening: 'opening',
          unopened: 'unopened: {why}',
          back: 'back to {project}',
          backToAll: 'back',
        },
        newProject: { open: 'new', make: 'make' },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

/** The tab at `path` over a server by hand, its socket open. */
async function tab(
  world = galleryWorld('liver', 'skin'),
  path = '/gallery',
  pinia = createPinia(),
) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/gallery/:dataset?', name: 'gallery', component: GalleryTab }],
  })
  await router.push(path)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    global: { plugins: [strings(), pinia, router], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.fake.last('datasets').open()
  await flushPromises()
  const cards = () => shown.findAll<HTMLElement>('a[data-dataset]')
  const names = () => cards().map((card) => card.get('strong').text())
  const said = () => shown.get('.datasets [role="status"]').text()
  const projects = () => shown.findAll('[data-project]')
  const chosen = () => shown.findAll('[data-project][aria-current]').map((one) => one.text())
  const choose = async (name: string) => {
    await shown.get(`[data-project="id-${name}"]`).trigger('click')
    await flushPromises()
  }
  const tell = async (...told: Parameters<typeof world.tell>) => {
    world.tell(...told)
    await flushPromises()
  }
  /** Presses `key` at the card in the focus: the name of the one it leaves there. */
  const press = async (key: string, more: KeyboardEventInit = {}) => {
    const pressed = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more })
    document.activeElement!.dispatchEvent(pressed)
    await flushPromises()
    return [document.activeElement!.querySelector('strong')?.textContent, pressed.defaultPrevented]
  }
  const button = (label: string) =>
    shown.findAllComponents(Button).find((b) => b.props('label') === label)!
  const go = async (to: string) => {
    await router.push(to)
    await flushPromises()
  }
  const page = { cards, names, said, projects, chosen, choose, tell, press, button, go }
  return { ...world, ...page, shown, router, pinia }
}

/** A server with three in liver, the newest first, and one in skin. */
function three() {
  const world = galleryWorld('liver', 'skin')
  world.world.datasets = [
    datasetOf('liver', 'b', { kind: 'scan', frames: 12, bytes: 3_000 }),
    datasetOf('liver', 'c', { bytes: 1_000 }),
    datasetOf('liver', 'a', { bytes: 2_000 }),
    datasetOf('skin', 'd'),
  ]
  return world
}

/** Lays the cards out three to a row, as happy-dom lays nothing out. */
function inThrees() {
  return vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    const all = [...document.querySelectorAll('a[data-dataset]')]
    return 100 * Math.floor(all.indexOf(this) / 3)
  })
}

describe('the Gallery', () => {
  it('shows the projects with their counts, and the first one’s datasets as cards', async () => {
    const { projects, chosen, cards, names, said } = await tab(three())
    expect(projects().map((one) => one.text())).toEqual(['liver3 in all', 'skin1 in all'])
    expect(chosen()).toEqual(['liver3 in all'])
    expect(names()).toEqual(['b', 'c', 'a'])
    expect(said()).toBe('3 in all')
    const [first] = cards()
    expect(first!.attributes('href')).toBe('#/gallery/id-b')
    expect(first!.get('img').attributes()).toMatchObject({
      src: '/api/v1/datasets/id-b/thumbnail.jpg',
      alt: '',
      loading: 'lazy',
    })
    expect(first!.text()).toContain('Scan, 12 frames')
    expect(first!.text()).toContain('2.93 KiB')
    expect(first!.get('time').attributes('datetime')).toBe('2026-12-12T18:05:07Z')
  })

  it('shows the icon in place of a thumbnail it can’t have', async () => {
    const { cards } = await tab(three())
    await cards()[0]!.get('img').trigger('error')
    expect(cards().map((card) => card.find('img').exists())).toEqual([false, true, true])
    expect(cards()[0]!.find('.thumbnail svg').exists()).toBe(true)
  })

  it('shows another project as it is chosen, kept as the tab is left and come back to', async () => {
    const world = three()
    const { choose, names, chosen, shown, pinia } = await tab(world)
    await choose('skin')
    expect(names()).toEqual(['d'])
    expect(chosen()).toEqual(['skin1 in all'])
    shown.unmount()
    const again = await tab(world, '/gallery', pinia)
    expect(again.names()).toEqual(['d'])
  })

  it('says what to do with no project, and with nothing in one', async () => {
    const none = await tab(galleryWorld())
    expect(none.shown.text()).toContain('no projects')
    expect(none.shown.find('.datasets').exists()).toBe(false)
    none.shown.unmount()
    const { said, shown } = await tab()
    expect(said()).toBe('empty')
    expect(shown.find('[data-field="search"]').exists()).toBe(false)
  })

  it('holds the cards’ places while they are read, as many as the project has', async () => {
    const world = three()
    world.world.holding = true
    const { shown, said, release, names } = await tab(world)
    expect(shown.findAll('[data-places] li')).toHaveLength(3)
    expect(said()).toBe('reading')
    release('liver')
    await flushPromises()
    expect(shown.find('[data-places]').exists()).toBe(false)
    expect(names()).toHaveLength(3)
  })

  it('holds no more places than a window shows, and says a kind it doesn’t know as it is', async () => {
    const world = galleryWorld('liver')
    world.world.holding = true
    world.world.datasets = Array.from({ length: 30 }, (_, i) =>
      datasetOf('liver', `n${i}`, { kind: 'org.example.spiral' }),
    )
    const { shown, release, cards } = await tab(world)
    expect(shown.findAll('[data-places] li')).toHaveLength(24)
    release('liver')
    await flushPromises()
    expect(cards()[0]!.get('strong + span').text()).toMatch(/^org\.example\.spiral, 1 frames/)
  })
})

describe('the Gallery kept current', () => {
  it('reads the list again after each change told, whatever the change says', async () => {
    const { world, tell, names, projects } = await tab(three())
    const made = datasetOf('liver', 'e')
    world.datasets = [made, ...world.datasets]
    await tell('made', made)
    expect(names()).toEqual(['e', 'b', 'c', 'a'])
    expect(projects()[0]!.text()).toBe('liver4 in all')
    // One renamed and one deleted, and the second's event alone told: both are seen.
    world.datasets = world.datasets.filter(({ name }) => name !== 'b')
    world.datasets[0] = { ...made, name: 'e2' }
    await tell('renamed', made)
    expect(names()).toEqual(['e2', 'c', 'a'])
  })

  it('reads it again as the count changes, though no event told of it', async () => {
    const { world, names } = await tab(three())
    world.datasets = [datasetOf('liver', 'e'), ...world.datasets]
    await vi.advanceTimersByTimeAsync(9_000)
    expect(names()).toHaveLength(3)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(names()).toEqual(['e', 'b', 'c', 'a'])
  })

  it('reads it once more after a burst told while it is read', async () => {
    const { world, tell, names, lists, release } = await tab(three())
    world.holding = true
    const before = lists().length
    for (const name of ['e', 'f', 'g']) {
      const made = datasetOf('liver', name)
      world.datasets = [made, ...world.datasets]
      await tell('made', made)
    }
    expect(lists().length - before).toBe(1)
    release('liver')
    await flushPromises()
    expect(lists().length - before).toBe(2)
    release('liver')
    await flushPromises()
    expect(names()).toEqual(['g', 'f', 'e', 'b', 'c', 'a'])
    expect(lists().length - before).toBe(2)
  })

  it('stops reading a project left meanwhile, and lets go its answer', async () => {
    const world = three()
    world.world.holding = true
    const { choose, names, release, signals } = await tab(world)
    await choose('skin')
    expect(signals.map(({ aborted }) => aborted)).toEqual([true, false])
    release('skin')
    await flushPromises()
    expect(names()).toEqual(['d'])
    release('liver')
    await flushPromises()
    expect(names()).toEqual(['d'])
  })

  it('shows nothing of the project left, nor says that its read was stopped', async () => {
    const { world, choose, names, shown, release } = await tab(three())
    Object.assign(world, { holding: true, heeds: true })
    await choose('skin')
    expect(names()).toEqual([])
    expect(shown.findAll('[data-places] li')).toHaveLength(1)
    await choose('liver')
    expect(names()).toEqual(['b', 'c', 'a'])
    await choose('skin')
    expect(shown.find('.datasets [role="alert"]').exists()).toBe(false)
    await choose('liver')
    release('liver')
    await flushPromises()
    expect(names()).toEqual(['b', 'c', 'a'])
  })

  it('reads nothing once the tab is left', async () => {
    const { world, shown, lists, signals, fake } = await tab(three())
    world.holding = true
    world.datasets = world.datasets.slice(1)
    fake.last('datasets').tell(eventOf('changed', {}))
    await flushPromises()
    const before = lists().length
    shown.unmount()
    expect(signals.at(-1)!.aborted).toBe(true)
    expect(fake.last('datasets').closedBy).toBeDefined()
    await vi.advanceTimersByTimeAsync(20_000)
    expect(lists()).toHaveLength(before)
  })

  it('follows its project as it is renamed, and goes to the first as it is deleted', async () => {
    const { world, choose, tell, names, chosen } = await tab(three())
    await choose('skin')
    const [, , , d] = world.datasets
    world.projects[1] = projectOf('epidermis', 'id-skin')
    world.datasets[3] = { ...d!, project: 'epidermis' }
    await tell('renamed', world.datasets[3])
    await vi.advanceTimersByTimeAsync(250)
    expect(chosen()).toEqual(['epidermis1 in all'])
    expect(names()).toEqual(['d'])
    world.projects.pop()
    await tell('deleted', d!)
    await vi.advanceTimersByTimeAsync(250)
    expect(chosen()).toEqual(['liver3 in all'])
    expect(names()).toEqual(['b', 'c', 'a'])
  })

  it('says why the list can’t be read, its cards kept, until it can', async () => {
    const { world, tell, shown, names, button, state } = await tab(three())
    const unread = () => shown.find('.datasets [role="alert"]')
    world.refuses['/datasets/list'] = 'internal: no disk'
    await tell('files', world.datasets[0]!)
    expect(unread().text()).toContain('unread: internal: no disk')
    expect(names()).toHaveLength(3)
    world.refuses = {}
    await button('again').trigger('click')
    await flushPromises()
    expect(unread().exists()).toBe(false)
    // The server lost and back.
    world.datasets = [datasetOf('liver', 'e'), ...world.datasets.slice(1)]
    state.value = 'lost'
    await flushPromises()
    expect(names()).toHaveLength(3)
    state.value = 'online'
    await flushPromises()
    expect(names()).toEqual(['e', 'c', 'a'])
  })

  it('says why a first list can’t be read, and neither that it is read nor its places', async () => {
    const world = three()
    world.world.refuses['/datasets/list'] = 'internal: no disk'
    const { shown, said } = await tab(world)
    expect(shown.get('.datasets [role="alert"]').text()).toContain('internal: no disk')
    expect(said()).toBe('')
    expect(shown.find('[data-places]').exists()).toBe(false)
  })
})

describe('the Gallery searched and sorted', () => {
  it('shows those that match, and says how many, kept as the tab is left', async () => {
    const world = three()
    const { shown, names, said, pinia } = await tab(world)
    const search = (text: string) => shown.getComponent(TextField).setValue(text)
    await search('capture')
    expect(names()).toEqual(['c', 'a'])
    expect(said()).toBe('2 of 3')
    await search('zzz')
    expect(names()).toEqual([])
    expect(said()).toBe('no match')
    await search('scan')
    shown.getComponent(Select).vm.$emit('update:modelValue', 'name')
    shown.unmount()
    const again = await tab(world, '/gallery', pinia)
    expect(again.names()).toEqual(['b'])
    await again.shown.getComponent(TextField).setValue('')
    expect(again.names()).toEqual(['a', 'b', 'c'])
  })
})

describe('the cards by keyboard', () => {
  it('are one stop for Tab, moved along by the arrows, Home and End', async () => {
    const laid = inThrees()
    const world = three()
    world.world.datasets = ['1', '2', '3', '4', '5'].map((name) => datasetOf('liver', name))
    const { cards, press, names } = await tab(world)
    const stops = () =>
      cards().flatMap((card, i) => (card.attributes('tabindex') === '0' ? [names()[i]] : []))
    expect(stops()).toEqual(['1'])
    cards()[0]!.element.focus()
    expect(await press('ArrowRight')).toEqual(['2', true])
    expect(await press('ArrowDown')).toEqual(['5', true])
    expect(stops()).toEqual(['5'])
    expect(await press('ArrowUp')).toEqual(['2', true])
    expect(await press('End')).toEqual(['5', true])
    expect(await press('Home')).toEqual(['1', true])
    // The browser's own, and no move.
    expect(await press('ArrowRight', { altKey: true })).toEqual(['1', false])
    expect(await press('ArrowRight', { ctrlKey: true })).toEqual(['1', false])
    expect(await press('Enter')).toEqual(['1', false])
    laid.mockRestore()
  })

  it('in one row, go up and down nowhere', async () => {
    const { cards, press } = await tab(three())
    cards()[1]!.element.focus()
    expect(await press('ArrowDown')).toEqual(['c', true])
    expect(await press('ArrowUp')).toEqual(['c', true])
  })

  it('pass the focus on as the card that has it goes, and to the list from the last', async () => {
    const { world, tell, cards, shown } = await tab(three())
    const focused = () => document.activeElement?.getAttribute('data-dataset')
    cards()[2]!.element.focus()
    const [b, c, a, d] = world.datasets
    // One made before it: the focus stays on its card.
    world.datasets = [datasetOf('liver', 'e'), b!, c!, a!, d!]
    await tell('made', a!)
    expect(focused()).toBe('id-a')
    world.datasets = [b!, c!, d!]
    await tell('deleted', a!)
    expect(focused()).toBe('id-c')
    world.datasets = [c!, d!]
    await tell('deleted', b!)
    expect(focused()).toBe('id-c')
    world.datasets = [d!]
    await tell('deleted', c!)
    expect(document.activeElement).toBe(shown.get('ul.cards').element)
  })
})

describe('a project made in the Gallery', () => {
  it('is chosen; a name refused, refused at the field', async () => {
    const { world, button, shown, chosen } = await tab()
    world.refuses['/datasets/create_project'] = 'invalid_argument: a name'
    await button('new').trigger('click')
    await flushPromises()
    const name = () => shown.getComponent(Dialog).getComponent(TextField)
    await name().setValue('kidney')
    await name().trigger('keydown', { key: 'Enter' })
    await flushPromises()
    const error = () => document.querySelector('[data-field="newProject"] .error')?.textContent
    expect(error()).toContain('a name')
    world.refuses = {}
    await button('make').trigger('click')
    await flushPromises()
    expect(shown.getComponent(Dialog).props('open')).toBe(false)
    expect(chosen()).toEqual(['kidney0 in all'])
  })
})

describe('a dataset at its address', () => {
  it('is opened, its project chosen, and come back from to its card', async () => {
    const { go, shown, chosen, cards, names } = await tab(three())
    cards()[1]!.element.focus()
    await go('/gallery/id-c')
    const open = () => shown.get('[data-open]')
    expect(document.activeElement).toBe(open().element)
    expect(open().get('h2').text()).toBe('c')
    expect(open().attributes()).toMatchObject({ 'aria-label': 'c', 'aria-busy': 'false' })
    expect(open().get('img').attributes('src')).toBe('/api/v1/datasets/id-c/thumbnail.jpg')
    expect(open().get('a').text()).toBe('back to liver')
    expect(shown.get('.datasets').isVisible()).toBe(false)
    await go('/gallery')
    expect(shown.find('[data-open]').exists()).toBe(false)
    expect(document.activeElement).toBe(cards()[1]!.element)
    // Another project's, by a link from another tab: its project is chosen, the focus let be.
    ;(document.activeElement as HTMLElement).blur()
    await go('/gallery/id-d')
    expect(chosen()).toEqual(['skin1 in all'])
    expect(document.activeElement).toBe(document.body)
    await go('/gallery')
    expect(names()).toEqual(['d'])
  })

  it('opened before the projects are read, chooses its own once they are', async () => {
    const world = three()
    const { projects } = world.world
    world.world.projects = []
    const { chosen, shown } = await tab(world, '/gallery/id-d')
    expect(shown.get('[data-open] h2').text()).toBe('d')
    expect(chosen()).toEqual([])
    world.world.projects = projects
    await vi.advanceTimersByTimeAsync(10_000)
    expect(chosen()).toEqual(['skin1 in all'])
  })

  it('left for another before it is read, is let go', async () => {
    const { world, go, shown } = await tab(three())
    const open = () => shown.get('[data-open]')
    let late!: () => void
    world.slow['id-b'] = new Promise((done) => (late = done))
    await go('/gallery/id-c')
    expect(open().get('h2').text()).toBe('c')
    await go('/gallery/id-b')
    expect(open().find('h2').exists()).toBe(false)
    expect(open().attributes('aria-label')).toBe('opening')
    await go('/gallery/id-x')
    expect(open().get('[role="alert"]').text()).toContain('no dataset id-x')
    await go('/gallery/id-b')
    expect(open().find('[role="alert"]').exists()).toBe(false)
    world.heeds = true
    await go('/gallery/id-c')
    await go('/gallery/id-b')
    await go('/gallery/id-d')
    expect(open().find('[role="alert"]').exists()).toBe(false)
    late()
    await flushPromises()
    expect(open().get('h2').text()).toBe('d')
    expect(open().find('[role="alert"]').exists()).toBe(false)
  })

  it('leaves the project chosen after it as it is, though the projects are read again', async () => {
    const { choose, chosen } = await tab(three(), '/gallery/id-d')
    expect(chosen()).toEqual(['skin1 in all'])
    await choose('liver')
    await vi.advanceTimersByTimeAsync(10_000)
    expect(chosen()).toEqual(['liver3 in all'])
  })

  it('that isn’t there says so, and another chosen project leaves it', async () => {
    const { shown, choose, router, names } = await tab(three(), '/gallery/id-x')
    const open = shown.get('[data-open]')
    expect(open.get('[role="alert"]').text()).toBe('unopened: not_found: no dataset id-x')
    expect(open.get('a').text()).toBe('back')
    expect(open.attributes('aria-busy')).toBe('false')
    await choose('skin')
    expect(router.currentRoute.value.fullPath).toBe('/gallery')
    expect(names()).toEqual(['d'])
  })
})
