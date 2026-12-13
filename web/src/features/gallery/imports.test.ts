// Pictures brought into a project (P4.08c′) over a server and an XMLHttpRequest by hand: chosen or
// dropped, each uploaded with its bytes told, then imported as a job followed to the dataset it
// became; a refused upload, a refused import, a failed job and one no longer known, each said at
// its file; cancelled while uploading or importing, a refused cancel told; put away once ended;
// and kept while the page is left, for the project they went into.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { galleryWorld, projectOf } from '../../../test/gallery'
import { fakeUploads } from '../../../test/uploads'
import { useNotices } from '../../ui/notices'
import { useImports } from './imports'
import ProjectDatasets from './ProjectDatasets.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        imports: {
          choose: 'import',
          hint: 'drop or choose',
          drop: 'drop them',
          stages: {
            uploading: 'uploading',
            importing: 'importing',
            imported: 'imported',
            failed: 'failed',
            cancelled: 'cancelled',
          },
          uploading: 'upload of {name}',
          sent: '{sent} of {of}',
          importing: 'import of {name}',
          percent: '{percent} %',
          lost: 'lost',
          open: 'open it',
          cancel: 'cancel',
          cancelName: 'cancel {name}',
          cancelling: 'cancelling',
          dismiss: 'put away',
          dismissName: 'put away {name}',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const file = (name: string, size = 1_000) => new File([new Uint8Array(size)], name)

afterEach(() => {
  vi.unstubAllGlobals()
})

/** Project `name`'s page over `world`, its sockets open, in `pinia`. */
async function page(world: ReturnType<typeof galleryWorld>, pinia: Pinia, name = 'liver') {
  const shown = mount(ProjectDatasets, {
    props: { project: projectOf(name) },
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.fake.last('datasets').open()
  world.fake.last('jobs').open()
  await flushPromises()
  return shown
}

/** `files` chosen with the page's button's chooser. */
async function choose(shown: VueWrapper, ...files: File[]) {
  const input = shown.find<HTMLInputElement>('input[data-choose]')
  Object.defineProperty(input.element, 'files', { value: files, configurable: true })
  await input.trigger('change')
  await flushPromises()
}

/** Each upload's path, and its query. */
const sent = (made: readonly { url: string }[]) =>
  made.map(({ url }) => {
    const { pathname, search } = new URL(url)
    return pathname + search
  })
const rows = (shown: VueWrapper) => shown.findAll('[data-import]')
const row = (shown: VueWrapper, name: string) => {
  const found = rows(shown).find((one) => one.find('strong').text() === name)
  if (found === undefined) throw new Error(`no import of ${name}`)
  return found
}
const button = (shown: VueWrapper, label: string) => {
  const found = shown.findAll('button').find((b) => b.attributes('aria-label') === label)
  if (found === undefined) throw new Error(`no button ${label}`)
  return found
}

/** The world, its uploads by hand, and project `liver`'s page. */
async function bringing() {
  const world = galleryWorld('liver', 'kidney')
  const uploads = fakeUploads()
  const pinia = createPinia()
  setActivePinia(pinia)
  const shown = await page(world, pinia)
  return { world, uploads, pinia, shown }
}

describe('a picture brought into a project', () => {
  it('is uploaded, its bytes told, imported as a job, and followed to its dataset', async () => {
    const { world, uploads, shown } = await bringing()
    await choose(shown, file('cells.png'), file('big.tif', 5_000))
    expect(sent(uploads.made)).toEqual([
      '/api/v1/uploads?name=cells.png',
      '/api/v1/uploads?name=big.tif',
    ])
    const [cells, big] = uploads.made
    cells!.progress(400, 1_000)
    await flushPromises()
    const sending = row(shown, 'cells.png')
    expect(sending.attributes('data-import')).toBe('uploading')
    expect(sending.find('progress').element.value).toBe(400)
    expect(sending.find('progress').attributes('aria-label')).toBe('upload of cells.png')
    expect(sending.text()).toContain('400 B of 0.977 KiB')
    cells!.answer(201, { id: 'u-1', name: 'cells.png', bytes: 1_000 })
    await flushPromises()
    expect(world.world.started).toEqual([
      { path: '/datasets/import', input: { project: 'liver', upload: 'u-1' } },
    ])
    const id = Object.keys(world.world.jobs)[0]!
    expect(row(shown, 'cells.png').attributes('data-import')).toBe('importing')
    world.move(id, { state: 'running', progress: 0.5, message: 'frame 1 of 2' })
    await flushPromises()
    const importing = row(shown, 'cells.png')
    expect(importing.find('progress').element.value).toBe(0.5)
    expect(importing.text()).toContain('50 %')
    expect(importing.text()).toContain('frame 1 of 2')
    // It leaves the active jobs as it ends, and its end is read.
    world.move(id, { state: 'succeeded', progress: 1, result: { dataset: 'd-9' } })
    await flushPromises()
    const done = row(shown, 'cells.png')
    expect(done.attributes('data-import')).toBe('imported')
    expect(done.find('a').attributes('href')).toBe('#/gallery/d-9')
    expect(done.find('progress').exists()).toBe(false)
    // The other refused by the server, in its words, at its file.
    big!.answer(413, { kind: 'too_large', error: 'the file is larger than 4 bytes' })
    await flushPromises()
    const refused = row(shown, 'big.tif')
    expect(refused.attributes('data-import')).toBe('failed')
    expect(refused.find('[role="alert"]').text()).toBe('the file is larger than 4 bytes')
  })

  it('says at its file why its import was refused, failed, or is no longer known', async () => {
    const { world, uploads, shown } = await bringing()
    world.world.refuses['/datasets/import'] = 'invalid_argument: not a PNG, a TIFF or a JPEG'
    await choose(shown, file('notes.txt'))
    uploads.last().answer(201, { id: 'u-1', name: 'notes.txt', bytes: 1_000 })
    await flushPromises()
    expect(row(shown, 'notes.txt').find('[role="alert"]').text()).toContain(
      'not a PNG, a TIFF or a JPEG',
    )
    delete world.world.refuses['/datasets/import']
    await choose(shown, file('lzw.tif'), file('gone.png'))
    const [lzw, gone] = uploads.made.slice(-2)
    lzw!.answer(201, { id: 'u-2', name: 'lzw.tif', bytes: 1_000 })
    gone!.answer(201, { id: 'u-3', name: 'gone.png', bytes: 1_000 })
    await flushPromises()
    const [failing, losing] = Object.keys(world.world.jobs)
    world.move(failing!, { state: 'running' })
    world.move(losing!, { state: 'running' })
    await flushPromises()
    world.move(failing!, { state: 'failed', error: 'lzw.tif: compression 5' })
    await flushPromises()
    expect(row(shown, 'lzw.tif').find('[role="alert"]').text()).toBe('lzw.tif: compression 5')
    delete world.world.jobs[losing!]
    world.move(failing!, {})
    await flushPromises()
    expect(row(shown, 'gone.png').attributes('data-import')).toBe('failed')
    expect(row(shown, 'gone.png').find('[role="alert"]').text()).toBe('lost')
  })

  it('is cancelled while it uploads or imports, a refusal told, and put away once ended', async () => {
    const { world, uploads, shown } = await bringing()
    await choose(shown, file('slow.png'), file('long.tif'))
    const [slow, long] = uploads.made
    // Nothing is put away before it ends.
    expect(shown.findAll('button').some((b) => b.text() === 'put away')).toBe(false)
    const store = useImports()
    store.dismiss(store.all[0]!)
    expect(store.all).toHaveLength(2)
    await button(shown, 'cancel slow.png').trigger('click')
    await flushPromises()
    expect(slow!.aborted).toBe(true)
    expect(row(shown, 'slow.png').attributes('data-import')).toBe('cancelled')
    await button(shown, 'put away slow.png').trigger('click')
    expect(rows(shown).map((r) => r.find('strong').text())).toEqual(['long.tif'])
    long!.answer(201, { id: 'u-2', name: 'long.tif', bytes: 1_000 })
    await flushPromises()
    const id = Object.keys(world.world.jobs)[0]!
    world.world.refuses['/jobs/cancel'] = 'busy: it is ending'
    await button(shown, 'cancel long.tif').trigger('click')
    await flushPromises()
    expect(useNotices().open.map((n) => [n.level, n.text])).toEqual([
      ['failure', 'busy: it is ending'],
    ])
    delete world.world.refuses['/jobs/cancel']
    await button(shown, 'cancel long.tif').trigger('click')
    await flushPromises()
    expect(world.world.cancelled).toEqual([id, id])
    const stopping = button(shown, 'cancelling')
    expect(stopping.attributes('disabled')).toBeDefined()
    world.move(id, { state: 'cancelled' })
    await flushPromises()
    expect(row(shown, 'long.tif').attributes('data-import')).toBe('cancelled')
    await button(shown, 'put away long.tif').trigger('click')
    expect(shown.find('.imports').exists()).toBe(false)
  })

  it('is read at once, its job over before it was ever told among the active ones', async () => {
    const { world, uploads, shown } = await bringing()
    world.world.born = { state: 'succeeded', progress: 1, result: { dataset: 'd-1' } }
    await choose(shown, file('quick.png'))
    uploads.last().answer(201, { id: 'u-1', name: 'quick.png', bytes: 1_000 })
    await flushPromises()
    expect(row(shown, 'quick.png').attributes('data-import')).toBe('imported')
  })

  it('is let be once ended: neither read again, nor undone by a read that comes late', async () => {
    const { world, uploads, shown } = await bringing()
    world.world.holdingJobs = true
    await choose(shown, file('late.png'))
    uploads.last().answer(201, { id: 'u-1', name: 'late.png', bytes: 1_000 })
    await flushPromises()
    const id = Object.keys(world.world.jobs)[0]!
    // Its first read held; its end read, and let go first.
    world.move(id, { state: 'succeeded', progress: 1, result: { dataset: 'd-1' } })
    await flushPromises()
    expect(world.world.heldJobs).toHaveLength(2)
    world.world.heldJobs[1]!()
    await flushPromises()
    expect(row(shown, 'late.png').attributes('data-import')).toBe('imported')
    // The server forgets it, and the first read answers.
    delete world.world.jobs[id]
    world.world.heldJobs[0]!()
    await flushPromises()
    expect(row(shown, 'late.png').attributes('data-import')).toBe('imported')
    // The active jobs told again: it isn't read.
    const reads = () => world.asked.filter((one) => one.startsWith('POST /jobs/get ')).length
    const before = reads()
    world.move(id, {})
    await flushPromises()
    expect(reads()).toBe(before)
  })

  it('is dropped on the datasets, but what holds no files is let be', async () => {
    const { uploads, shown } = await bringing()
    const section = shown.find('.datasets')
    const holding = (types: string[], files: File[] = []) => ({
      dataTransfer: { types, files, dropEffect: 'none' },
    })
    expect(shown.find('.hint').text()).toBe('drop or choose')
    await section.trigger('dragenter', holding(['Files']))
    expect(section.attributes('data-over')).toBeDefined()
    expect(shown.find('.hint').text()).toBe('drop them')
    await section.trigger('dragleave', { relatedTarget: null })
    expect(section.attributes('data-over')).toBeUndefined()
    await section.trigger('dragover', holding(['Files']))
    await section.trigger('drop', holding(['Files'], [file('dropped.jpg')]))
    await flushPromises()
    expect(section.attributes('data-over')).toBeUndefined()
    expect(sent(uploads.made)).toEqual(['/api/v1/uploads?name=dropped.jpg'])
    // Text dragged from another page.
    await section.trigger('dragover', holding(['text/plain']))
    expect(section.attributes('data-over')).toBeUndefined()
    await section.trigger('drop', holding(['text/plain']))
    await flushPromises()
    expect(uploads.made).toHaveLength(1)
  })

  it('is kept while the page is left, and listed only in its own project', async () => {
    const { world, uploads, pinia, shown } = await bringing()
    await choose(shown, file('kept.png'))
    shown.unmount()
    uploads.last().progress(500, 1_000)
    const again = await page(world, pinia)
    expect(row(again, 'kept.png').find('progress').element.value).toBe(500)
    again.unmount()
    const other = await page(world, pinia, 'kidney')
    expect(other.find('.imports').exists()).toBe(false)
  })
})
