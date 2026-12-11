// The Things' stores (P4.03b′) on a hand-turned clock, against fake sockets the test answers as
// the server would and a fake server for reads and writes: a property kept by its socket and
// read when it opens and after a burst; the others read at the quickest interval asked and after
// an event, throttled; a read on its way followed by one more; a write shown at once and rolled
// back; a value stale once unconfirmed; and the store and its composables.
import { flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createApp, defineComponent, h, type App } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import answers from '../../test/answers.json'
import { answering, response, type Recorded } from '../../test/fetch'
import { fakeSockets, observing, subscribing, valueOf } from '../../test/sockets'
import { API, type Api } from './client'
import { CONNECTION, Connection } from './connection'
import { LiveThing, useEvents, useProperty, useThings, type ThingEvent } from './live'
import { SOCKETS, type Sockets } from './sockets'
import type { ThingDescription } from './things'

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  vi.useRealTimers()
})

/** A stage, as its description would give it: a position its socket tells, a speed read and
 * written, a state only read, a target told and written, a secret only written, though its
 * form says it is read too, a trigger with no form to read it, and its event `moved`. */
const STAGE: ThingDescription = {
  title: 'stage',
  properties: {
    position: {
      observable: true,
      readOnly: true,
      forms: [{ href: '/stage/position', op: ['readproperty', 'observeproperty'] }],
    },
    speed: { forms: [{ href: '/stage/speed', op: ['readproperty', 'writeproperty'] }] },
    state: { readOnly: true, forms: [{ href: '/stage/state', op: 'readproperty' }] },
    target: {
      observable: true,
      forms: [{ href: '/stage/target', op: ['readproperty', 'writeproperty', 'observeproperty'] }],
    },
    secret: {
      writeOnly: true,
      forms: [{ href: '/stage/secret', op: ['readproperty', 'writeproperty'] }],
    },
    trigger: { forms: [{ href: '/stage/trigger', op: 'writeproperty' }] },
  },
  events: { moved: { forms: [{ href: '/stage/moved', op: 'subscribeevent' }] } },
}

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A server with the stage's `values`: each call kept in `asked`, as "METHOD /path"; while
 * `holding`, each read waits, with the value it read, for `release`, and while `holdingWrites`
 * each write; a written value as the device `makes` it; while `refusing`, a write is refused with
 * that reason; while `down`, every call fails. */
function stageServer(values: Record<string, unknown> = {}) {
  const held: { write: boolean; go: () => void }[] = []
  const server = {
    values: { position: 0, speed: 10, state: 'idle', target: 0, ...values } as Record<
      string,
      unknown
    >,
    asked: [] as string[],
    holding: false,
    holdingWrites: false,
    makes: (value: unknown): unknown => value,
    refusing: undefined as string | undefined,
    down: false,
    /** Lets what is held go on: all, the first, or only the writes. */
    release: (only?: 'first' | 'writes') => {
      const chosen =
        only === 'first' ? held.slice(0, 1) : held.filter((one) => only === undefined || one.write)
      for (const one of chosen) {
        held.splice(held.indexOf(one), 1)
        one.go()
      }
    },
    /** How many times `path` was read. */
    reads: (path: string) => server.asked.filter((call) => call === `GET ${path}`).length,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const name = path.slice(path.lastIndexOf('/') + 1)
    const body = request.method === 'PUT' ? (JSON.parse(await request.text()) as unknown) : ''
    server.asked.push(`${request.method} ${path}`)
    if (server.down) return response(json({ detail: 'down' }, 503))
    if (request.method === 'PUT') {
      if (server.holdingWrites) await new Promise<void>((go) => held.push({ write: true, go }))
      if (server.refusing !== undefined) return response(json({ detail: server.refusing }, 422))
      server.values[name] = server.makes(body)
      return response(answers.written)
    }
    const value = path === '/thing_descriptions/' ? { stage: STAGE } : server.values[name]
    if (server.holding) await new Promise<void>((go) => held.push({ write: false, go }))
    return response(json(value))
  })
  return { server, api }
}

/** Lets what the fake server and the store await run, without turning the clock. */
async function settle() {
  await flushPromises()
  await vi.advanceTimersByTimeAsync(0)
  await flushPromises()
}

/** The stage, kept up from a fake server and fake sockets. */
function stage(values: Record<string, unknown> = {}) {
  const { server, api } = stageServer(values)
  const fake = fakeSockets()
  const live = new LiveThing(api, fake.sockets, 'stage', STAGE)
  return { live, server, fake, socket: () => fake.last('stage') }
}

describe("a Thing's store", () => {
  it('has a state for each property, none known, and follows only what can be read', () => {
    const { live, fake } = stage()
    expect(Object.keys(live.properties)).toEqual([
      'position',
      'speed',
      'state',
      'target',
      'secret',
      'trigger',
    ])
    expect(live.properties.speed).toEqual({
      value: undefined,
      known: false,
      stale: false,
      unread: undefined,
      refusal: undefined,
      writing: false,
    })
    const names = ['position', 'speed', 'state', 'target', 'secret', 'trigger']
    expect(names.filter((name) => live.readable(name))).toEqual([
      'position',
      'speed',
      'state',
      'target',
    ])
    expect(() => live.follow('secret')).toThrow('stage has no secret to read')
    expect(() => live.follow('lamp')).toThrow('stage has no lamp to read')
    expect(() => live.follow('trigger')).toThrow('stage has no trigger to read')
    expect(fake.opened).toEqual([])
  })

  it('keeps a property its socket tells: read at once, again when it opens, then told', async () => {
    const { live, server, socket } = stage({ position: 1 })
    live.follow('position')
    await settle()
    expect(server.reads('/stage/position')).toBe(1)
    expect(live.properties.position?.value).toBe(1)
    socket().open()
    await settle()
    expect(socket().sent).toEqual([observing('position')])
    expect(server.reads('/stage/position')).toBe(2)
    socket().tell(valueOf('position', 2))
    expect(live.properties.position).toMatchObject({ value: 2, known: true, stale: false })
    // Told, not polled: no read in ten seconds, and never stale while the socket is open.
    await vi.advanceTimersByTimeAsync(10_000)
    expect(server.reads('/stage/position')).toBe(2)
    expect(live.properties.position?.stale).toBe(false)
  })

  it('reads a value written just before its socket opened, which the server never tells', async () => {
    const { live, server, socket } = stage({ position: 1 })
    live.follow('position')
    await settle()
    // Another client writes it 18 ms before the socket opens (OScope's W2.2).
    server.values.position = 2
    await vi.advanceTimersByTimeAsync(18)
    socket().open()
    await settle()
    expect(live.properties.position?.value).toBe(2)
  })

  it('reads its told properties again each time their socket opens again', async () => {
    const { live, server, fake, socket } = stage({ position: 1 })
    live.follow('position')
    socket().open()
    await settle()
    socket().drop()
    server.values.position = 3
    await vi.advanceTimersByTimeAsync(250)
    expect(fake.opened).toHaveLength(2)
    socket().open()
    await settle()
    expect(socket().sent).toEqual([observing('position')])
    expect(live.properties.position?.value).toBe(3)
  })

  it('shares a property followed twice, and leaves it with its last follower', async () => {
    const { live, server, socket } = stage()
    const first = live.follow('position')
    const second = live.follow('position')
    await settle()
    expect(server.reads('/stage/position')).toBe(1)
    first()
    first()
    expect(socket().closedBy).toBeUndefined()
    second()
    expect(socket().closedBy?.code).toBe(1000)
  })

  it('reads a property it polls at once, then at the quickest interval asked', async () => {
    const { live, server } = stage()
    const leaveSpeed = live.follow('speed')
    await settle()
    expect(server.reads('/stage/speed')).toBe(1)
    expect(live.properties.speed?.value).toBe(10)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/speed')).toBe(2)
    const leaveState = live.follow('state', 300)
    await settle()
    expect(server.reads('/stage/state')).toBe(1)
    await vi.advanceTimersByTimeAsync(300)
    expect([server.reads('/stage/speed'), server.reads('/stage/state')]).toEqual([3, 2])
    leaveState()
    await vi.advanceTimersByTimeAsync(900)
    expect([server.reads('/stage/speed'), server.reads('/stage/state')]).toEqual([3, 2])
    await vi.advanceTimersByTimeAsync(100)
    expect([server.reads('/stage/speed'), server.reads('/stage/state')]).toEqual([4, 2])
    leaveSpeed()
    await vi.advanceTimersByTimeAsync(5_000)
    expect(server.reads('/stage/speed')).toBe(4)
  })

  it('reads what it polls after an event, at most every 250 ms, with one read after a burst', async () => {
    const { live, server, fake, socket } = stage()
    const leave = live.follow('speed')
    await settle()
    // A polled property follows the Thing's events, as an event may be its change.
    socket().open()
    expect(socket().sent).toEqual([subscribing('moved')])
    const moved = (n: number) =>
      socket().tell({ messageType: 'event', data: { moved: { data: n, timestamp: 'T' } } })
    await vi.advanceTimersByTimeAsync(500)
    moved(1)
    await settle()
    expect(server.reads('/stage/speed')).toBe(2)
    // A burst within 250 ms of that read brings one read, 250 ms after it.
    await vi.advanceTimersByTimeAsync(50)
    moved(2)
    await vi.advanceTimersByTimeAsync(50)
    moved(3)
    moved(4)
    await vi.advanceTimersByTimeAsync(149)
    expect(server.reads('/stage/speed')).toBe(2)
    await vi.advanceTimersByTimeAsync(1)
    expect(server.reads('/stage/speed')).toBe(3)
    // Nothing polled, nothing listening: the events are left.
    leave()
    expect(socket().closedBy?.code).toBe(1000)
    expect(fake.opened).toHaveLength(1)
  })

  it('tells each listener its events with their time, and needs no property for it', async () => {
    const { live, socket } = stage()
    const told: ThingEvent[] = []
    const leave = live.onEvent('moved', (event) => told.push(event))
    socket().open()
    expect(socket().sent).toEqual([subscribing('moved')])
    socket().tell({
      messageType: 'event',
      data: { moved: { data: { x: 1 }, timestamp: '2026-12-11T10:00:00.5Z' } },
    })
    expect(told).toEqual([{ data: { x: 1 }, time: '2026-12-11T10:00:00.5Z' }])
    leave()
    expect(socket().closedBy?.code).toBe(1000)
    await settle()
  })

  it('follows a read on its way with one more, not with one for each asked', async () => {
    const { live, server } = stage()
    server.holding = true
    live.follow('speed')
    await settle()
    void live.read('speed')
    void live.read('speed')
    void live.read()
    await settle()
    expect(server.reads('/stage/speed')).toBe(1)
    server.release()
    await settle()
    expect(server.reads('/stage/speed')).toBe(2)
    server.holding = false
    server.release()
    await settle()
    expect(server.reads('/stage/speed')).toBe(2)
  })

  it('keeps a value told while a read was on its way over what the read brings', async () => {
    const { live, server, socket } = stage({ position: 4 })
    live.follow('position')
    await settle()
    server.holding = true
    socket().open()
    await settle()
    socket().tell(valueOf('position', 5))
    server.release()
    await settle()
    expect(live.properties.position?.value).toBe(5)
  })

  it('shows a write at once, then reads what the device made of it', async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    // The device takes the nearest half.
    server.makes = (value) => Math.round(Number(value) * 2) / 2
    const written = live.write('speed', 12.3)
    expect(live.properties.speed).toMatchObject({ value: 12.3, writing: true, refusal: undefined })
    expect(await written).toBe(true)
    expect(live.properties.speed?.writing).toBe(false)
    expect(server.asked).toContain('PUT /stage/speed')
    await settle()
    expect(live.properties.speed?.value).toBe(12.5)
  })

  it("puts a refused write back as it was, with the server's reason", async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    server.refusing = 'the stage goes no faster than 50 mm/s'
    expect(await live.write('speed', 90)).toBe(false)
    expect(live.properties.speed).toMatchObject({
      value: 10,
      known: true,
      writing: false,
      refusal: 'the stage goes no faster than 50 mm/s',
    })
    // A value it takes clears the reason.
    server.refusing = undefined
    expect(await live.write('speed', 20)).toBe(true)
    expect(live.properties.speed?.refusal).toBeUndefined()
    // One never known goes back to unknown.
    server.refusing = 'no'
    expect(await live.write('secret', 'x')).toBe(false)
    expect(live.properties.secret).toMatchObject({ value: undefined, known: false })
    await expect(live.write('state', 'busy')).rejects.toThrow('stage has no state to write')
  })

  it('keeps a value told while a refused write was on its way', async () => {
    const { live, server, socket } = stage({ target: 1 })
    live.follow('target')
    socket().open()
    await settle()
    server.refusing = 'no'
    server.holdingWrites = true
    const written = live.write('target', 9)
    await settle()
    expect(live.properties.target?.value).toBe(9)
    socket().tell(valueOf('target', 2))
    server.release()
    expect(await written).toBe(false)
    expect(live.properties.target).toMatchObject({ value: 2, refusal: 'no', writing: false })
  })

  it('drops what a read brings if it began before a write, and reads again', async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    server.holding = true
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/speed')).toBe(2)
    expect(await live.write('speed', 12)).toBe(true)
    server.holding = false
    server.release()
    await settle()
    // The read begun before the write brought 10; the one after it, 12.
    expect(server.reads('/stage/speed')).toBe(3)
    expect(live.properties.speed?.value).toBe(12)
  })

  it('reads a told property followed while its socket is open once: the socket says it opened', async () => {
    const { live, server, socket } = stage()
    live.follow('position')
    socket().open()
    await settle()
    live.follow('target')
    await settle()
    expect(socket().sent).toEqual([observing('position'), observing('target')])
    expect(server.reads('/stage/target')).toBe(1)
  })

  it("keeps the quickest of a property's intervals, and its rhythm when another joins", async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    await vi.advanceTimersByTimeAsync(500)
    // Another at the same interval: read at once, and the rhythm kept.
    live.follow('state')
    await vi.advanceTimersByTimeAsync(500)
    expect(server.reads('/stage/speed')).toBe(2)
    // A quicker follower of the speed, then gone: the interval is the slower one's again.
    const quick = live.follow('speed', 300)
    await settle()
    await vi.advanceTimersByTimeAsync(300)
    expect(server.reads('/stage/speed')).toBe(4)
    quick()
    await vi.advanceTimersByTimeAsync(300)
    expect(server.reads('/stage/speed')).toBe(4)
    await vi.advanceTimersByTimeAsync(700)
    expect(server.reads('/stage/speed')).toBe(5)
  })

  it('lets a value go stale once nothing follows it, 5 s after the server last confirmed it', async () => {
    const { live, socket } = stage()
    const leaveSpeed = live.follow('speed')
    const leavePosition = live.follow('position')
    socket().open()
    await settle()
    // The speed last read at 3 s; both left at 3.5 s.
    await vi.advanceTimersByTimeAsync(3_500)
    leaveSpeed()
    leavePosition()
    await vi.advanceTimersByTimeAsync(4_499)
    expect([live.properties.speed?.stale, live.properties.position?.stale]).toEqual([false, false])
    await vi.advanceTimersByTimeAsync(1)
    expect([live.properties.speed?.stale, live.properties.position?.stale]).toEqual([true, false])
    await vi.advanceTimersByTimeAsync(500)
    expect(live.properties.position?.stale).toBe(true)
  })

  it('reads nothing after a burst of a property no longer followed', async () => {
    const { live, server, socket } = stage()
    const leave = live.follow('position')
    socket().open()
    await settle()
    // Read when followed, and when its socket opened.
    expect(server.reads('/stage/position')).toBe(2)
    socket().tell(valueOf('position', 1))
    await vi.advanceTimersByTimeAsync(100)
    socket().tell(valueOf('position', 2))
    leave()
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/position')).toBe(2)
  })

  it('clears why a read failed when its socket tells a value', async () => {
    const { live, server, socket } = stage()
    server.down = true
    live.follow('position')
    await settle()
    expect(live.properties.position?.unread).toBe('down')
    socket().open()
    socket().tell(valueOf('position', 7))
    expect(live.properties.position).toMatchObject({ value: 7, unread: undefined })
    await settle()
  })

  it('drops what a read answered during a write brings', async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    server.holdingWrites = true
    const written = live.write('speed', 12)
    await vi.advanceTimersByTimeAsync(1_000)
    await settle()
    expect(server.reads('/stage/speed')).toBe(2)
    expect(live.properties.speed?.value).toBe(12)
    server.release()
    expect(await written).toBe(true)
  })

  it('drops what a read begun during a write brings, if it answers after, and reads again', async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    server.holding = true
    server.holdingWrites = true
    const written = live.write('speed', 12)
    await settle()
    // Read at 1 s, during the write: the server's 10, answered after the write.
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/speed')).toBe(2)
    server.release('writes')
    expect(await written).toBe(true)
    server.release('first')
    await settle()
    expect(live.properties.speed?.value).toBe(12)
    server.holding = false
    server.release()
    await settle()
    expect(server.reads('/stage/speed')).toBe(3)
    expect(live.properties.speed?.value).toBe(12)
  })

  it('is writing until its last write ends', async () => {
    const { live, server } = stage()
    live.follow('speed')
    await settle()
    server.holdingWrites = true
    const first = live.write('speed', 11)
    const second = live.write('speed', 12)
    await settle()
    server.release('first')
    expect(await first).toBe(true)
    expect(live.properties.speed).toMatchObject({ value: 12, writing: true })
    server.release()
    expect(await second).toBe(true)
    expect(live.properties.speed?.writing).toBe(false)
  })

  it('reads no told property after its write is taken: its socket tells what the device made', async () => {
    const { live, server, socket } = stage()
    live.follow('target')
    socket().open()
    await settle()
    expect(server.reads('/stage/target')).toBe(2)
    expect(await live.write('target', 5)).toBe(true)
    await settle()
    expect(server.reads('/stage/target')).toBe(2)
  })

  it('marks a value stale once the server has not confirmed it for 5 s', async () => {
    const { live, server, socket } = stage()
    live.follow('speed')
    live.follow('position')
    socket().open()
    await settle()
    server.down = true
    await vi.advanceTimersByTimeAsync(4_999)
    expect(live.properties.speed).toMatchObject({ value: 10, stale: false, unread: 'down' })
    await vi.advanceTimersByTimeAsync(1)
    expect(live.properties.speed?.stale).toBe(true)
    // Its socket open, the position is never stale; closed, it is, 5 s later.
    expect(live.properties.position?.stale).toBe(false)
    socket().drop()
    await vi.advanceTimersByTimeAsync(4_999)
    expect(live.properties.position?.stale).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect(live.properties.position?.stale).toBe(true)
    // Back: read, and fresh.
    server.down = false
    await vi.advanceTimersByTimeAsync(1_000)
    socket().open()
    await settle()
    expect(live.properties.speed).toMatchObject({ stale: false, unread: undefined })
    expect(live.properties.position?.stale).toBe(false)
  })

  it('reads nothing it follows while the server is lost, and what it polls once back', async () => {
    const { live, server, socket } = stage()
    live.lose(true)
    live.lose(true)
    live.follow('speed')
    live.follow('position')
    await vi.advanceTimersByTimeAsync(5_000)
    expect(server.asked).toEqual([])
    live.lose(false)
    live.lose(false)
    await settle()
    // What is polled at once; what its socket keeps when it opens.
    expect([server.reads('/stage/speed'), server.reads('/stage/position')]).toEqual([1, 0])
    socket().open()
    await settle()
    expect(server.reads('/stage/position')).toBe(1)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/speed')).toBe(2)
  })

  it('puts off the read after a burst with each value of it, and counts 250 ms apart as none', async () => {
    const { live, server, socket } = stage({ position: 0 })
    live.follow('position')
    socket().open()
    await settle()
    // Values exactly 250 ms apart are no burst: nothing is read.
    socket().tell(valueOf('position', 1))
    await vi.advanceTimersByTimeAsync(250)
    socket().tell(valueOf('position', 2))
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/position')).toBe(2)
    // Three 100 ms apart: one read, 250 ms after the last, none 250 ms after the second.
    socket().tell(valueOf('position', 3))
    await vi.advanceTimersByTimeAsync(100)
    socket().tell(valueOf('position', 4))
    await vi.advanceTimersByTimeAsync(100)
    socket().tell(valueOf('position', 5))
    await vi.advanceTimersByTimeAsync(249)
    expect(server.reads('/stage/position')).toBe(2)
    await vi.advanceTimersByTimeAsync(1)
    await settle()
    expect(server.reads('/stage/position')).toBe(3)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/position')).toBe(3)
  })

  it('reads a told property 250 ms after a burst of its values, in case its last was dropped', async () => {
    const { live, server, socket } = stage({ position: 0 })
    live.follow('position')
    socket().open()
    await settle()
    // Values a second apart are no burst.
    socket().tell(valueOf('position', 1))
    await vi.advanceTimersByTimeAsync(1_000)
    socket().tell(valueOf('position', 2))
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/position')).toBe(2)
    // A burst, 100 ms apart, whose last value, 4, the server dropped.
    server.values.position = 4
    socket().tell(valueOf('position', 3))
    await vi.advanceTimersByTimeAsync(100)
    socket().tell(valueOf('position', 3.5))
    await vi.advanceTimersByTimeAsync(249)
    expect(server.reads('/stage/position')).toBe(2)
    await vi.advanceTimersByTimeAsync(1)
    await settle()
    expect(server.reads('/stage/position')).toBe(3)
    expect(live.properties.position?.value).toBe(4)
  })
})

/** An app with the store's pinia, a fake server, fake sockets and a connection through them, and a
 * component that runs `use` while it is mounted. */
function withApp(use: () => void, api: Api, sockets: Sockets) {
  const root = document.createElement('div')
  const app: App = createApp(defineComponent({ setup: () => (use(), () => h('p')) }))
  app
    .use(createPinia())
    .provide(API, api)
    .provide(SOCKETS, sockets)
    .provide(CONNECTION, new Connection(api, sockets))
  app.mount(root)
  return app
}

describe('the Things', () => {
  it('reads their descriptions once, and again after a failure', async () => {
    const { server, api } = stageServer()
    const fake = fakeSockets()
    let things: ReturnType<typeof useThings> | undefined
    const app = withApp(() => (things = useThings()), api, fake.sockets)
    const store = things!
    expect(store.thing('stage')).toBeUndefined()
    server.down = true
    await expect(store.load()).rejects.toThrow('down')
    expect(store.unread).toBe('down')
    server.down = false
    await Promise.all([store.load(), store.load()])
    expect(server.reads('/thing_descriptions/')).toBe(2)
    expect(store.unread).toBeUndefined()
    expect(store.thing('stage')?.description).toEqual(STAGE)
    expect(store.thing('stage')).toBe(store.thing('stage'))
    expect(store.thing('lamp')).toBeUndefined()
    app.unmount()
  })

  it('keeps a property up while the component that uses it lasts, and writes it', async () => {
    const { server, api } = stageServer()
    const fake = fakeSockets()
    let used: ReturnType<typeof useProperty> | undefined
    const app = withApp(() => (used = useProperty('stage', 'speed', 500)), api, fake.sockets)
    expect(used?.state.value).toBeUndefined()
    await settle()
    expect(used?.state.value).toMatchObject({ value: 10, known: true })
    await vi.advanceTimersByTimeAsync(500)
    expect(server.reads('/stage/speed')).toBe(2)
    expect(await used?.write(11)).toBe(true)
    await settle()
    expect(used?.state.value?.value).toBe(11)
    expect(server.reads('/stage/speed')).toBe(3)
    app.unmount()
    await vi.advanceTimersByTimeAsync(5_000)
    expect(server.reads('/stage/speed')).toBe(3)
  })

  it("keeps the newest of a Thing's events while the component that uses them lasts", async () => {
    const { api } = stageServer()
    const fake = fakeSockets()
    let told: ReturnType<typeof useEvents> | undefined
    const app = withApp(() => (told = useEvents('stage', 'moved', 2)), api, fake.sockets)
    await settle()
    fake.last('stage').open()
    for (const n of [1, 2, 3]) {
      fake
        .last('stage')
        .tell({ messageType: 'event', data: { moved: { data: n, timestamp: 'T' } } })
    }
    expect(told?.value.map((event) => event.data)).toEqual([2, 3])
    app.unmount()
    expect(fake.last('stage').closedBy?.code).toBe(1000)
  })

  it('reads nothing while the connection is Lost, and what it polls at once when back', async () => {
    const { server, api } = stageServer()
    const fake = fakeSockets()
    let used: ReturnType<typeof useProperty> | undefined
    const app = withApp(() => (used = useProperty('stage', 'speed')), api, fake.sockets)
    await settle()
    expect(server.reads('/stage/speed')).toBe(1)
    const status = () => fake.last('status')
    status().open()
    status().tell(valueOf('status', { level: 'ok' }))
    status().drop(1001)
    await vi.advanceTimersByTimeAsync(10_000)
    expect(server.reads('/stage/speed')).toBe(1)
    expect(used?.state.value?.stale).toBe(true)
    status().open()
    status().tell(valueOf('status', { level: 'ok' }))
    await settle()
    expect(server.reads('/stage/speed')).toBe(2)
    expect(used?.state.value?.stale).toBe(false)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(server.reads('/stage/speed')).toBe(3)
    app.unmount()
  })

  it('reads nothing for a Thing first used while the connection is Lost', async () => {
    const { server, api } = stageServer()
    const fake = fakeSockets()
    let things: ReturnType<typeof useThings> | undefined
    const app = withApp(() => (things = useThings()), api, fake.sockets)
    await things?.load()
    const status = fake.last('status')
    status.open()
    status.tell(valueOf('status', { level: 'ok' }))
    status.drop(1001)
    things?.thing('stage')?.follow('speed')
    await vi.advanceTimersByTimeAsync(2_000)
    expect(server.reads('/stage/speed')).toBe(0)
    app.unmount()
  })

  it('follows nothing for a component gone before the descriptions were read', async () => {
    const { server, api } = stageServer()
    server.holding = true
    const fake = fakeSockets()
    const app = withApp(
      () => {
        useProperty('stage', 'speed')
        useEvents('stage', 'moved')
      },
      api,
      fake.sockets,
    )
    await settle()
    app.unmount()
    server.holding = false
    server.release()
    await settle()
    expect(server.reads('/stage/speed')).toBe(0)
    expect(fake.opened.map((socket) => socket.url)).toEqual(['ws://tetera.test/status/ws'])
  })
})
