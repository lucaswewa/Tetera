// The reports made (P4.10d⁗): a template made of a dataset, a job, followed to its end as the active
// jobs are told, or read at once if it is over before it is told; refused in the server's words;
// cancelled while queued or running; failed, saying why; and one the server forgets let go.
import { flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent } from 'vue'
import { API } from '../../api/client'
import { reportsWorld } from '../../../test/reports'
import { isOn, reportOf, useMade } from './made'

const stores: ReturnType<typeof useMade>[] = []
afterEach(() => stores.splice(0).forEach((one) => one.$dispose()))

function store(world = reportsWorld()) {
  const pinia = createPinia()
  createApp(defineComponent({ render: () => null }))
    .provide(API, world.api)
    .use(pinia)
  const made = useMade(pinia)
  stores.push(made)
  /** The active jobs told, as the server keeps them. */
  const tell = () =>
    made.follow(Object.values(world.world.jobs).filter(({ state }) => isOn({ state } as never)))
  return { world, made, tell }
}

const KIDNEY = { id: 'id-cortex', name: 'cortex' }
const RECOGNITION = "Recognition's summary"

describe('a report made', () => {
  it('is a job, followed to its end, which names the report', async () => {
    const { world, made, tell } = store()
    await made.start(RECOGNITION, KIDNEY)
    await flushPromises()
    expect(world.made()).toEqual([{ template: RECOGNITION, dataset: 'id-cortex' }])
    const [one] = made.all
    expect([one!.template, one!.dataset, one!.job.state, one!.job.name]).toEqual([
      RECOGNITION,
      KIDNEY,
      'queued',
      `report ${RECOGNITION}`,
    ])
    expect(reportOf(one!.job)).toBeUndefined()
    // Told as it runs.
    const id = one!.job.id
    world.world.jobs[id] = { ...world.world.jobs[id]!, state: 'running', progress: 0.4 }
    tell()
    expect([one!.job.state, one!.job.progress]).toEqual(['running', 0.4])
    // Gone from the active jobs: its end read.
    world.world.jobs[id] = {
      ...world.world.jobs[id]!,
      state: 'succeeded',
      result: { artifact: 'report-1' },
    }
    tell()
    await flushPromises()
    expect([one!.job.state, reportOf(one!.job)]).toEqual(['succeeded', 'report-1'])
    // Over, it isn't read again.
    const reads = world.asked.filter((line) => line.startsWith('POST /jobs/get')).length
    tell()
    await flushPromises()
    expect(world.asked.filter((line) => line.startsWith('POST /jobs/get'))).toHaveLength(reads)
  })

  it('is read at once as it starts: one may be over before it is told', async () => {
    const world = reportsWorld()
    world.world.ends = { state: 'succeeded', result: { artifact: 'report-2' } }
    const { made } = store(world)
    await made.start(RECOGNITION, KIDNEY)
    await flushPromises()
    expect(reportOf(made.all[0]!.job)).toBe('report-2')
  })

  it('is refused in the server’s words, and isn’t one', async () => {
    const world = reportsWorld()
    world.world.refusesMake['id-cortex'] = 'not_found: no dataset id-cortex'
    const { made } = store(world)
    await expect(made.start(RECOGNITION, KIDNEY)).rejects.toThrow('no dataset id-cortex')
    expect(made.all).toEqual([])
  })

  it('the newest first; failed, it says why; one the server forgets is let go', async () => {
    const { world, made, tell } = store()
    await made.start(RECOGNITION, KIDNEY)
    await made.start('Mine', { id: 'id-medulla', name: 'medulla' })
    await flushPromises()
    expect(made.all.map(({ dataset }) => dataset.name)).toEqual(['medulla', 'cortex'])
    const [medulla, cortex] = made.all.map(({ job }) => job.id)
    world.world.jobs[medulla!] = {
      ...world.world.jobs[medulla!]!,
      state: 'failed',
      error: 'invalid_argument: frame 3: the dataset has 1',
    }
    delete world.world.jobs[cortex!]
    tell()
    await flushPromises()
    expect(made.all.map(({ job }) => [job.state, job.error])).toEqual([
      ['failed', 'invalid_argument: frame 3: the dataset has 1'],
    ])
  })
})

describe('a report whose job can’t be read', () => {
  it('is kept, and read again as the active jobs are next told', async () => {
    const world = reportsWorld()
    world.world.refusesJob = 'unavailable: the jobs are busy'
    const { made, tell } = store(world)
    await made.start(RECOGNITION, KIDNEY)
    await flushPromises()
    const [one] = made.all
    expect([made.all.length, one!.job.state]).toEqual([1, 'queued'])
    world.world.jobs[one!.job.id] = {
      ...world.world.jobs[one!.job.id]!,
      state: 'succeeded',
      result: { artifact: 'report-1' },
    }
    tell()
    await flushPromises()
    expect([made.all.length, one!.job.state]).toEqual([1, 'queued'])
    world.world.refusesJob = undefined
    tell()
    await flushPromises()
    expect(reportOf(one!.job)).toBe('report-1')
  })
})

describe('a report cancelled', () => {
  it('while queued is cancelled at once; while running, once it has stopped', async () => {
    const { world, made, tell } = store()
    await made.start(RECOGNITION, KIDNEY)
    await made.start(RECOGNITION, { id: 'id-medulla', name: 'medulla' })
    await flushPromises()
    const [medulla, cortex] = made.all
    await made.cancel(cortex!)
    expect([cortex!.job.state, isOn(cortex!.job)]).toEqual(['cancelled', false])
    world.world.jobs[medulla!.job.id] = { ...world.world.jobs[medulla!.job.id]!, state: 'running' }
    tell()
    await made.cancel(medulla!)
    expect([medulla!.job.state, medulla!.job.cancel_requested]).toEqual(['running', true])
    // Asked once: not again while it stops, nor once it is over, cancelled or made.
    await made.start(RECOGNITION, { id: 'id-pelvis', name: 'pelvis' })
    const pelvis = made.all[0]!
    world.world.jobs[pelvis.job.id] = {
      ...world.world.jobs[pelvis.job.id]!,
      state: 'succeeded',
      result: { artifact: 'report-1' },
    }
    tell()
    await flushPromises()
    await made.cancel(medulla!)
    await made.cancel(cortex!)
    await made.cancel(pelvis)
    expect(world.cancelled()).toEqual([cortex!.job.id, medulla!.job.id])
    expect(pelvis.job.state).toBe('succeeded')
    world.world.jobs[medulla!.job.id] = {
      ...world.world.jobs[medulla!.job.id]!,
      state: 'cancelled',
    }
    tell()
    await flushPromises()
    expect(medulla!.job.state).toBe('cancelled')
  })

  it('is refused in the server’s words, as it was', async () => {
    const world = reportsWorld()
    world.world.refusesCancel = 'unavailable: the jobs are shutting down'
    const { made } = store(world)
    await made.start(RECOGNITION, KIDNEY)
    await flushPromises()
    await expect(made.cancel(made.all[0]!)).rejects.toThrow('shutting down')
    expect(made.all[0]!.job.state).toBe('queued')
  })
})
