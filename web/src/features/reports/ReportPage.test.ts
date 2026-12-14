// A report made, at its own address (P4.10d⁗): its name over it, read from the dataset's artifacts;
// its page in a frame that runs nothing, as the server serves it; *Print* through the frame's own
// window once it has its page; its HTML to download, if it is kept as a page; one that isn't the
// dataset's report, or can't be read, said; and another address read again, the latest kept.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { reportArtifact, reportsWorld } from '../../../test/reports'
import ReportPage from './ReportPage.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        report: {
          toReports: 'to the reports',
          untitled: 'a report',
          reading: 'reading',
          unread: 'unread: {why}',
          missing: 'no such report',
          print: 'print',
          download: 'download',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The page at `path` over a server by hand. */
async function page(world = reportsWorld(), path = '/report/id-cortex/report-1') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/report/:dataset/:artifact', name: 'report', component: ReportPage },
      { path: '/reports', name: 'reports', component: { render: () => null } },
    ],
  })
  await router.push(path)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    // Not in the document, where jsdom would try to load the frame's page, which it can't.
    global: { plugins: [strings(), pinia, router], provide: world.provide },
  })
  mounted.push(shown)
  await flushPromises()
  return { world, router, shown }
}

/** A server whose dataset *cortex* has a table, a report kept as a page, and one kept as
 * Markdown, an extension's. */
function cortex() {
  const world = reportsWorld()
  world.world.artifacts['id-cortex'] = [
    {
      ...reportArtifact('id-cortex', 'table-1', 'nuclei'),
      info: { ...reportArtifact('id-cortex', 'table-1', 'nuclei').info, kind: 'table' },
    },
    reportArtifact('id-cortex', 'report-1', 'What was found in cortex'),
    reportArtifact('id-cortex', 'summary-1', 'summary', ['report.md']),
  ]
  return world
}

describe('a report made', () => {
  it('is shown under its name, in a frame that runs nothing, printed through its window', async () => {
    const { shown } = await page(cortex())
    expect(shown.get('h1').text()).toBe('What was found in cortex')
    expect(shown.get('a[href="/reports"]').text()).toBe('to the reports')
    const frame = shown.get<HTMLIFrameElement>('iframe[data-report]')
    expect([
      frame.attributes('src'),
      frame.attributes('title'),
      frame.attributes('sandbox'),
    ]).toEqual([
      '/api/v1/reports/report-1',
      'What was found in cortex',
      'allow-same-origin allow-modals',
    ])
    // Its HTML, the file the dataset keeps.
    const html = shown.get('a[data-download]')
    expect([html.attributes('href'), html.attributes('download'), html.text()]).toEqual([
      '/api/v1/datasets/id-cortex/files/artifacts/report-1/report.html',
      'report.html',
      'download',
    ])
    // Printed once the frame has its page, through its own window.
    const print = shown.get('button')
    expect([print.text(), print.attributes('disabled')]).toEqual(['print', ''])
    // The frame's window, which jsdom has none of out of the document.
    const printed = vi.fn()
    Object.defineProperty(frame.element, 'contentWindow', { value: { print: printed } })
    await frame.trigger('load')
    expect(print.attributes('disabled')).toBeUndefined()
    await print.trigger('click')
    expect(printed).toHaveBeenCalledTimes(1)
  })

  it('kept as Markdown, an extension’s, is shown, with no page to download', async () => {
    const { shown } = await page(cortex(), '/report/id-cortex/summary-1')
    expect(shown.get('h1').text()).toBe('summary')
    expect(shown.get('iframe').attributes('src')).toBe('/api/v1/reports/summary-1')
    expect(shown.find('a[data-download]').exists()).toBe(false)
  })

  it('says when the dataset has no such report, or its artifacts can’t be read', async () => {
    const world = cortex()
    const { shown, router } = await page(world, '/report/id-cortex/table-1')
    expect(shown.get('[role="alert"]').text()).toBe('unread: no such report')
    expect([shown.get('h1').text(), shown.find('iframe').exists()]).toEqual(['a report', false])
    world.world.refusesArtifacts = 'not_found: no dataset id-gone'
    await router.push('/report/id-gone/report-1')
    await flushPromises()
    expect(shown.get('[role="alert"]').text()).toBe('unread: not_found: no dataset id-gone')
  })

  it('is read again at another address, the latest kept however the answers come', async () => {
    const world = cortex()
    world.world.artifacts['id-medulla'] = [
      reportArtifact('id-medulla', 'medulla-1', 'What was found in medulla'),
    ]
    const held: (() => void)[] = []
    const hold = () => (world.world.artifactsAfter = new Promise((go) => held.push(go)))
    hold()
    const { shown, router } = await page(world)
    expect([shown.get('[role="status"]').text(), shown.get('h1').text()]).toEqual([
      'reading',
      'a report',
    ])
    // Another address's answered first; the first's, answered last, isn't kept.
    world.world.artifactsAfter = undefined
    await router.push('/report/id-medulla/medulla-1')
    await flushPromises()
    held[0]!()
    await flushPromises()
    expect(shown.get('h1').text()).toBe('What was found in medulla')
    expect(shown.find('[role="alert"]').exists()).toBe(false)
    // Leaving one shown, its name goes as the next is read; a late refusal isn't kept either.
    hold()
    await router.push('/report/id-cortex/report-1')
    await flushPromises()
    expect([shown.get('[role="status"]').text(), shown.get('h1').text()]).toEqual([
      'reading',
      'a report',
    ])
    world.world.artifactsAfter = undefined
    await router.push('/report/id-medulla/medulla-1')
    await flushPromises()
    world.world.refusesArtifacts = 'unavailable: the index is busy'
    held[1]!()
    await flushPromises()
    expect(shown.get('h1').text()).toBe('What was found in medulla')
    expect(shown.find('[role="alert"]').exists()).toBe(false)
  })
})
