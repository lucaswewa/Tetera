// A dataset exported (P4.08c′) over a server by hand: the formats it can be exported in; what the
// server is asked for each, a frame counted from 1 and a look of what is given; its job followed to
// its file's download, or to its failure or its cancelling; a refusal said until the choice
// changes; and its job cancelled, a refused cancel said.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { artifactOf, datasetOf, galleryWorld } from '../../../test/gallery'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import DatasetExport from './DatasetExport.vue'
import type { Artifact } from './details'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        export: {
          title: 'export',
          formats: { ome_tiff: 'ome', tiff: 'tiff', png: 'png', dzi: 'dzi' },
          start: 'go',
          cancel: 'stop',
          cancelling: 'stopping',
          percent: '{percent} %',
          download: 'download {name}',
          failed: 'failed: {why}',
          cancelled: 'cancelled',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const one = datasetOf('liver', 'a burst', { frames: 3 })
const pyramids = [artifactOf(one, 'mosaic', 'pyramid'), artifactOf(one, 'stitched', 'pyramid')]
const table = artifactOf(one, 'counts', 'table')

/** The export of `one`, of `frames` frames, with `artifacts`, over a server by hand. */
async function exporting(frames = 3, artifacts: Artifact[] = []) {
  const world = galleryWorld('liver')
  const shown = mount(DatasetExport, {
    props: { dataset: one.id, frames, artifacts },
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.fake.last('jobs').open()
  await flushPromises()
  return { world, shown }
}

/** The field marked `name`'s select, or number. */
const select = (shown: VueWrapper, name: string) =>
  shown.get(`[data-field="${name}"]`).findComponent(Select)
const number = (shown: VueWrapper, name: string) =>
  shown.get(`[data-field="${name}"]`).findComponent(NumberField)
const offered = (shown: VueWrapper, name: string) =>
  (select(shown, name).props('options') as readonly { value: string }[]).map(({ value }) => value)
const choose = async (shown: VueWrapper, name: string, value: string | number) => {
  const field = typeof value === 'string' ? select(shown, name) : number(shown, name)
  field.vm.$emit('update:modelValue', value)
  await flushPromises()
}
const go = async (shown: VueWrapper) => {
  await shown.get('form').trigger('submit')
  await flushPromises()
}
const button = (shown: VueWrapper, text: string) => {
  const found = shown.findAll('button').find((b) => b.text() === text)
  if (found === undefined) throw new Error(`no button ${text}`)
  return found
}

describe('a dataset exported', () => {
  it('offers its frames’ formats, and Deep Zoom only for a pyramid of its', async () => {
    let { shown } = await exporting(3, [table])
    expect(offered(shown, 'format')).toEqual(['ome_tiff', 'tiff', 'png'])
    expect(select(shown, 'format').props('modelValue')).toBe('ome_tiff')
    ;({ shown } = await exporting(3, [table, ...pyramids]))
    expect(offered(shown, 'format')).toEqual(['ome_tiff', 'tiff', 'png', 'dzi'])
    // Of no frames, a pyramid's alone; with neither, nothing to offer.
    ;({ shown } = await exporting(0, pyramids))
    expect(offered(shown, 'format')).toEqual(['dzi'])
    expect(select(shown, 'format').props('modelValue')).toBe('dzi')
    ;({ shown } = await exporting(0, [table]))
    expect(shown.find('[data-export]').exists()).toBe(false)
  })

  it('asks for every frame, a frame counted from 1, or a pyramid through what of a look is given', async () => {
    const { world, shown } = await exporting(3, pyramids)
    const asked = () => world.world.started.map(({ input }) => input)
    expect(shown.find('[data-field="frame"]').exists()).toBe(false)
    await go(shown)
    await choose(shown, 'format', 'png')
    expect(shown.find('[data-field="pyramid"]').exists()).toBe(false)
    expect(number(shown, 'frame').props()).toMatchObject({ min: 1, max: 3, whole: true })
    await choose(shown, 'frame', 3)
    world.move(Object.keys(world.world.jobs)[0]!, { state: 'succeeded' })
    await flushPromises()
    await go(shown)
    world.move(Object.keys(world.world.jobs)[1]!, { state: 'succeeded' })
    await choose(shown, 'format', 'dzi')
    expect(shown.find('[data-field="frame"]').exists()).toBe(false)
    expect(offered(shown, 'pyramid')).toEqual(['id-mosaic', 'id-stitched'])
    await go(shown)
    world.move(Object.keys(world.world.jobs)[2]!, { state: 'succeeded' })
    await choose(shown, 'pyramid', 'id-stitched')
    await choose(shown, 'black', 100)
    await choose(shown, 'gamma', 0.5)
    await go(shown)
    expect(asked()).toEqual([
      { id: one.id, format: 'ome_tiff' },
      { id: one.id, format: 'png', frame: 2 },
      { id: one.id, format: 'dzi', artifact: 'id-mosaic' },
      { id: one.id, format: 'dzi', artifact: 'id-stitched', look: { black: 100, gamma: 0.5 } },
    ])
  })

  it('follows its job to its file’s download, its failure, or its cancelling', async () => {
    const { world, shown } = await exporting(3)
    await choose(shown, 'format', 'png')
    await go(shown)
    const [id] = Object.keys(world.world.jobs)
    expect(button(shown, 'go').attributes('disabled')).toBeDefined()
    await go(shown)
    expect(world.world.started).toHaveLength(1)
    world.move(id!, { state: 'running', progress: 0.4, message: 'writing' })
    await flushPromises()
    expect(shown.get('progress').element.value).toBe(0.4)
    expect(shown.get('[role="status"]').text()).toContain('40 %')
    expect(shown.get('[role="status"]').text()).toContain('writing')
    const download = `/api/v1/datasets/${one.id}/files/exports/frame-00000.png`
    world.move(id!, {
      state: 'succeeded',
      progress: 1,
      result: { file: { path: 'exports/frame-00000.png' }, download },
    })
    await flushPromises()
    const link = shown.get('[data-download]')
    expect([link.text(), link.attributes('href'), link.attributes('download')]).toEqual([
      'download frame-00000.png',
      download,
      'frame-00000.png',
    ])
    expect(shown.find('progress').exists()).toBe(false)
    expect(button(shown, 'go').attributes('disabled')).toBeUndefined()
    await go(shown)
    const second = Object.keys(world.world.jobs)[1]!
    world.move(second, { state: 'failed', error: 'the disk is full' })
    await flushPromises()
    expect(shown.get('[role="status"]').text()).toBe('failed: the disk is full')
    expect(shown.find('[data-download]').exists()).toBe(false)
    await go(shown)
    world.move(Object.keys(world.world.jobs)[2]!, { state: 'cancelled' })
    await flushPromises()
    expect(shown.get('[role="status"]').text()).toBe('cancelled')
  })

  it('says why it was refused until the choice changes', async () => {
    const { world, shown } = await exporting(3)
    world.world.refuses['/datasets/export'] = 'invalid_argument: frame 3 of a dataset of 3'
    await go(shown)
    expect(shown.get('[role="alert"]').text()).toBe('invalid_argument: frame 3 of a dataset of 3')
    expect(button(shown, 'go').attributes('disabled')).toBeUndefined()
    await choose(shown, 'format', 'tiff')
    expect(shown.find('[role="alert"]').exists()).toBe(false)
  })

  it('cancels its job, and says why a cancel was refused', async () => {
    const { world, shown } = await exporting(3)
    await go(shown)
    const [id] = Object.keys(world.world.jobs)
    world.world.refuses['/jobs/cancel'] = 'busy: it is ending'
    await button(shown, 'stop').trigger('click')
    await flushPromises()
    expect(shown.get('[role="alert"]').text()).toBe('busy: it is ending')
    delete world.world.refuses['/jobs/cancel']
    await button(shown, 'stop').trigger('click')
    await flushPromises()
    expect(world.world.cancelled).toEqual([id, id])
    expect(button(shown, 'stopping').attributes('disabled')).toBeDefined()
  })
})
