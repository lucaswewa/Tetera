// The About tab (P4.11c′) over a server by hand: what Tetera is, its build linked to its commit
// and its guide, and how long it has run, counted on between readings; what it runs on, on a GPU
// or the CPU, in WSL or not; what can't be read shown as unknown; the licences counted and
// listed, and refused in the server's words, read again when the server is back; the tab's
// timers let go when it closes.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { aboutWorld, ELSEWHERE, REPOSITORY } from '../../../test/about'
import { stamp } from '../../ui/time'
import { EVERY } from './about'
import AboutTab from './AboutTab.vue'

/** What a reader hears: the page's whitespace as one space. */
const heard = (text: string) => text.replace(/\s+/g, ' ')

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { about: { title: 'About' } },
        about: {
          committed: 'committed {at}',
          noCommit: 'no commit',
          guide: 'guide',
          guideWhere: 'guide in docs',
          notWsl: 'not WSL',
          cudaIs: '{capability}, CUDA {driver}',
          onCpu: 'on the CPU',
          pixels: '{across} × {down}',
          available: '{free} of {of}',
          free: '{free} free of {of}',
          roles: { data: 'data', scratch: 'scratch' },
          reading: 'reading',
          unread: 'unread: {why}',
          crates: 'crates {n}',
          packages: 'packages {n}',
          notListed: 'not listed: {why}',
          noLicence: 'none',
          each: 'each {n}',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(
  () =>
    void vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
    }),
)
afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

const mounted: { unmount(): void }[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The tab over `world`, its readings made. */
async function tab(world = aboutWorld()) {
  const shown = mount(AboutTab, {
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  const fact = (name: string) => shown.get(`[data-fact="${name}"] dd`).text()
  return { ...world, shown, fact }
}

describe('what Tetera is', () => {
  it('is its version, its build linked to its commit, how long it has run, and its guide', async () => {
    const at = await tab()
    expect(at.fact('version')).toBe('0.1.0')
    const commit = at.shown.get('[data-fact="commit"] a')
    expect(commit.text()).toBe('0123456')
    expect(commit.attributes('href')).toBe(
      `${REPOSITORY}/commit/0123456789abcdef0123456789abcdef01234567`,
    )
    expect(commit.attributes('rel')).toBe('noreferrer')
    expect(at.fact('commit')).toBe(`0123456 committed ${stamp(new Date('2026-12-15T09:00:00Z'))}`)
    expect(at.fact('uptime')).toBe('1 h 2 min')
    expect(at.shown.get('[data-guide]').attributes('href')).toBe(
      `${REPOSITORY}/tree/0123456789abcdef0123456789abcdef01234567/docs/user-guide`,
    )
  })

  it('has run longer each second, counted between its readings, and as each says', async () => {
    let clock = 1_000
    vi.spyOn(performance, 'now').mockImplementation(() => clock)
    const world = aboutWorld()
    world.world.properties.uptime = 100
    const at = await tab(world)
    expect(at.fact('uptime')).toBe('1 min 40 s')
    clock += 5_000
    await vi.advanceTimersByTimeAsync(1_000)
    expect(at.fact('uptime')).toBe('1 min 45 s')
    // Read again, as the server says.
    world.world.properties.uptime = 200
    clock += 5_000
    await vi.advanceTimersByTimeAsync(10_000)
    expect(at.fact('uptime')).toBe('3 min 20 s')
    expect(at.asked('/system/uptime')).toBeGreaterThan(1)
  })

  it('says so when built without its history, the guide then on main', async () => {
    const world = aboutWorld()
    world.world.properties.build = { commit: null, committed: null, repository: ELSEWHERE }
    const at = await tab(world)
    expect(at.fact('commit')).toBe('no commit')
    expect(at.shown.find('[data-fact="commit"] a').exists()).toBe(false)
    expect(at.shown.get('[data-guide]').attributes('href')).toBe(
      `${ELSEWHERE}/tree/main/docs/user-guide`,
    )
  })

  it("says where the guide is when the build doesn't name its repository", async () => {
    const world = aboutWorld()
    world.world.properties.build = { commit: 'abcdef0123', committed: null, repository: null }
    const at = await tab(world)
    expect(at.fact('commit')).toBe('abcdef0')
    expect(at.shown.find('[data-fact="commit"] a').exists()).toBe(false)
    expect(at.shown.find('[data-guide]').exists()).toBe(false)
    expect(at.shown.get('.guide').text()).toBe('guide in docs')
  })

  it("shows what can't be read as unknown", async () => {
    const world = aboutWorld()
    for (const one of ['version', 'build', 'uptime', 'platform', 'compute', 'memory', 'disks'])
      world.world.unreadable.add(one)
    const at = await tab(world)
    expect(at.fact('version')).toBe('—')
    expect(at.fact('commit')).toBe('—')
    expect(at.fact('uptime')).toBe('—')
    expect(at.fact('memory')).toBe('—')
    expect(at.shown.get('[data-part="platform"] .unknown').text()).toBe('—')
    expect(at.shown.get('[data-part="compute"] .unknown').text()).toBe('—')
    expect(at.shown.findAll('[data-disk]')).toHaveLength(0)
  })
})

describe('what it runs on', () => {
  it('is the platform in WSL, the GPU, the memory and the disks', async () => {
    const at = await tab()
    expect(at.fact('distribution')).toBe('Ubuntu 24.04.3 LTS')
    expect(at.fact('kernel')).toBe('6.6.87.2-microsoft-standard-WSL2')
    expect(at.fact('wsl')).toBe('WSL2 2.6.1.0')
    expect(at.fact('gpu')).toBe('NVIDIA RTX A2000 12GB')
    expect(at.fact('gpu-memory')).toBe('12.0 GiB')
    expect(at.fact('cuda')).toBe('8.6, CUDA 13.5')
    expect(at.fact('sensor')).toBe('5472 × 3648')
    expect(at.shown.find('[data-fact="cpu"]').exists()).toBe(false)
    expect(at.fact('memory')).toBe('24.0 GiB of 32.0 GiB')
    const disks = at.shown.findAll('[data-disk]')
    expect(disks.map((one) => one.get('dt').text())).toEqual(['data', 'scratch'])
    expect(disks[1]!.get('dd').text()).toBe('256 GiB free of 1.00 TiB /scratch')
  })

  it('is the CPU and why, outside WSL, an unknown kernel and an unknown role as they are', async () => {
    const world = aboutWorld()
    world.world.properties.platform = { os: 'linux', kernel: null, distribution: null, wsl: null }
    world.world.properties.compute = {
      backend: 'cpu',
      reason: 'no CUDA device',
      sensor: [912, 608],
    }
    world.world.properties.disks = [{ role: 'other', path: '/o', total: 1024, free: 512 }]
    const at = await tab(world)
    expect(at.fact('distribution')).toBe('linux')
    expect(at.fact('kernel')).toBe('—')
    expect(at.fact('wsl')).toBe('not WSL')
    expect(at.fact('cpu')).toBe('no CUDA device')
    expect(at.shown.find('[data-fact="gpu"]').exists()).toBe(false)
    expect(at.fact('sensor')).toBe('912 × 608')
    expect(at.shown.get('[data-disk="other"] dt').text()).toBe('other')
    // A GPU that says little.
    world.world.properties.compute = { backend: 'cuda', sensor: [1, 1] }
    const again = await tab(world)
    expect(again.fact('gpu')).toBe('—')
    expect(again.shown.find('[data-fact="gpu-memory"]').exists()).toBe(false)
    expect(again.shown.find('[data-fact="cuda"]').exists()).toBe(false)
    // The CPU without a reason.
    world.world.properties.compute = { backend: 'cpu', sensor: [1, 1] }
    expect((await tab(world)).fact('cpu')).toBe('on the CPU')
  })
})

describe('the licences', () => {
  it('are counted by licence, each listed on asking, with the notices', async () => {
    const at = await tab()
    expect(at.asked('/api/v1/about/licences')).toBe(1)
    const crates = at.shown.get('[data-list="crates"]')
    expect(crates.get('h3').text()).toBe('crates 3')
    expect(crates.findAll('.counts li').map((one) => heard(one.text()))).toEqual([
      'MIT 2',
      'MIT OR Apache-2.0 1',
    ])
    expect(crates.get('summary').text()).toBe('each 3')
    expect(crates.findAll('tbody tr').map((one) => one.attributes('data-package'))).toEqual([
      'serde',
      'teta-wot',
      'tokio',
    ])
    expect(
      crates
        .get('tbody tr')
        .findAll('td')
        .map((one) => one.text()),
    ).toEqual(['serde', '1.0.229', 'MIT OR Apache-2.0'])
    const packages = at.shown.get('[data-list="packages"]')
    expect(packages.get('h3').text()).toBe('packages 2')
    expect(packages.findAll('.counts li').map((one) => heard(one.text()))).toEqual([
      'MIT 1',
      'none 1',
    ])
    expect(packages.get('[data-package="odd"] td:last-child').text()).toBe('none')
    expect(packages.find('.unknown').exists()).toBe(false)
    expect(at.shown.get('[data-notices] pre').text()).toBe(
      '# Third-party notices\n\nlibjpeg-turbo.',
    )
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
  })

  it("say why the app's packages aren't listed, and list none", async () => {
    const world = aboutWorld()
    world.world.licences.packages = []
    world.world.licences.packages_unread = 'the server serves no app'
    const at = await tab(world)
    const packages = at.shown.get('[data-list="packages"]')
    expect(packages.get('.unknown').text()).toBe('not listed: the server serves no app')
    expect(packages.find('details').exists()).toBe(false)
  })

  it("are refused in the server's words, and read again when the server is back", async () => {
    const world = aboutWorld()
    let answer = () => undefined as void
    const held = new Promise<void>((done) => (answer = done))
    world.world.refusing = 'it broke'
    const at = await tab(world)
    expect(at.shown.get('[role="alert"]').text()).toBe('unread: it broke')
    expect(at.shown.findAll('[data-list]')).toHaveLength(0)
    at.state.value = 'lost'
    await flushPromises()
    at.state.value = 'online'
    await flushPromises()
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
    expect(at.shown.findAll('[data-list]')).toHaveLength(2)
    expect(at.asked('/api/v1/about/licences')).toBe(2)
    // Back again, read well: not read again.
    at.state.value = 'lost'
    await flushPromises()
    at.state.value = 'online'
    await flushPromises()
    expect(at.asked('/api/v1/about/licences')).toBe(2)
    answer()
    await held
  })

  it('say they are read while they are', async () => {
    const world = aboutWorld()
    const shown = mount(AboutTab, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
    })
    mounted.push(shown)
    expect(shown.get('[data-part="licences"] [role="status"]').text()).toBe('reading')
    await flushPromises()
    expect(shown.find('[data-part="licences"] [role="status"]').exists()).toBe(false)
  })
})

it('lets its timers and readings go when it closes', async () => {
  const at = await tab()
  expect(vi.getTimerCount()).toBeGreaterThan(0)
  at.shown.unmount()
  mounted.length = 0
  const asked = at.calls.length
  // What it followed goes stale after a while, and is read no more.
  await vi.advanceTimersByTimeAsync(6 * EVERY)
  expect(at.calls.length).toBe(asked)
  expect(vi.getTimerCount()).toBe(0)
})
