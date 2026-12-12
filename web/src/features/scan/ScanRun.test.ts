// A scan run from the tab (P4.07b): started into its project under its name, or refused, and none
// without a project; followed by what the server tells, its tiles filled, the form waiting and no
// plan asked for; paused, resumed and cancelled; its end, what it made or why it stopped, and the
// plan come back to; one found running, started elsewhere; and the focus kept as its buttons go.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { planOf, scanJob, scanWorld, stepOf } from '../../../test/scan'
import { useNotices } from '../../ui/notices'
import { planesPath, ruler, tilesPath } from './map'
import { useRuns } from './runs'
import ScanTab from './ScanTab.vue'
import { AFTER, useScan } from './store'

const each = (tile: string, plane: string) => ({ tile, plane })
const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        scan: {
          start: 'start',
          needsProject: 'which project?',
          run: {
            queued: 'waits',
            running: 'scanning',
            pausing: 'pausing',
            paused: 'paused',
            cancelling: 'cancelling',
            cancelled: 'cancelled',
            failed: each('tile {at} of {n}: {why}', 'plane {at} of {n}: {why}'),
            done: each(
              'one tile | {n} tiles in {time}, {name} in {project}',
              'one plane | {n} planes in {time}, {name} in {project}',
            ),
            at: each('tile {at} of {n}, {left} left', 'plane {at} of {n}, {left} left'),
            kept: each('no tile | one tile | {taken} of {of} tiles', 'no plane | one | {taken}'),
            lost: 'nothing',
            pause: 'pause',
            resume: 'resume',
            cancel: 'cancel',
            open: 'open',
            clear: 'back',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const AREA = { kind: 'snake', x0: 2_000, y0: 2_000, x1: 2_200, y1: 2_060, overlap: 0.1 } as const
const RANGE = { kind: 'z_range', from: 1_002, to: 1_004, step: 1 } as const
const plan = planOf(AREA, [3, 2], 12)
type World = ReturnType<typeof scanWorld>

beforeEach(() => {
  vi.useFakeTimers()
  vi.setSystemTime(new Date(2026, 11, 12, 18, 5, 7))
})
afterEach(() => void vi.useRealTimers())

/** The tab with `plan` planned, its project chosen unless told, its sockets open. */
async function tab(world: World = scanWorld(), project = 'liver', made = plan) {
  world.world.plan = () => made
  const pinia = createPinia()
  const global = { plugins: [strings(), pinia], provide: world.provide }
  const shown = mount(ScanTab, { global, attachTo: document.body })
  await flushPromises()
  const things = ['stage', 'camera', 'objective', 'scan', 'jobs']
  for (const thing of things) world.fake.last(thing).open()
  useScan(pinia).form.project = project
  await vi.advanceTimersByTimeAsync(AFTER)
  const button = (label: string) => shown.findAll('button').find((b) => b.text() === label)
  const press = async (label: string) => {
    await button(label)!.trigger('click')
    await flushPromises()
  }
  const run = () => shown.find('[data-run]')
  const state = () => (run().exists() ? run().attributes('data-run') : undefined)
  const said = () => shown.get('[data-run] [role="status"]').text()
  const about = () => shown.find('[data-about]')
  /** The server tells the scan's step, or that none runs. */
  const step = async (...told: Parameters<typeof stepOf> | [null]) => {
    world.tell('scan', 'running', told[0] === null ? null : stepOf(...told))
    await flushPromises()
  }
  /** The scan's job ends, as `given`. */
  const end = async (given: Parameters<typeof scanJob>[0]) => {
    world.world.job = scanJob(given)
    await step(null)
    world.tell('jobs', 'active', [])
    await flushPromises()
  }
  const filled = () => shown.get('[data-taken]').attributes('d')
  const mark = () => shown.find('[data-mark]')
  const calls = (path: string) => world.asked.filter((call) => call === `POST ${path}`).length
  return {
    ...{ ...world, shown, pinia, button, press, run, state, said, about, step, end },
    ...{ filled, mark, calls },
  }
}

describe('a scan started', () => {
  it('goes into its project under its name, as the form has it, and is followed', async () => {
    const { shown, pinia, started, press, state, said, about, step, filled, mark } = await tab()
    expect(shown.find('.first').exists()).toBe(true)
    useScan(pinia).form.name = '  Slide 4 '
    await press('start')
    expect(started).toEqual([
      expect.objectContaining({ project: 'liver', name: 'Slide 4', settle_ms: 50 }),
    ])
    expect(started[0]).toMatchObject({ pattern: { kind: 'snake' }, autofocus: { at: 'never' } })
    expect([state(), said(), about().exists()]).toEqual(['queued', 'waits', false])
    expect([filled(), mark().attributes('data-mark')]).toEqual(['', 'next'])
    expect(shown.find('.first').exists()).toBe(false)
    await step(plan, 2)
    expect([state(), said(), about().text()]).toEqual([
      'running',
      'scanning',
      'tile 3 of 6, 8 s left',
    ])
    expect(filled()).toBe(tilesPath(plan, 0, 2))
    expect(mark().attributes('d')).toBe(tilesPath(plan, 2, 3))
    await step(plan, null)
    expect(about().text()).toBe('tile 6 of 6, 1 s left')
    expect([filled(), mark().exists()]).toEqual([tilesPath(plan), false])
  })

  it('left without a name, has the date and time', async () => {
    const { pinia, started, press } = await tab()
    useScan(pinia).form.name = '  '
    await press('start')
    expect(started).toEqual([expect.objectContaining({ name: '2026-12-12 18:05:07' })])
  })

  it('needs a project, said at its field, which takes the focus', async () => {
    const { pinia, shown, started, press, run } = await tab(scanWorld(), '')
    const field = () => shown.get('[data-field="project"]').text()
    expect(field()).not.toContain('which project?')
    await press('start')
    expect(started).toEqual([])
    expect(run().exists()).toBe(false)
    expect(field()).toContain('which project?')
    const where = shown.get('.where').element
    expect(where.contains(document.activeElement)).toBe(true)
    useScan(pinia).form.project = 'liver'
    await flushPromises()
    expect(field()).not.toContain('which project?')
    await press('start')
    expect(started).toHaveLength(1)
  })

  it('refused, is told in the server’s words, the plan still there to start', async () => {
    const world = scanWorld()
    world.world.refuses['/scan/scan'] = 'not_found: no project liver'
    const { pinia, press, run, started } = await tab(world)
    await press('start')
    expect(run().exists()).toBe(false)
    expect(useNotices(pinia).open.map((n) => n.text)).toEqual(['not_found: no project liver'])
    world.world.refuses = {}
    await press('start')
    expect(started).toHaveLength(2)
    expect(run().exists()).toBe(true)
  })

  it('over before it is told of, is said so', async () => {
    const { world, press, said } = await tab()
    world.job = scanJob({ state: 'failed', error: 'no disk' })
    await press('start')
    expect(said()).toBe('tile 1 of 6: no disk')
  })

  it('is started once, though the button is pressed twice', async () => {
    const { button, started } = await tab()
    const start = button('start')!
    await Promise.all([start.trigger('click'), start.trigger('click')])
    await flushPromises()
    expect(started).toHaveLength(1)
  })

  it('has the form wait and asks for no plan, until it is put away', async () => {
    const { shown, planned, press, step, end, tell } = await tab()
    const form = shown.get('fieldset.form')
    expect(form.attributes('disabled')).toBeUndefined()
    const before = planned.length
    // With no field to take the focus, the pane takes it, to be scrolled by the keyboard.
    const pane = shown.get('.pane')
    expect(pane.attributes('tabindex')).toBeUndefined()
    await press('start')
    expect(form.attributes('disabled')).toBeDefined()
    expect(pane.attributes('tabindex')).toBe('0')
    await step(plan, 1)
    tell('stage', 'position', { x: 2_100, y: 2_000, z: 1_002 })
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect(planned).toHaveLength(before)
    await end({ state: 'cancelled' })
    await vi.advanceTimersByTimeAsync(AFTER)
    expect(form.attributes('disabled')).toBeUndefined()
    expect(planned).toHaveLength(before + 1)
  })
})

describe('a scan running', () => {
  it('is paused, says so as it holds, and goes on from there', async () => {
    const { press, button, state, said, step, calls } = await tab()
    await press('start')
    await step(plan, 1)
    await press('pause')
    expect([calls('/scan/pause'), calls('/scan/resume')]).toEqual([1, 0])
    // Asked, though the server has told no step since.
    expect([state(), said()]).toEqual(['running', 'pausing'])
    await step(plan, 1, { paused: true })
    expect([state(), said()]).toEqual(['pausing', 'pausing'])
    await step(plan, 2, { paused: true, message: 'paused' })
    expect([state(), said()]).toEqual(['paused', 'paused'])
    expect(button('pause')).toBeUndefined()
    await press('resume')
    expect([calls('/scan/pause'), calls('/scan/resume')]).toEqual([1, 1])
    expect(said()).toBe('scanning')
    await step(plan, 2)
    expect([state(), said()]).toEqual(['running', 'scanning'])
    expect(button('pause')).toBeDefined()
    // Nothing asked lingers: a pause asked elsewhere shows.
    await step(plan, 3, { paused: true, message: 'paused' })
    expect(said()).toBe('paused')
    expect(button('resume')).toBeDefined()
  })

  it('paused here and resumed elsewhere, says it goes on', async () => {
    const { press, said, step } = await tab()
    await press('start')
    await step(plan, 1)
    await press('pause')
    await step(plan, 2, { paused: true, message: 'paused' })
    await step(plan, 2)
    expect(said()).toBe('scanning')
  })

  it('refused a pause, says why and goes on', async () => {
    const { world, pinia, press, said, step } = await tab()
    await press('start')
    await step(plan, 1)
    world.refuses['/scan/pause'] = 'not_found: no scan is running'
    await press('pause')
    expect(useNotices(pinia).open.map((n) => n.text)).toEqual(['not_found: no scan is running'])
    expect(said()).toBe('scanning')
  })

  it('is cancelled, the tiles taken kept', async () => {
    const { press, state, said, about, step, end, calls, filled, mark } = await tab()
    await press('start')
    await step(plan, 3)
    await press('cancel')
    expect(said()).toBe('cancelling')
    await step(plan, 4)
    await press('cancel')
    expect([said(), calls('/jobs/cancel')]).toEqual(['cancelling', 1])
    await end({ state: 'cancelled', error: 'cancelled' })
    expect([state(), said(), about().text()]).toEqual(['cancelled', 'cancelled', '4 of 6 tiles'])
    expect([filled(), mark().exists()]).toEqual([tilesPath(plan, 0, 4), false])
  })

  it('waiting for its turn, can be cancelled, not paused', async () => {
    const { press, button, said, end, about } = await tab()
    await press('start')
    expect(button('pause')).toBeUndefined()
    await press('cancel')
    expect(said()).toBe('cancelling')
    await end({ state: 'cancelled' })
    expect(about().text()).toBe('no tile')
  })

  it('started elsewhere, is found, with its own plan, as the tab opens', async () => {
    const own = planOf(AREA, [4, 2], 16)
    const world = scanWorld()
    world.world.running = own
    const { shown, state, about, step, filled, asked } = await tab(world)
    expect(shown.find('[data-run]').exists()).toBe(false)
    await step(own, 5)
    expect([state(), about().text()]).toEqual(['running', 'tile 6 of 8, 6 s left'])
    expect(filled()).toBe(tilesPath(own, 0, 5))
    await step(own, 6)
    expect(asked.filter((call) => call === 'GET /scan/plan')).toHaveLength(1)
  })

  it('gives way to another’s, its own plan read and nothing asked of it', async () => {
    const [first, second] = [planOf(AREA, [4, 2], 16), planOf(AREA, [5, 1], 10)]
    const { world, press, button, said, about, step } = await tab()
    await press('start')
    await press('cancel')
    let release = (): void => undefined
    world.slow['/scan/plan'] = new Promise((go) => (release = go))
    await step(plan, 0)
    expect(said()).toBe('cancelling')
    world.slow = {}
    world.running = second
    await step(second, 1, { job: 'j2' })
    expect([said(), about().text()]).toEqual(['scanning', 'tile 2 of 5, 8 s left'])
    expect(button('pause')).toBeDefined()
    // The first's plan, late, isn't taken for the second's.
    world.running = first
    release()
    await flushPromises()
    expect(about().text()).toBe('tile 2 of 5, 8 s left')
  })

  it('whose plan can’t be read, is followed without, and asked for again', async () => {
    const own = planOf(AREA, [4, 2], 16)
    const { world, shown, asked, state, about, step } = await tab()
    const read = () => asked.filter((call) => call === 'GET /scan/plan').length
    world.slow['/scan/plan'] = Promise.reject(new TypeError('gone'))
    await step(own, 1)
    expect([state(), about().exists(), read()]).toEqual(['running', false, 1])
    expect(shown.find('[data-taken]').exists()).toBe(false)
    world.slow = {}
    world.running = own
    await step(own, 2)
    expect([about().text(), read()]).toEqual(['tile 3 of 8, 12 s left', 2])
  })
})

describe('the tab come back to', () => {
  it('finds its scan running, and asks for no plan', async () => {
    const { shown, pinia, press, step, planned, provide } = await tab()
    await press('start')
    await step(plan, 3)
    shown.unmount()
    const before = planned.length
    const again = mount(ScanTab, { global: { plugins: [strings(), pinia], provide } })
    await flushPromises()
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect(again.get('[data-run]').attributes('data-run')).toBe('running')
    expect(again.get('[data-about]').text()).toBe('tile 4 of 6, 6 s left')
    expect(planned).toHaveLength(before)
  })

  it('keeps a running scan though its form changes, as when it is first placed', async () => {
    const { pinia, press, step, state, about } = await tab()
    await press('start')
    await step(plan, 2)
    useScan(pinia).form.settle = 80
    await flushPromises()
    expect([state(), about().text()]).toEqual(['running', 'tile 3 of 6, 8 s left'])
    useRuns(pinia).clear()
    expect(state()).toBe('running')
  })
})

describe('a scan over', () => {
  const dataset = { id: 'd1', project: 'liver', name: 'Slide 4' }
  const result = { dataset, plan, tiles: plan.positions, seconds: 61 }

  it('says what it made and where, until it is put away for the plan', async () => {
    const { shown, press, button, state, said, about, step, end, filled } = await tab()
    await press('start')
    await step(plan, 5)
    await end({ state: 'succeeded', result })
    expect([state(), said()]).toEqual(['succeeded', '6 tiles in 1 min 1 s, Slide 4 in liver'])
    expect([about().exists(), filled()]).toEqual([false, tilesPath(plan)])
    expect(shown.get('[data-run] a').attributes('href')).toBe('#/gallery/d1')
    expect([button('pause'), button('cancel')]).toEqual([undefined, undefined])
    await press('back')
    expect(state()).toBeUndefined()
    expect(shown.find('[data-taken]').exists()).toBe(false)
    expect(shown.get('[data-plan]').attributes('data-plan')).not.toBe('waiting')
  })

  it('makes way for the plan as the form is changed, not before', async () => {
    const { pinia, press, state, end } = await tab()
    await press('start')
    await end({ state: 'succeeded', result })
    useScan(pinia).form.name = 'Slide 5'
    await flushPromises()
    expect(state()).toBe('succeeded')
    useScan(pinia).form.settle = 80
    await flushPromises()
    expect(state()).toBeUndefined()
  })

  it('failed, says why at the tile it was at', async () => {
    const { shown, press, state, said, about, step, end, filled, mark } = await tab()
    await press('start')
    await step(plan, 4)
    await end({ state: 'failed', error: 'the stage is in alarm' })
    expect([state(), said()]).toEqual(['failed', 'tile 5 of 6: the stage is in alarm'])
    expect([about().text(), filled()]).toEqual(['4 of 6 tiles', tilesPath(plan, 0, 4)])
    expect(mark().attributes()).toMatchObject({ 'data-mark': 'fault', d: tilesPath(plan, 4, 5) })
    expect(shown.find('[data-run] a').exists()).toBe(false)
  })

  it('interrupted as the service stopped, says nothing is kept', async () => {
    const { press, about, step, end } = await tab()
    await press('start')
    await step(plan, 4)
    await end({ state: 'failed', error: 'interrupted: the service stopped before it ended' })
    expect(about().text()).toBe('nothing')
  })

  it('is not told again by a step that comes late', async () => {
    const { press, state, step, end } = await tab()
    await press('start')
    await end({ state: 'cancelled' })
    await step(plan, 5)
    expect(state()).toBe('cancelled')
  })

  it('whose job the server no longer knows, is put away', async () => {
    const { world, press, state, step, tell } = await tab()
    await press('start')
    await step(plan, 1)
    world.job = undefined
    tell('jobs', 'active', [])
    await flushPromises()
    expect(state()).toBeUndefined()
  })

  it('whose end can’t be read, is asked about again', async () => {
    const { world, press, state, step, tell } = await tab()
    await press('start')
    await step(plan, 1)
    world.job = scanJob({ state: 'cancelled' })
    world.refuses['/jobs/get'] = 'internal: the history is locked'
    tell('jobs', 'active', [])
    await flushPromises()
    expect(state()).toBe('running')
    world.refuses = {}
    tell('jobs', 'active', [scanJob({ id: 'j2' })])
    await flushPromises()
    expect(state()).toBe('cancelled')
  })

  it('is not asked about while its job is among the active', async () => {
    const { press, step, tell, calls } = await tab()
    await press('start')
    await step(plan, 1)
    const before = calls('/jobs/get')
    tell('jobs', 'active', [scanJob(), scanJob({ id: 'j2' })])
    await flushPromises()
    expect(calls('/jobs/get')).toBe(before)
  })
})

describe('planes being taken', () => {
  it('are filled on the ruler, and said as planes', async () => {
    const planes = planOf(RANGE, [1, 3], 3)
    const { press, about, said, step, end, filled, mark } = await tab(scanWorld(), 'liver', planes)
    await press('start')
    await step(planes, 1)
    expect(about().text()).toBe('plane 2 of 3, 2 s left')
    expect(filled()).toBe(planesPath(planes, ruler(planes), 0, 1))
    expect(mark().attributes('d')).toBe(planesPath(planes, ruler(planes), 1, 2))
    await end({ state: 'failed', error: 'stalled' })
    expect(said()).toBe('plane 2 of 3: stalled')
    expect(mark().attributes('data-mark')).toBe('fault')
  })
})

describe('the focus', () => {
  it('stays by the line as the button it was on goes, and not from elsewhere', async () => {
    const { shown, button, press, step, end } = await tab()
    const line = shown.get('.said').element
    button('start')!.element.focus()
    await press('start')
    expect(document.activeElement).toBe(line)
    await step(plan, 1)
    const pause = button('pause')!.element
    pause.focus()
    await press('pause')
    expect(document.activeElement).toBe(pause)
    await end({ state: 'cancelled' })
    expect(document.activeElement).toBe(line)
    const typing = shown.get('[data-field="name"] input').element as HTMLElement
    typing.focus()
    await press('back')
    expect(document.activeElement).toBe(typing)
  })
})
