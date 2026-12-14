// A dataset's details (P4.08a″) over a server by hand: a capture's, a scan's, a stack's and a
// result's; its frames by the page; its files, artifacts and results; kept current as it is
// renamed, added to and deleted; and itself and its project renamed and deleted, after a question
// that lists what goes.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import {
  datasetOf,
  detailsOf,
  frameOf,
  galleryWorld,
  PROVENANCE,
  projectOf,
  resultOf,
} from '../../../test/gallery'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import TextField from '../../ui/TextField.vue'
import type { Artifact } from './details'
import OpenDataset from './OpenDataset.vue'
import ProjectDatasets from './ProjectDatasets.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        datasets: {
          kinds: { capture: 'Capture' },
          unopened: 'unopened: {why}',
          frames: '{n} frames',
        },
        dataset: {
          viewIt: 'view it',
          inThreeD: 'in 3D',
          seeReport: 'see the report',
          ofFrame: 'of frame {n}',
          formats: { bayer16: 'raw {pattern} {significant_bits}', rgb8: 'colour' },
          before: 'before',
          after: 'after',
          page: '{from}-{to} of {of}',
          number: 'no',
          name: 'name',
          taken: 'taken',
          axis: '{axis}',
          exposure: 'exposure',
          gain: 'gain',
          values: 'values',
          folder: 'a folder',
          artifactKinds: { table: 'table', image: 'image' },
          made: '{kind} by {maker} {version}',
          result: '{output} of {recipe}',
          from: '{output} of {recipe}',
          source: 'source',
          node: '{node} {version}',
          rename: 'rename',
          renameDo: 'do rename',
          delete: {
            open: 'delete',
            title: 'delete {name}?',
            do: 'do delete',
            dataset: 'alone | with one | with {n}',
            project: 'empty | with one | with {n}',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const one = datasetOf('liver', 'b', { kind: 'scan', frames: 120, bytes: 3_000 })

function scans() {
  const world = galleryWorld('liver')
  world.world.datasets = [one, datasetOf('liver', 'a')]
  world.world.frames = Array.from({ length: 120 }, (_, i) => frameOf(i, { name: `r1c${i + 1}` }))
  return world
}

/** `page`, the details or the project's, over a server by hand, its socket open. */
async function over(world: ReturnType<typeof scans>, page: 'dataset' | 'project' = 'dataset') {
  const pinia = createPinia()
  const global = { plugins: [strings(), pinia], provide: world.provide }
  const shown =
    page === 'dataset'
      ? mount(OpenDataset, { props: { dataset: one.id }, global, attachTo: document.body })
      : mount(ProjectDatasets, {
          props: { project: { ...projectOf('liver'), datasets: 2 } },
          global,
          attachTo: document.body,
        })
  await flushPromises()
  world.fake.last('datasets').open()
  await flushPromises()
  /** A button of the page's or of its dialogs', which are drawn outside it. */
  const button = (label: string) =>
    shown.findAllComponents(Button).find((b) => b.props('label') === label)!
  const press = async (label: string) => {
    await button(label).trigger('click')
    await flushPromises()
  }
  const tell = async (...told: Parameters<typeof world.tell>) => {
    world.tell(...told)
    await flushPromises()
  }
  const facts = () =>
    Object.fromEntries(
      shown.findAll('[data-fact]').map((f) => [f.attributes('data-fact'), f.text()]),
    )
  const rows = () =>
    shown.findAll('tbody tr').map((row) => row.findAll('td').map((cell) => cell.text()))
  const dialog = () => document.querySelector('[role="alertdialog"], [role="dialog"]')
  const asked = (path: string) =>
    world.asked
      .filter((a) => a.startsWith(`POST ${path} `))
      .map((a) => JSON.parse(a.slice(path.length + 6)) as unknown)
  return { ...world, shown, pinia, button, press, tell, facts, rows, dialog, asked }
}

describe('a dataset’s details', () => {
  it('say what it holds, and the instrument as it was', async () => {
    const { facts, shown } = await over(scans())
    expect(shown.get('h2').text()).toBe('b')
    expect(facts()).toMatchObject({
      kind: 'scan',
      frames: '120',
      pixels: '96 × 72',
      format: 'raw RGGB 12',
      pixelSize: '0.12 µm',
      size: '2.93 KiB',
      id: 'id-b',
    })
    // One picture, or one taken with no wait, has neither step nor interval.
    expect(Object.keys(facts())).not.toContain('zStep')
    expect(Object.keys(facts())).not.toContain('interval')
    const instrument = shown.get('details')
    expect(instrument.text()).toContain('exposure10')
    expect(instrument.text()).toContain('simulatedtrue')
    expect(instrument.text()).not.toContain('roi')
    expect(shown.find('[data-origin]').exists()).toBe(false)
    expect(shown.find('[data-results]').exists()).toBe(false)
    expect(shown.find('[data-artifacts]').exists()).toBe(false)
  })

  it('of a stack and of a series say how far apart', async () => {
    const world = scans()
    const spec = { z_step_um: 1.5, interval_s: 0.25, pixel_size_um: 0, format: { kind: 'rgb8' } }
    world.world.details[one.id] = detailsOf(one, spec as Parameters<typeof detailsOf>[1])
    const { facts } = await over(world)
    expect(facts()).toMatchObject({ zStep: '1.5 µm', interval: '0.25 s', format: 'colour' })
    expect(Object.keys(facts())).not.toContain('pixelSize')
  })

  it('list its frames fifty at a time, each timed from the first', async () => {
    const { rows, press, button, shown, asked } = await over(scans())
    expect(rows()).toHaveLength(50)
    expect(rows()[1]).toEqual(['2', 'r1c2', '0.250', '2001.00', '2000.00', '1001.87', '10', '1'])
    expect(shown.get('.pager [role="status"]').text()).toBe('1-50 of 120')
    expect(button('before').props('disabled')).toBe(true)
    await press('after')
    await press('after')
    expect(rows()).toHaveLength(20)
    expect(rows()[0]!.slice(0, 3)).toEqual(['101', 'r1c101', '25.000'])
    expect(shown.get('.pager [role="status"]').text()).toBe('101-120 of 120')
    expect(button('after').props('disabled')).toBe(true)
    await press('before')
    expect(rows()[0]![0]).toBe('51')
    expect(asked('/datasets/frames').map((a) => (a as { from: number }).from)).toEqual([
      0, 50, 100, 50,
    ])
  })

  it('leave out of the frames what none of them has, and the pages of a few', async () => {
    const world = scans()
    const { meta } = frameOf(0)
    world.world.datasets[0] = { ...one, frames: 1 }
    world.world.frames = [frameOf(0, { meta: { ...meta, position: null }, values: { count: 3 } })]
    const { shown, rows } = await over(world)
    const heads = shown.findAll('th').map((th) => th.text())
    expect(heads).toEqual(['no', 'taken', 'exposure', 'gain', 'values'])
    expect(rows()).toEqual([['1', '0.000', '10', '1', '{"count":3}']])
    expect(shown.find('.pager').exists()).toBe(false)
  })

  it('say why the frames can’t be read, the rest shown', async () => {
    const world = scans()
    world.world.refuses['/datasets/frames'] = 'internal: no disk'
    const { shown } = await over(world)
    expect(shown.find('.frames [role="alert"]').exists()).toBe(true)
    expect(shown.find('table').exists()).toBe(false)
    expect(shown.get('.pager [role="status"]').text()).toBe('')
    expect(shown.get('h2').text()).toBe('b')
  })

  it('list its files and artifacts, each to download but a folder', async () => {
    const world = scans()
    const artifact = (
      name: string,
      kind: Artifact['info']['kind'],
      file: string,
      frame: number | null = null,
      about: object = {},
    ): Artifact => ({
      info: {
        id: `id-${name}`,
        dataset: one.id,
        kind,
        name,
        summary: `the ${name}`,
        frame,
        created: one.created,
        maker: { extension: 'org.example.cells', version: '0.2.0', id: 'cells.count' },
        key: null,
        about,
        files: [{ path: `artifacts/id-${name}/${file}`, kind, bytes: 10 }],
      },
      downloads: [`/api/v1/datasets/${one.id}/files/artifacts/id-${name}/${file}`],
    })
    world.world.artifacts[one.id] = [
      artifact('cells', 'table', 'my%20cells.csv'),
      artifact('map', 'image', 'image.ome.zarr', 2),
      artifact('mosaic', 'pyramid', 'mosaic.ome.zarr'),
      // A map of one float a pixel, as a depth map is, is seen as a surface too; a volume in 3D.
      artifact('depth', 'image', 'image.ome.zarr', null, { channels: 1, sample: 'f32' }),
      artifact('labels', 'image', 'image.ome.zarr', null, { channels: 1, sample: 'u16' }),
      artifact('picture', 'image', 'image.ome.zarr', null, { channels: 3, sample: 'f32' }),
      artifact('stack', 'volume', 'image.ome.zarr'),
      // A report made into a page is seen at its own address; an extension's Markdown is only
      // downloaded.
      artifact('found', 'report', 'report.html'),
      artifact('summary', 'report', 'report.md'),
      // A page that isn't a report's is only downloaded.
      artifact('page', 'table', 'report.html'),
    ]
    world.world.details[one.id] = {
      ...detailsOf(one),
      files: [
        ...detailsOf(one).files,
        { path: 'artifacts/id-cells/x.csv', kind: 'table', bytes: 1 },
      ],
    }
    const { shown } = await over(world)
    const links = (within: string) =>
      shown.findAll(`${within} a`).map((a) => [a.text(), a.attributes('href')])
    expect(links('section.part:not([data-artifacts])')).toEqual([
      ['metadata.json', '/api/v1/datasets/id-b/files/metadata.json'],
    ])
    expect(shown.text()).toContain('image.ome.zarr a folder')
    expect(links('[data-artifacts]')).toEqual([
      ['my cells.csv', '/api/v1/datasets/id-b/files/artifacts/id-cells/my%20cells.csv'],
      ['view it', '#/gallery/id-b/view/id-map'],
      ['view it', '#/gallery/id-b/view/id-mosaic'],
      ['view it', '#/gallery/id-b/view/id-depth'],
      ['in 3D', '#/gallery/id-b/surface/id-depth'],
      ['view it', '#/gallery/id-b/view/id-labels'],
      ['view it', '#/gallery/id-b/view/id-picture'],
      ['in 3D', '#/gallery/id-b/3d/id-stack'],
      ['see the report', '#/report/id-b/id-found'],
      ['report.html', '/api/v1/datasets/id-b/files/artifacts/id-found/report.html'],
      ['report.md', '/api/v1/datasets/id-b/files/artifacts/id-summary/report.md'],
      ['report.html', '/api/v1/datasets/id-b/files/artifacts/id-page/report.html'],
    ])
    expect(shown.get('[data-artifact="id-map"]').text()).toContain('image by cells.count 0.2.0')
    // Which frame it is of, if it is of one.
    expect(shown.get('[data-artifact="id-map"]').text()).toContain('of frame 3')
    expect(shown.get('[data-artifact="id-mosaic"]').text()).not.toContain('of frame')
    expect(shown.get('[data-artifact="id-cells"]').text()).toContain('the cells')
  })

  it('link its results, and a result’s its source, with the recipe as it ran', async () => {
    const world = scans()
    const result = resultOf(one, 'flat')
    world.world.results[one.id] = [result]
    const { shown } = await over(world)
    const link = shown.get('[data-results] a')
    expect([link.text(), link.attributes('href')]).toEqual(['flat', '#/gallery/id-flat'])
    expect(shown.get('[data-results]').text()).toContain('image of flat and stretched')
    world.world.datasets.push(result.dataset)
    const derived = { source: one.id, key: 'a1b2c3', output: 'image', provenance: PROVENANCE }
    const its = detailsOf(result.dataset)
    world.world.details['id-flat'] = { ...its, metadata: { ...its.metadata, derived } }
    await shown.setProps({ dataset: 'id-flat' })
    await flushPromises()
    const origin = shown.get('[data-origin]')
    expect(origin.get('a').attributes('href')).toBe('#/gallery/id-b')
    const nodes = origin.findAll('ol > li').map((li) => li.text())
    expect(nodes[0]).toBe('demosaicdemosaic 2')
    expect(origin.findAll('ol > li')[0]!.find('dl').exists()).toBe(false)
    expect(nodes[1]).toContain('lookstretch 3')
    expect(nodes[1]).toContain('low0.01')
    expect(origin.text()).toContain('version4')
    expect(origin.get('code').text()).toBe('a1b2c3')
  })
})

describe('a dataset’s details kept current', () => {
  it('are read again as it, its results or its project change, and no other', async () => {
    const { world, shown, tell, asked } = await over(scans())
    const before = asked('/datasets/get').length
    await tell('renamed', datasetOf('liver', 'a'))
    expect(asked('/datasets/get')).toHaveLength(before)
    world.datasets[0] = { ...one, name: 'b2' }
    await tell('renamed', one)
    expect(shown.get('h2').text()).toBe('b2')
    expect(asked('/datasets/get')).toHaveLength(before + 1)
    await tell('made', resultOf(one, 'flat').dataset, one.id)
    expect(asked('/datasets/get')).toHaveLength(before + 2)
    await tell('renamed', { ...one, id: '' })
    expect(asked('/datasets/get')).toHaveLength(before + 3)
  })

  it('go as it is deleted elsewhere, saying so; and stay while the server can’t say', async () => {
    const { world, shown, tell } = await over(scans())
    world.refuses['/datasets/get'] = 'internal: no disk'
    await tell('files', one)
    expect(shown.get('[role="alert"]').text()).toContain('no disk')
    expect(shown.find('h2').exists()).toBe(true)
    world.refuses = {}
    world.datasets = []
    await tell('deleted', one)
    expect(shown.get('[role="alert"]').text()).toContain('no dataset id-b')
    expect(shown.find('h2').exists()).toBe(false)
  })
})

describe('a dataset', () => {
  it('is renamed from its name as it is; a name refused, refused at the field', async () => {
    const { world, press, shown, asked, dialog } = await over(scans())
    await press('rename')
    const name = () => shown.getComponent(TextField)
    expect(name().props('modelValue')).toBe('b')
    world.refuses['/datasets/rename'] = 'invalid_argument: too long'
    await name().setValue('the left edge')
    await press('do rename')
    expect(dialog()!.textContent).toContain('too long')
    world.refuses = {}
    await press('do rename')
    expect(asked('/datasets/rename').at(-1)).toEqual({ id: 'id-b', name: 'the left edge' })
    expect(dialog()).toBeNull()
  })

  it('is deleted after a question that names its results, and not before', async () => {
    const world = scans()
    world.world.results[one.id] = [resultOf(one, 'flat'), resultOf(one, 'cells')]
    const { press, dialog, asked, shown } = await over(world)
    await press('delete')
    expect(dialog()!.textContent).toContain('delete b?')
    expect(dialog()!.textContent).toContain('with 2')
    expect([...dialog()!.querySelectorAll('li')].map((li) => li.textContent)).toEqual([
      'flat',
      'cells',
    ])
    await press('overlays.cancel')
    expect(asked('/datasets/delete')).toEqual([])
    expect(shown.emitted('deleted')).toBeUndefined()
    await press('delete')
    await press('do delete')
    expect(asked('/datasets/delete')).toEqual([{ id: 'id-b' }])
    expect(shown.emitted('deleted')).toHaveLength(1)
  })

  it('isn’t asked of if what goes can’t be told, nor gone if refused: notices say why', async () => {
    const { world, press, dialog, shown, pinia } = await over(scans())
    const said = () => useNotices(pinia).shown.map((notice) => notice.text)
    world.refuses['/pipeline/results'] = 'internal: no disk'
    await press('delete')
    expect(dialog()).toBeNull()
    expect(said().join()).toContain('no disk')
    world.refuses = { '/datasets/delete': 'busy: it is being read' }
    await press('delete')
    expect(dialog()!.querySelector('li')).toBeNull()
    await press('do delete')
    expect(said().join()).toContain('it is being read')
    expect(shown.emitted('deleted')).toBeUndefined()
  })

  it('is deleted from its card by the Delete key, after the same question', async () => {
    const { shown, dialog, press, asked } = await over(scans(), 'project')
    const card = shown.get<HTMLElement>('[data-dataset="id-a"]')
    card.element.focus()
    const pressed = new KeyboardEvent('keydown', { key: 'Delete', cancelable: true, bubbles: true })
    card.element.dispatchEvent(pressed)
    expect(pressed.defaultPrevented).toBe(true)
    await flushPromises()
    expect(dialog()!.textContent).toContain('delete a?')
    await press('do delete')
    expect(asked('/datasets/delete')).toEqual([{ id: 'id-a' }])
  })
})

describe('a project', () => {
  it('is renamed, and deleted after a question that names its datasets', async () => {
    const { shown, press, dialog, asked } = await over(scans(), 'project')
    await press('rename')
    const name = shown.findAllComponents(TextField).at(-1)!
    expect(name.props('modelValue')).toBe('liver')
    await name.setValue('kidney')
    await press('do rename')
    expect(asked('/datasets/rename_project')).toEqual([{ id: 'id-liver', name: 'kidney' }])
    await press('delete')
    expect(dialog()!.textContent).toContain('delete liver?')
    expect([...dialog()!.querySelectorAll('li')].map((li) => li.textContent)).toEqual(['b', 'a'])
    await press('do delete')
    expect(asked('/datasets/delete_project')).toEqual([{ id: 'id-liver' }])
  })
})
