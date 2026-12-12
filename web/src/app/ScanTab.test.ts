// The Scan tab composed (P4.07c′): Tetera's scan alone while no extension offers anything; what is
// offered, chosen and come back to, each with its form; run, followed, cancelled and over; refused
// at its field; what is lacking; a panel's buttons, on a dataset or not.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, type Pinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { gives, panelFor, workflowsWorld } from '../../test/workflows'
import { job } from '../../test/jobs'
import { useNotices } from '../ui/notices'
import ScanTab from './ScanTab.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        workflows: {
          from: 'from {id} {version}',
          open: '{name} in {project}',
          doneIn: 'done in {time}',
        },
        controls: { schema: { needed: 'needed' } },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

type World = ReturnType<typeof workflowsWorld>

async function tab(world: World = workflowsWorld(), pinia: Pinia = createPinia()) {
  const shown = mount(ScanTab, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  const at = (path: string) => shown.get(`[data-field="${path}"]`)
  const button = (label: string) => shown.findAll('button').find((b) => b.text() === label)
  return {
    shown,
    world,
    pinia,
    at,
    button,
    options: () =>
      (at('runs').getComponent({ name: 'Select' }).props('options') as { label: string }[]).map(
        (one) => one.label,
      ),
    async choose(key: string) {
      at('runs').getComponent({ name: 'Select' }).vm.$emit('update:modelValue', key)
      await flushPromises()
    },
    async type(path: string, text: string) {
      await at(path).get('input').setValue(text)
      await at(path).get('input').trigger('blur')
    },
    async press(label: string) {
      await button(label)!.trigger('click')
      await flushPromises()
    },
    async tell(...given: Parameters<World['tell']>) {
      world.tell(...given)
      await flushPromises()
    },
    run: () => shown.get('[data-run], .run'),
    status: () => shown.get('.run [role="status"]').text(),
    focused: () => document.activeElement?.closest('[data-field]')?.getAttribute('data-field'),
  }
}

const SPIRAL = 'workflow one.spiral'
const PANEL = 'panel org.example.one one.panel'

/** The tab, with the spiral chosen, named, and run. */
async function running(world = workflowsWorld()) {
  const page = await tab(world)
  await page.choose(SPIRAL)
  await page.type('name', 'a')
  await page.press('workflows.run')
  return page
}

describe('what the Scan tab runs', () => {
  it("is Tetera's scan alone while no extension offers it anything", async () => {
    const world = workflowsWorld()
    world.world.workflows = []
    world.world.panels = [panelFor('gallery')]
    const { shown } = await tab(world)
    expect(shown.find('[data-field="runs"]').exists()).toBe(false)
    expect(shown.text()).toContain('scan.waiting')
  })

  it("is chosen among the scan, this tab's panels and the workflows, by name", async () => {
    const page = await tab()
    expect(page.options()).toEqual(['workflows.scan', 'The panel', 'one.all', 'one.spiral'])
    expect(page.shown.text()).toContain('scan.waiting')
    await page.choose(SPIRAL)
    expect(page.shown.get('h1').text()).toBe('tabs.scan.title')
    expect(page.shown.get('[data-offer] h2').text()).toBe('one.spiral')
    expect(page.shown.text()).toContain('Goes round.')
    expect(page.shown.text()).toContain('from org.example.one 0.1.0')
    expect(page.shown.text()).not.toContain('scan.waiting')
    expect(page.focused(), 'on the choice, made anew').toBe('runs')
    await page.choose('scan')
    expect(page.shown.text()).toContain('scan.waiting')
    expect(page.focused()).toBe('runs')
  })

  it('is kept, with what is typed in each, as it is changed and as the tab is left', async () => {
    const page = await tab()
    await page.choose(SPIRAL)
    await page.type('name', 'a')
    await page.choose(PANEL)
    await page.type('level', '7')
    await page.choose(SPIRAL)
    expect(page.at('name').get('input').element.value).toBe('a')
    page.shown.unmount()
    const again = await tab(page.world, page.pinia)
    expect(again.at('name').get('input').element.value).toBe('a')
    expect(again.focused(), 'the focus let be').toBeUndefined()
    await again.choose(PANEL)
    expect(again.at('level').get('input').element.value).toBe('7')
  })

  it("is the scan again when what was chosen isn't offered any more", async () => {
    const page = await tab()
    await page.choose(SPIRAL)
    page.shown.unmount()
    page.world.world.workflows = []
    const again = await tab(workflowsWorldLike(page.world), page.pinia)
    expect(again.shown.text()).toContain('scan.waiting')
    expect(again.at('runs').get('[role="combobox"]').text()).toBe('workflows.scan')
  })
})

/** A server started again: `world`'s extensions, and its own sockets. */
function workflowsWorldLike(world: World): World {
  const next = workflowsWorld()
  next.world.workflows = world.world.workflows
  return next
}

describe('a workflow run', () => {
  it("isn't asked for while it lacks something, which is said and gone to", async () => {
    const page = await tab()
    await page.choose(SPIRAL)
    await page.press('workflows.run')
    expect(page.at('name').get('.error').text()).toBe('needed')
    expect(page.focused()).toBe('name')
    expect(page.world.asked('/workflows/run')).toEqual([])
  })

  it('is asked for as its form has it, followed, and over, with its datasets', async () => {
    const page = await running()
    expect(page.world.asked('/workflows/run')).toEqual([
      { workflow: 'one.spiral', parameters: { name: 'a', turns: 2, light: { on: true } } },
    ])
    expect(page.status()).toBe('workflows.queued')
    expect(page.button('workflows.run')!.attributes('disabled')).toBeDefined()
    await page.tell({ state: 'running', progress: 0.25, message: 'turn 1' })
    expect(page.status()).toBe('workflows.running')
    expect(page.shown.get('progress').attributes('value')).toBe('0.25')
    expect(page.run().text()).toContain('turn 1')

    await page.tell({ state: 'succeeded', progress: 1, result: gives('one', 'two') })
    expect(page.status()).toBe('done in 1 min 12 s')
    expect(page.shown.find('progress').exists()).toBe(false)
    const links = page.shown.findAll('.run a')
    expect(links.map((a) => [a.text(), a.attributes('href')])).toEqual([
      ['one in Liver', '#/gallery/id-one'],
      ['two in Liver', '#/gallery/id-two'],
    ])
    expect(JSON.parse(page.shown.get('pre').text())).toEqual({ turns: 2 })
    expect(page.button('workflows.run')!.attributes('disabled')).toBeUndefined()
  })

  it('over before it is told of among the active jobs, is read', async () => {
    const world = workflowsWorld()
    const page = await tab(world)
    await page.choose('workflow one.all')
    const push = world.world.jobs.push.bind(world.world.jobs)
    world.world.jobs.push = (one) =>
      push({ ...one, state: 'succeeded', result: { ...gives(), result: null } })
    await page.press('workflows.run')
    expect(page.status()).toBe('done in 1 min 12 s')
    expect(page.shown.find('.run details').exists(), 'it gave nothing').toBe(false)
  })

  it('failed, says why; run again, that is gone', async () => {
    const page = await running()
    await page.tell({ state: 'failed', error: 'the stage stopped' })
    expect(page.status()).toBe('the stage stopped')
    expect(page.run().attributes('data-run')).toBe('failed')
    await page.press('workflows.run')
    expect(page.status()).toBe('workflows.queued')
    expect(page.world.asked('/workflows/run')).toHaveLength(2)
  })

  it('is asked for once, though pressed twice at once, and keeps the focus by it', async () => {
    const page = await tab()
    await page.choose(SPIRAL)
    await page.type('name', 'a')
    const run = page.button('workflows.run')!
    run.element.focus()
    run.element.click()
    run.element.click()
    await flushPromises()
    expect(page.world.asked('/workflows/run')).toHaveLength(1)
    expect(document.activeElement?.getAttribute('data-offer')).toBe(SPIRAL)
  })

  it('is cancelled once, and says so', async () => {
    const page = await running()
    await page.press('workflows.cancel')
    await page.press('workflows.cancelling')
    const [mine] = page.world.world.jobs
    expect(page.world.asked('/jobs/cancel')).toEqual([{ id: mine!.id }])
    await page.tell({ state: 'cancelled' })
    expect(page.status()).toBe('workflows.cancelled')
    await page.press('workflows.run')
    expect(page.button('workflows.cancel'), 'the next can be cancelled too').toBeDefined()
  })

  it('has a cancel the server refuses as a notice, and it can be asked again', async () => {
    const page = await running()
    page.world.world.refuses['/jobs/cancel'] = 'busy: not now'
    await page.press('workflows.cancel')
    expect(useNotices(page.pinia).shown.map((one) => one.text)).toEqual([
      expect.stringContaining('not now'),
    ])
    expect(page.button('workflows.cancel')).toBeDefined()
  })

  it('refused, says why at its field, until what is typed changes', async () => {
    const world = workflowsWorld()
    world.world.refuses['/workflows/run'] = 'invalid_argument: its turns are 1 to 5, not 2'
    const page = await running(world)
    expect(page.at('turns').get('.error').text()).toContain('its turns are 1 to 5, not 2')
    expect(page.focused()).toBe('turns')
    await page.type('turns', '3')
    expect(page.at('turns').find('.error').exists()).toBe(false)
    world.world.refuses['/workflows/run'] = 'the server is stopping'
    await page.press('workflows.run')
    expect(page.shown.get('[role="alert"]').text()).toBe('the server is stopping')
    world.world.refuses = {}
    await page.press('workflows.run')
    expect(page.shown.get('[role="alert"]').text(), 'taken now, as it was typed').toBe('')
  })

  it('started elsewhere is followed, by its name; another job is not', async () => {
    const world = workflowsWorld()
    world.world.jobs.push(job({ name: 'scan' }), job({ name: 'workflow one.spiral' }))
    const page = await tab(world)
    await page.choose('workflow one.all')
    expect(page.status()).toBe('')
    await page.choose(SPIRAL)
    expect(page.status()).toBe('workflows.running')
    await page.press('workflows.cancel')
    expect(world.asked('/jobs/cancel')).toEqual([{ id: world.world.jobs[1]!.id }])
    // The next one found isn't being cancelled.
    await page.tell({ state: 'cancelled' })
    world.world.jobs.push(job({ name: 'workflow one.spiral' }))
    await page.tell({})
    expect(page.button('workflows.cancel')).toBeDefined()
  })

  it('is followed to its end, whatever else of its name waits', async () => {
    const page = await running()
    const [mine] = page.world.world.jobs
    page.world.world.jobs.push(job({ name: 'workflow one.spiral', state: 'queued' }))
    await page.tell({ state: 'failed', error: 'the stage stopped' }, mine!.id)
    expect(page.status()).toBe('the stage stopped')
  })

  it('whose end is not read yet is read as the jobs are next told', async () => {
    const page = await running()
    page.world.world.refuses['/jobs/get'] = 'busy: not now'
    await page.tell({ state: 'cancelled' })
    expect(page.status()).toBe('workflows.queued')
    page.world.world.refuses = {}
    await page.tell({})
    expect(page.status()).toBe('workflows.cancelled')
  })

  it('is not put back by a late answer of the one before it', async () => {
    const page = await running()
    let answer = () => {}
    page.world.world.held = new Promise((done) => (answer = done))
    await page.tell({ state: 'cancelled' })
    await page.tell({})
    expect(page.status()).toBe('workflows.cancelled')
    await page.press('workflows.run')
    expect(page.status()).toBe('workflows.queued')
    answer()
    await flushPromises()
    expect(page.status()).toBe('workflows.queued')
  })

  it('went on while the tab was left: its end is read on the way back', async () => {
    const page = await running()
    page.shown.unmount()
    const { world } = page
    world.world.jobs = world.world.jobs.map((one) => ({ ...one, state: 'cancelled' }))
    const again = await tab(world, page.pinia)
    expect(again.status()).toBe('workflows.cancelled')
  })

  it('the server no longer knows of is let go', async () => {
    const page = await running()
    page.world.world.jobs = []
    page.world.tell({})
    await flushPromises()
    expect(page.status()).toBe('')
    expect(page.button('workflows.run')!.attributes('disabled')).toBeUndefined()
  })
})

describe("an extension's panel", () => {
  it('presses each button with its values, a workflow without a dataset', async () => {
    const page = await tab()
    // Another's run of the workflow its button runs isn't the panel's.
    page.world.world.jobs.push(job({ name: 'workflow one.all' }))
    await page.tell({})
    await page.choose(PANEL)
    expect(page.status()).toBe('')
    await page.type('on-dataset', ' d1 ')
    await page.press('Go')
    const at = { extension: 'org.example.one', panel: 'one.panel' }
    expect(page.world.asked('/extensions/act')).toEqual([
      { ...at, action: 'go', values: { level: 5 } },
    ])
    expect(page.button('Find')!.attributes('disabled'), 'one at a time').toBeDefined()
    await page.tell({ state: 'succeeded', result: { small: 1 } })
    expect(page.status()).toBe('workflows.succeeded')
    expect(JSON.parse(page.shown.get('pre').text())).toEqual({ small: 1 })
    await page.press('Find')
    expect(page.world.asked('/extensions/act').at(-1)).toEqual({
      ...at,
      action: 'find',
      values: { level: 5 },
      dataset: 'd1',
    })
  })

  it('asks for a dataset for what runs on one', async () => {
    const page = await tab()
    await page.choose(PANEL)
    await page.press('Find')
    expect(page.at('on-dataset').get('.error').text()).toBe('needed')
    expect(page.focused()).toBe('on-dataset')
    expect(page.world.asked('/extensions/act')).toEqual([])
    await page.type('on-dataset', 'd1')
    expect(page.at('on-dataset').find('.error').exists()).toBe(false)
    page.world.world.refuses['/extensions/act'] = 'not_found: there is no dataset d1'
    await page.press('Find')
    expect(page.shown.get('[role="alert"]').text()).toContain('there is no dataset d1')
    await page.type('on-dataset', 'd2')
    expect(page.shown.get('[role="alert"]').text()).toBe('')
  })

  it('has no dataset to give where nothing runs on one', async () => {
    const page = await tab()
    await page.choose(SPIRAL)
    expect(page.shown.find('[data-field="on-dataset"]').exists()).toBe(false)
  })
})
