// Calibration's wizard (P4.11b) over a server by hand: the objective's steps, each one's state,
// and the place the server's, a job going on taking it; a step run as a job, its progress, its
// end read and the place moved on; a failure said and retried; a job cancelled; a step chosen
// until the place moves; every step done; the colour chart loaded and unloaded on the simulator,
// and not without it; beside a camera not the simulator's, the dark's words and the flat's two
// places, the second by hand (P5.04a); the pixel on a checkerboard of the square's side given,
// the simulator's loaded and unloaded, and needed beside a camera the stage doesn't move
// (P5.04b); what each step found; refusals; no objective, steps
// unread; the steps read again as the objective changes; and the versions, the one in use,
// another chosen.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { calibrationWorld, serversFirst, setOf } from '../../../test/calibration'
import { OBJECTIVES } from '../../../test/camera'
import { job } from '../../../test/jobs'
import { valueOf } from '../../../test/sockets'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Select from '../../ui/Select.vue'
import { stamp } from '../../ui/time'
import CalibrationWizard from './CalibrationWizard.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        calibration: {
          objective: 'for {name}',
          none: 'no objective',
          reading: 'reading',
          unread: 'unread: {why}',
          steps: 'steps',
          part: { dark: 'Dark', flat: 'Flat', pixel_size: 'Pixel', colour: 'Colour' },
          state: {
            todo: 'todo',
            done: 'done',
            queued: 'queued',
            running: 'running',
            failed: 'failed',
            cancelled: 'cancelled',
          },
          first: {
            dark: 'first dark',
            flat: 'first flat',
            pixel_size: 'first pixel',
            pixelSimulated: 'first pixel, simulated',
            pixelOnBoard: 'first pixel, on a board',
            colour: 'first colour',
            colourSimulated: 'first colour, simulated',
            darkByHand: 'first dark, by hand',
            flatByHand: 'first flat, by hand',
            flatSecond: 'first flat, its second place',
          },
          found: {
            dark: '{darks} darks by {version} at {time}',
            flat: 'a flat by {version} at {time}',
            pixel_size: '{pixel} µm, {angle}°, by {version} at {time}',
            pixelOnBoard: '{pixel} µm, {ratio} of {nominal}, on {pitch} µm, by {version} at {time}',
            colour: '{red} {green} {blue} within {error}, by {version} at {time}',
          },
          pitch: 'square',
          pitchNeeded: 'needed',
          pitchOptional: 'optional',
          run: 'run',
          again: 'again',
          retry: 'retry',
          second: 'second place',
          starting: 'starting',
          cancel: 'cancel',
          cancelling: 'cancelling',
          progress: '{part} progress',
          waits: 'waits',
          failed: 'failed: {why}',
          cancelled: 'was cancelled',
          refused: 'refused: {why}',
          allDone: 'all done',
          versions: {
            title: 'versions',
            current: 'in use {version} at {time} with {parts}',
            none: 'no version',
            version: 'version',
            option: '{version} at {time}: {parts}',
            nothing: 'nothing',
            use: 'use',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

// The timers faked, but not the clock: Vue drops an event no later than its handler was attached.
beforeEach(
  () =>
    void vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
    }),
)
afterEach(() => void vi.useRealTimers())
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

type World = ReturnType<typeof calibrationWorld>

/** A page that reads the objective fitted, as another tab does. */
const ReadsObjective = defineComponent({
  setup() {
    useProperty('objective', 'current')
    return () => h('p')
  },
})

/** The wizard over a server by hand, `change`d first; `known`, the objective already read by
 * the page when it opens. */
async function wizard(change: (world: World['world']) => void = () => undefined, known = false) {
  const world = calibrationWorld()
  change(world.world)
  const pinia = createPinia()
  pinias.push(pinia)
  const global = { plugins: [strings(), pinia], provide: world.provide }
  if (known) {
    mounted.push(mount(ReadsObjective, { global }))
    await flushPromises()
  }
  const shown = mount(CalibrationWizard, { global, attachTo: document.body })
  mounted.push(shown)
  await flushPromises()
  // The sockets tell what the server has as they open.
  world.tellActive()
  world.tell('objective', 'current', world.world.objective)
  world.tell('simulation', 'target', world.world.target)
  await flushPromises()
  const button = (label: string, within = '') => {
    const found = shown
      .findAllComponents(Button)
      .filter((one) => one.props('label') === label)
      .filter((one) => within === '' || (one.element as Element).closest(within) !== null)
      .at(-1)
    if (found === undefined) throw new Error(`no button ${label}`)
    return found
  }
  const shownStep = () => shown.find('[data-shown]')
  return {
    ...world,
    shown,
    button,
    /** Presses button `label`, as a person does. */
    async press(label: string, within = '') {
      await button(label, within).trigger('click')
      await flushPromises()
    },
    /** Chooses step `part` in the list. */
    async choose(part: string) {
      await shown.get(`[data-step="${part}"] button`).trigger('click')
      await flushPromises()
    },
    /** Each step in the list: its part, its state, and whether it is the place. */
    steps: () =>
      shown.findAll('[data-step]').map((one) => ({
        part: one.attributes('data-step'),
        state: one.get('.state').text(),
        place: one.attributes('aria-current') === 'step',
      })),
    /** The step shown, by its part, if one is. */
    shownPart: () => (shownStep().exists() ? shownStep().attributes('data-shown') : undefined),
    /** The words of the step shown. */
    words: (selector: string) => {
      const found = shownStep().find(selector)
      return found.exists() ? found.text() : ''
    },
    has: (selector: string) => shownStep().find(selector).exists(),
    /** Types `text` in field `name` of the step shown, and commits it. */
    async type(name: string, text: string) {
      const input = shownStep().get(`[data-field="${name}"] input`)
      await input.setValue(text)
      await input.trigger('keydown', { key: 'Enter' })
      await flushPromises()
    },
    /** Lets what was asked settle. */
    settle: () => flushPromises(),
  }
}

/** The 20× objective's version `version`, with `parts`. */
const at20x = (version: number, ...parts: Parameters<typeof setOf>[2]) =>
  setOf('20x', version, parts, `2026-12-14T09:0${String(version)}:00Z`)

describe('the steps', () => {
  it("are the objective's four, each with its state, the place the first not done", async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'pixel_size')]
    })
    expect(at.shown.get('.objective').text()).toBe('for 20x')
    expect(at.steps()).toEqual([
      { part: 'dark', state: 'done', place: false },
      { part: 'flat', state: 'todo', place: true },
      { part: 'pixel_size', state: 'done', place: false },
      { part: 'colour', state: 'todo', place: false },
    ])
    expect(at.shownPart()).toBe('flat')
    expect(at.shown.get('[data-shown] h3').text()).toBe('Flat')
    // The app's words, not the server's.
    expect(at.words('.first')).toBe('first flat')
    expect(at.shown.text()).not.toContain(serversFirst('flat'))
    expect(at.has('[data-found]')).toBe(false)
    expect(at.button('run').attributes('disabled')).toBeUndefined()
  })

  it('run as a job: queued, its progress, and as it ends, what it made read and the place on', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark')]
    })
    const stepsRead = () => at.asked.filter((one) => one === 'GET /calibration/steps').length
    const before = stepsRead()
    expect(at.shown.find('[data-versions] form').exists()).toBe(false)
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/flat', {}]])
    const [started] = at.started('flat')
    expect(at.steps()[1]).toEqual({ part: 'flat', state: 'queued', place: true })
    expect(at.words('[data-running] p')).toBe('waits')
    expect(at.button('cancel').exists()).toBe(true)
    at.run(started!, 0.5, 'averaging 8 of 16')
    await at.settle()
    expect(at.steps()[1]!.state).toBe('running')
    expect(at.shown.get('progress').element.value).toBe(0.5)
    expect(at.shown.get('progress').attributes('aria-label')).toBe('Flat progress')
    expect(at.words('[data-running] p')).toBe('averaging 8 of 16')
    // Its progress reads nothing again; its end does.
    expect(stepsRead()).toBe(before)
    at.end(started!, 'succeeded')
    await at.settle()
    expect(stepsRead()).toBe(before + 1)
    expect(at.asked).toContain('GET /calibration/current')
    expect(at.shown.find('[data-versions] form').exists()).toBe(true)
    expect(at.steps().map((one) => one.state)).toEqual(['done', 'done', 'todo', 'todo'])
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.has('[data-running]')).toBe(false)
  })

  it('failed: says why, and is retried', async () => {
    const at = await wizard()
    await at.press('run')
    const [first] = at.started('dark')
    at.end(first!, 'failed', 'the light would not turn off')
    await at.settle()
    expect(at.steps()[0]).toEqual({ part: 'dark', state: 'failed', place: true })
    expect(at.words('.failed')).toBe('failed: the light would not turn off')
    expect(at.has('[data-running]')).toBe(false)
    await at.press('retry')
    expect(at.started('dark')).toHaveLength(2)
    expect(at.has('.failed')).toBe(false)
    expect(at.steps()[0]!.state).toBe('queued')
  })

  it('cancelled while it runs, and run again after', async () => {
    const at = await wizard()
    await at.press('run')
    const [started] = at.started('dark')
    at.run(started!, 0.2)
    await at.settle()
    await at.press('cancel')
    expect(at.sent().at(-1)).toEqual(['/jobs/cancel', { id: started!.id }])
    expect(at.button('cancelling').attributes('disabled')).toBeDefined()
    at.end(started!, 'cancelled')
    await at.settle()
    expect(at.words('.cancelled')).toBe('was cancelled')
    expect(at.button('retry').attributes('disabled')).toBeUndefined()
  })

  it('a cancel refused says why, and may be asked again', async () => {
    const at = await wizard()
    await at.press('run')
    at.world.refusing['/jobs/cancel'] = 'it has ended'
    await at.press('cancel')
    expect(at.words('.refused')).toBe('refused: it has ended')
    expect(at.button('cancel').attributes('disabled')).toBeUndefined()
  })

  it('resume where a job goes on, started elsewhere, before the first not done', async () => {
    const elsewhere = job({ name: 'calibration pixel_size', state: 'running', progress: 0.4 })
    const at = await wizard((world) => {
      world.jobs = [elsewhere]
    })
    expect(at.steps()[2]).toEqual({ part: 'pixel_size', state: 'running', place: true })
    expect(at.steps()[0]).toEqual({ part: 'dark', state: 'todo', place: false })
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.shown.get('progress').element.value).toBe(0.4)
  })

  it("show a step's last end, read from the jobs listed, ended before the page opened", async () => {
    const failed = job({ name: 'calibration dark', state: 'failed', error: 'no light' })
    const at = await wizard((world) => {
      world.jobs = [failed, job({ name: 'scan', state: 'succeeded' })]
    })
    expect(at.asked).toContain('POST /jobs/list {"limit":50}')
    expect(at.steps()[0]).toEqual({ part: 'dark', state: 'failed', place: true })
    expect(at.words('.failed')).toBe('failed: no light')
  })

  it('wait while a step’s job goes on: none other is run', async () => {
    const at = await wizard()
    await at.press('run')
    await at.choose('flat')
    expect(at.shownPart()).toBe('flat')
    expect(at.button('run').attributes('disabled')).toBeDefined()
  })

  it('wait while a run is asked for', async () => {
    let go = () => undefined as void
    const at = await wizard((world) => {
      world.startAfter = new Promise<void>((resolve) => (go = resolve))
    })
    await at.button('run').trigger('click')
    await at.settle()
    expect(at.button('starting').attributes('disabled')).toBeDefined()
    go()
    await at.settle()
    expect(at.steps()[0]!.state).toBe('queued')
  })

  it('a run refused says why', async () => {
    const at = await wizard((world) => {
      world.refusing['/calibration/dark'] = "calibration's dark needs an objective fitted"
    })
    await at.press('run')
    expect(at.words('.refused')).toBe("refused: calibration's dark needs an objective fitted")
    expect(at.started('dark')).toHaveLength(0)
    expect(at.button('run').attributes('disabled')).toBeUndefined()
    // Run again, and taken: the refusal is gone.
    await at.press('run')
    expect(at.started('dark')).toHaveLength(1)
    expect(at.has('.refused')).toBe(false)
  })

  it('show a job started at once, from the jobs listed, though the socket missed it', async () => {
    const at = await wizard((world) => {
      world.tellsStarts = false
    })
    await at.press('run')
    expect(at.steps()[0]!.state).toBe('queued')
    expect(at.button('cancel').exists()).toBe(true)
  })

  it('leave out a step of a part the app doesn’t know', async () => {
    const at = await wizard((world) => {
      world.unknownStep = true
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size', 'colour')]
    })
    expect(at.steps().map((one) => one.part)).toEqual(['dark', 'flat', 'pixel_size', 'colour'])
    expect(at.shown.get('.done').text()).toBe('all done')
  })
})

describe('a step chosen', () => {
  it('is looked at, with what it found, until the place moves', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(2, 'dark', 'pixel_size', 'colour')]
    })
    expect(at.shownPart()).toBe('flat')
    await at.choose('pixel_size')
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.shown.get('[data-step="pixel_size"] button').attributes('aria-pressed')).toBe('true')
    const time = stamp(new Date('2026-12-14T09:02:00Z'))
    expect(at.words('[data-found]')).toBe(`0.3446 µm, 0.60°, by 2 at ${time}`)
    expect(at.button('again').exists()).toBe(true)
    await at.choose('dark')
    expect(at.words('[data-found]')).toBe(`2 darks by 2 at ${time}`)
    await at.choose('colour')
    expect(at.words('[data-found]')).toBe(`1.420 1.000 1.510 within 2.4, by 2 at ${time}`)
    // The flat, run, moves the place: the step shown is the place's again.
    await at.choose('flat')
    await at.press('run')
    await at.choose('dark')
    at.end(at.started('flat')[0]!, 'succeeded')
    await at.settle()
    expect(at.shownPart()).toBe(undefined)
    expect(at.shown.get('.done').text()).toBe('all done')
  })

  it('of a set without it found nothing', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'flat')]
    })
    expect(at.words('[data-found]')).toBe('')
    await at.choose('flat')
    expect(at.words('[data-found]')).toContain('a flat by 1')
  })
})

describe('a step run out of turn', () => {
  it('stays in view while its job goes on, and as it fails, with why; once done, the place is shown', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark')]
    })
    await at.choose('pixel_size')
    await at.press('run')
    const [first] = at.started('pixel_size')
    at.run(first!, 0.3)
    await at.settle()
    expect(at.shownPart()).toBe('pixel_size')
    at.end(first!, 'failed', 'needs a sample with texture')
    await at.settle()
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.words('.failed')).toBe('failed: needs a sample with texture')
    expect(at.steps()[1]!.place).toBe(true)
    await at.press('retry')
    at.end(at.started('pixel_size')[1]!, 'cancelled')
    await at.settle()
    expect(at.shownPart()).toBe('pixel_size')
    await at.press('retry')
    at.end(at.started('pixel_size')[2]!, 'succeeded')
    await at.settle()
    expect(at.steps()[2]!.state).toBe('done')
    expect(at.shownPart()).toBe('flat')
  })

  it('stays in view, run from the place, when another page starts an earlier step', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat')]
    })
    expect(at.shownPart()).toBe('pixel_size')
    await at.press('run')
    at.world.jobs.push(job({ name: 'calibration flat', state: 'queued' }))
    at.tellActive()
    await at.settle()
    expect(at.steps().find((one) => one.place)?.part).toBe('flat')
    expect(at.shownPart()).toBe('pixel_size')
  })

  it('a step only looked at gives way to a job another page starts', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'pixel_size')]
    })
    await at.choose('pixel_size')
    const elsewhere = job({ name: 'calibration colour', state: 'running' })
    at.world.jobs.push(elsewhere)
    at.tellActive()
    await at.settle()
    expect(at.shownPart()).toBe('colour')
  })
})

describe('every step done', () => {
  it('says so, and a step chosen is run again', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size', 'colour')]
    })
    expect(at.steps().every((one) => one.state === 'done' && !one.place)).toBe(true)
    expect(at.shown.find('[data-shown]').exists()).toBe(false)
    expect(at.shown.get('.done').text()).toBe('all done')
    await at.choose('dark')
    // Still said, a step chosen.
    expect(at.shown.get('.done').text()).toBe('all done')
    await at.press('again')
    expect(at.sent()).toEqual([['/calibration/dark', {}]])
    // Not said while its job goes.
    expect(at.shown.find('.done').exists()).toBe(false)
  })
})

describe('the colour step', () => {
  it('on the simulator loads the chart, then runs; and unloads it as its job ends', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
    })
    expect(at.words('.first')).toBe('first colour, simulated')
    await at.press('run')
    expect(at.sent()).toEqual([
      ['/simulation/load_target', { kind: 'colour_chart' }],
      ['/calibration/colour', {}],
    ])
    expect(at.world.target?.kind).toBe('colour_chart')
    at.end(at.started('colour')[0]!, 'failed', 'the chart is not centred')
    await at.settle()
    expect(at.sent().at(-1)).toEqual(['/simulation/unload', null])
    expect(at.world.target).toBeNull()
  })

  it('leaves another target, and another step’s end leaves the chart', async () => {
    const at = await wizard((world) => {
      world.target = { kind: 'micrometer', centre: [0, 0] }
    })
    await at.press('run')
    at.end(at.started('dark')[0]!, 'succeeded')
    await at.settle()
    expect(at.sent().map(([path]) => path)).not.toContain('/simulation/unload')
    // A chart under a step not the colour's stays.
    at.tell('simulation', 'target', { kind: 'colour_chart', centre: [0, 0] })
    await at.press('run')
    at.end(at.started('flat')[0]!, 'succeeded')
    await at.settle()
    expect(at.sent().map(([path]) => path)).not.toContain('/simulation/unload')
  })

  it('refused takes off the chart it loaded, and says why', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
      world.refusing['/calibration/colour'] = 'no dark for this exposure'
    })
    await at.press('run')
    expect(at.words('.refused')).toBe('refused: no dark for this exposure')
    expect(at.sent().at(-1)).toEqual(['/simulation/unload', null])
  })

  it('whose chart is refused runs nothing', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
      world.refusing['/simulation/load_target'] = 'no stage'
    })
    await at.press('run')
    expect(at.words('.refused')).toBe('refused: no stage')
    expect(at.sent()).toEqual([['/simulation/load_target', { kind: 'colour_chart' }]])
  })

  it('whose chart can’t be taken off says why', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
    })
    await at.press('run')
    at.world.refusing['/simulation/unload'] = 'the stage is moving'
    at.end(at.started('colour')[0]!, 'succeeded')
    await at.settle()
    await at.choose('colour')
    expect(at.words('.refused')).toBe('refused: the stage is moving')
  })

  it('without the simulator loads nothing, and asks for the chart in its words', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
      world.simulated = false
    })
    expect(at.words('.first')).toBe('first colour')
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/colour', {}]])
    at.end(at.started('colour')[0]!, 'succeeded')
    await at.settle()
    expect(at.sent()).toEqual([['/calibration/colour', {}]])
  })
})

describe('the pixel step', () => {
  const before = (world: World['world']) => {
    world.sets = [at20x(1, 'dark', 'flat')]
  }

  it('on the simulator runs by moves, or loads its checkerboard for a square given', async () => {
    const at = await wizard(before)
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.words('.first')).toBe('first pixel, simulated')
    expect(at.words('[data-field="pitch"]')).toContain('optional')
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/pixel_size', {}]])
    at.end(at.started('pixel_size')[0]!, 'succeeded')
    await at.settle()
    expect(at.sent().map(([path]) => path)).not.toContain('/simulation/unload')
    await at.choose('pixel_size')
    await at.type('pitch', '10')
    await at.press('again')
    expect(at.sent().slice(1)).toEqual([
      ['/simulation/load_target', { kind: 'checkerboard' }],
      ['/calibration/pixel_size', { pitch_um: 10 }],
    ])
    expect(at.world.target?.kind).toBe('checkerboard')
    at.end(at.started('pixel_size')[1]!, 'succeeded')
    await at.settle()
    expect(at.sent().at(-1)).toEqual(['/simulation/unload', null])
    expect(at.world.target).toBeNull()
  })

  it('refused takes off the checkerboard it loaded', async () => {
    const at = await wizard((world) => {
      before(world)
      world.refusing['/calibration/pixel_size'] = 'the stage is moving'
    })
    await at.type('pitch', '10')
    await at.press('run')
    expect(at.words('.refused')).toBe('refused: the stage is moving')
    expect(at.sent().at(-1)).toEqual(['/simulation/unload', null])
  })

  it('beside a camera the stage doesn’t move needs the square, and loads nothing', async () => {
    const at = await wizard((world) => {
      before(world)
      world.devices = { camera: 'tucsen', stage: 'virtual' }
    })
    expect(at.words('.first')).toBe('first pixel, on a board')
    expect(at.words('[data-field="pitch"]')).toContain('needed')
    expect(at.button('run').props('disabled')).toBe(true)
    await at.type('pitch', '25')
    expect(at.button('run').props('disabled')).toBe(false)
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/pixel_size', { pitch_um: 25 }]])
    // Emptied, it is needed again.
    at.end(at.started('pixel_size')[0]!, 'failed', 'no grid stands out')
    await at.settle()
    await at.type('pitch', '')
    expect(at.button('retry').props('disabled')).toBe(true)
  })

  it('with a real stage, by moves unless a square is given', async () => {
    const at = await wizard((world) => {
      before(world)
      world.devices = { camera: 'tucsen', stage: 'grbl' }
    })
    expect(at.words('.first')).toBe('first pixel')
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/pixel_size', {}]])
  })

  it('found on a checkerboard says the nominal and the ratio, not an angle', async () => {
    const set = at20x(2, 'dark', 'flat', 'pixel_size')
    const geometry = set.geometry!
    set.geometry = {
      ...geometry,
      angle_deg: 0,
      checkerboard: { pitch_um: 25, periods_px: [294.6, 294.7], board_angle_deg: -0.6 },
      measured: { ...geometry.measured, report: { nominal_pixel_um: 0.12, ratio: 1.0123 } },
    }
    const at = await wizard((world) => {
      world.sets = [set]
    })
    await at.choose('pixel_size')
    expect(at.words('[data-found]')).toBe(
      `0.3446 µm, 1.0123 of 0.1200, on 25 µm, by 2 at ${stamp(new Date(set.created))}`,
    )
  })
})

describe('beside a camera not the simulator’s', () => {
  it('the dark asks for the light off, and the flat for two places, the second by hand', async () => {
    const at = await wizard((world) => {
      world.devices = { camera: 'tucsen', stage: 'virtual' }
    })
    expect(at.words('.first')).toBe('first dark, by hand')
    await at.press('run')
    at.end(at.started('dark')[0]!, 'succeeded')
    await at.settle()
    expect(at.shownPart()).toBe('flat')
    expect(at.words('.first')).toBe('first flat, by hand')
    await at.press('run')
    at.end(at.started('flat')[0]!, 'succeeded')
    await at.settle()
    // The first place made no version: the flat still the place, its second next.
    expect(at.world.sets.map((set) => set.version)).toEqual([1])
    expect(at.shownPart()).toBe('flat')
    expect(at.words('.first')).toBe('first flat, its second place')
    await at.press('second place')
    at.end(at.started('flat')[1]!, 'succeeded')
    await at.settle()
    expect(at.world.sets.map((set) => set.version)).toEqual([1, 2])
    expect(at.shownPart()).toBe('pixel_size')
    expect(at.sent()).toEqual([
      ['/calibration/dark', {}],
      ['/calibration/flat', {}],
      ['/calibration/flat', {}],
    ])
  })

  it('with a real stage, the flat’s places are the stage’s: one run', async () => {
    const at = await wizard((world) => {
      world.devices = { camera: 'tucsen', stage: 'grbl' }
      world.sets = [at20x(1, 'dark')]
    })
    expect(at.words('.first')).toBe('first flat')
    await at.press('run')
    at.end(at.started('flat')[0]!, 'succeeded')
    await at.settle()
    expect(at.shownPart()).toBe('pixel_size')
  })

  it('the colour step loads no chart: the simulator’s chart is not under it', async () => {
    const at = await wizard((world) => {
      world.devices = { camera: 'tucsen', stage: 'virtual' }
      world.sets = [at20x(1, 'dark', 'flat', 'pixel_size')]
    })
    expect(at.words('.first')).toBe('first colour')
    await at.press('run')
    expect(at.sent()).toEqual([['/calibration/colour', {}]])
  })
})

describe('the wizard', () => {
  it('with no objective fitted says so, and shows no step', async () => {
    const at = await wizard((world) => {
      world.objective = null
    })
    expect(at.shown.get('.none').text()).toBe('no objective')
    expect(at.shown.find('[data-step]').exists()).toBe(false)
  })

  it("says why the steps can't be read", async () => {
    const at = await wizard((world) => {
      world.unreadSteps = 'the store is locked'
    })
    expect(at.shown.get('.unread').text()).toBe('unread: the store is locked')
    expect(at.shown.find('[data-step]').exists()).toBe(false)
  })

  it('reads the steps, the set and the jobs again as the objective changes', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark'), setOf('10x', 2, ['dark', 'flat'])]
    })
    expect(at.steps()[1]!.state).toBe('todo')
    const lists = at.asked.filter((one) => one.startsWith('POST /jobs/list')).length
    at.world.objective = OBJECTIVES['10x']
    at.fake.last('objective').tell(valueOf('current', OBJECTIVES['10x']))
    await at.settle()
    expect(at.shown.get('.objective').text()).toBe('for 10x')
    expect(at.steps()[1]!.state).toBe('done')
    expect(at.asked.filter((one) => one.startsWith('POST /jobs/list'))).toHaveLength(lists + 1)
    expect(at.shown.get('[data-in-use]').text()).toContain('in use 2')
  })

  it('reads the jobs as it opens, the objective already known to the page', async () => {
    const failed = job({ name: 'calibration dark', state: 'failed', error: 'no light' })
    const at = await wizard((world) => {
      world.jobs = [failed]
    }, true)
    expect(at.words('.failed')).toBe('failed: no light')
  })

  it('keeps the jobs it read last asked for, not an older read answered late', async () => {
    let go = () => undefined as void
    const at = await wizard((world) => {
      // The first read, as it opens, made with no job, and held.
      world.listAfter = new Promise<void>((resolve) => (go = resolve))
    })
    at.world.jobs.push(job({ name: 'calibration dark', state: 'failed', error: 'no light' }))
    at.world.objective = OBJECTIVES['10x']
    at.fake.last('objective').tell(valueOf('current', OBJECTIVES['10x']))
    await at.settle()
    expect(at.words('.failed')).toBe('failed: no light')
    go()
    await at.settle()
    expect(at.words('.failed')).toBe('failed: no light')
  })

  it('keeps the jobs it read last when a read fails', async () => {
    const failed = job({ name: 'calibration dark', state: 'failed', error: 'no light' })
    const at = await wizard((world) => {
      world.jobs = [failed]
    })
    at.world.refusing['/jobs/list'] = 'busy'
    at.world.objective = OBJECTIVES['10x']
    at.fake.last('objective').tell(valueOf('current', OBJECTIVES['10x']))
    await at.settle()
    expect(at.words('.failed')).toBe('failed: no light')
  })
})

describe('the versions', () => {
  it('show the one in use with its parts, and another chosen is used', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark'), at20x(2, 'dark', 'flat'), setOf('10x', 3, ['dark'])]
    })
    const versions = at.shown.get('[data-versions]')
    const time = (version: number) => stamp(new Date(`2026-12-14T09:0${String(version)}:00Z`))
    expect(versions.get('[data-in-use]').text()).toBe(`in use 2 at ${time(2)} with Dark, Flat`)
    const select = versions.getComponent(Select)
    expect(select.props('options')).toEqual([
      { value: '2', label: `2 at ${time(2)}: Dark, Flat` },
      { value: '1', label: `1 at ${time(1)}: Dark` },
    ])
    expect(select.props('modelValue')).toBe('2')
    expect(at.button('use').attributes('disabled')).toBeDefined()
    select.vm.$emit('update:modelValue', '1')
    await at.settle()
    expect(at.button('use').attributes('disabled')).toBeUndefined()
    await at.shown.get('[data-versions] form').trigger('submit')
    await at.settle()
    expect(at.sent()).toEqual([['/calibration/choose', { objective: '20x', version: 1 }]])
    expect(versions.get('[data-in-use]').text()).toBe(`in use 1 at ${time(1)} with Dark`)
    expect(at.steps()[1]!.state).toBe('todo')
    expect(select.props('modelValue')).toBe('1')
  })

  it('a version with no part says so; one alone is not offered', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1)]
    })
    expect(at.shown.get('[data-in-use]').text()).toContain('with nothing')
    expect(at.shown.find('[data-versions] form').exists()).toBe(false)
  })

  it('none yet says so', async () => {
    const at = await wizard()
    expect(at.shown.get('[data-versions] .in-use').text()).toBe('no version')
  })

  it('a choice refused says why, and waits while a step runs', async () => {
    const at = await wizard((world) => {
      world.sets = [at20x(1, 'dark'), at20x(2, 'dark', 'flat')]
      world.refusing['/calibration/choose'] = 'version 1 is gone'
    })
    const select = at.shown.get('[data-versions]').getComponent(Select)
    select.vm.$emit('update:modelValue', '1')
    await at.settle()
    await at.shown.get('[data-versions] form').trigger('submit')
    await at.settle()
    expect(at.shown.get('[data-versions] .refused').text()).toBe('refused: version 1 is gone')
    await at.press('run')
    expect(select.props('disabled')).toBe(true)
    expect(at.button('use').attributes('disabled')).toBeDefined()
  })
})
