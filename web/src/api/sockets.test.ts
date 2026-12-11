// The Things' sockets (P4.03b) on a hand-turned clock, against fake sockets the test answers as
// the server would: shared, asking for each name once and again at each opening, telling each
// listener what it follows, and opening again after growing waits.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { fakeSockets, observing, subscribing, valueOf } from '../../test/sockets'
import { FIRST_WAIT, LONGEST_WAIT, socketUrl, type Listener } from './sockets'

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  vi.useRealTimers()
})

/** A listener that keeps what it is told, in order. */
function keeping() {
  const told: unknown[][] = []
  const listener: Required<Listener> = {
    opened: () => told.push(['opened']),
    property: (name, value) => told.push(['property', name, value]),
    event: (name, data, time) => told.push(['event', name, data, time]),
    closed: () => told.push(['closed']),
    refused: (name, why) => told.push(['refused', name, why]),
  }
  return { told, listener }
}

describe("a Thing's socket", () => {
  it("is at the Thing's address, ws or wss as the server's origin is http or https", () => {
    expect(socketUrl('http://127.0.0.1:8310', 'stage')).toBe('ws://127.0.0.1:8310/stage/ws')
    // A name's `?` would otherwise begin a query.
    expect(socketUrl('https://lab.example/', 'a?b')).toBe('wss://lab.example/a%3Fb/ws')
  })

  it('opens with its first listener, and is shared by the next', () => {
    const { sockets, opened } = fakeSockets()
    sockets.follow('stage', { properties: ['position'] }, {})
    sockets.follow('stage', { properties: ['moving'] }, {})
    sockets.follow('camera', { properties: ['streaming'] }, {})
    expect(opened.map((socket) => socket.url)).toEqual([
      'ws://tetera.test/stage/ws',
      'ws://tetera.test/camera/ws',
    ])
    expect(sockets.isOpen('stage')).toBe(false)
    opened[0]?.open()
    expect([sockets.isOpen('stage'), sockets.isOpen('camera')]).toEqual([true, false])
  })

  it('asks, once open, for each name its listeners follow, once, each in a message of its own', () => {
    const { sockets, last } = fakeSockets()
    const one = keeping()
    const two = keeping()
    sockets.follow('jobs', { properties: ['active'], events: ['changed'] }, one.listener)
    sockets.follow('jobs', { properties: ['active'] }, two.listener)
    const socket = last('jobs')
    expect(socket.sent).toEqual([])
    socket.open()
    expect(socket.sent).toEqual([observing('active'), subscribing('changed')])
    expect([one.told, two.told]).toEqual([[['opened']], [['opened']]])
  })

  it('asks at once for what a listener joining an open socket follows, and tells it it opened', () => {
    const { sockets, last } = fakeSockets()
    sockets.follow('stage', { properties: ['position'] }, {})
    last('stage').open()
    const late = keeping()
    sockets.follow('stage', { properties: ['position', 'moving'] }, late.listener)
    expect(last('stage').sent).toEqual([observing('position'), observing('moving')])
    expect(late.told).toEqual([['opened']])
  })

  it('tells each listener only what it follows: values, events with their time, refusals', () => {
    const { sockets, last } = fakeSockets()
    const position = keeping()
    const changes = keeping()
    sockets.follow('stage', { properties: ['position'] }, position.listener)
    sockets.follow('stage', { properties: ['camera'], events: ['moved'] }, changes.listener)
    const socket = last('stage')
    socket.open()
    socket.tell(valueOf('position', { x: 1 }))
    socket.tell(valueOf('moving', true))
    const time = '2026-12-11T18:00:00.000000Z'
    socket.tell({ messageType: 'event', data: { moved: { data: { x: 2 }, timestamp: time } } })
    socket.tell({
      messageType: 'response',
      operation: 'observeproperty',
      name: 'camera',
      error: {
        status: '404',
        title: 'Not Found',
        detail: "No property found with the name 'camera'.",
      },
    })
    // An event refused is told to who follows the event, not a property of its name.
    for (const name of ['position', 'moved']) {
      socket.tell({
        messageType: 'response',
        operation: 'subscribeevent',
        name,
        error: { status: '404', title: 'Not Found' },
      })
    }
    expect(position.told).toEqual([['opened'], ['property', 'position', { x: 1 }]])
    expect(changes.told).toEqual([
      ['opened'],
      ['event', 'moved', { x: 2 }, time],
      ['refused', 'camera', "No property found with the name 'camera'."],
      ['refused', 'moved', 'Not Found'],
    ])
  })

  it('passes over what it does not read: not JSON, an action, an unknown operation, an event without data', () => {
    const { sockets, last } = fakeSockets()
    const one = keeping()
    sockets.follow('stage', { properties: ['position'], events: ['moved'] }, one.listener)
    const socket = last('stage')
    socket.open()
    socket.tell('not JSON')
    socket.tell(['a list'])
    socket.tell({ messageType: 'actionStatus', data: { 'action name': 'home', status: {} } })
    socket.tell({ messageType: 'response', operation: 'invokeaction', name: 'position' })
    socket.tell({ messageType: 'event', data: { moved: 3 } })
    socket.tell({ messageType: 'propertyStatus', data: 'position' })
    expect(one.told).toEqual([['opened']])
  })

  it('closes after its last listener leaves, and is heard no more', () => {
    const { sockets, opened, last } = fakeSockets()
    const one = keeping()
    const leaveOne = sockets.follow('stage', { properties: ['position'] }, one.listener)
    const leaveTwo = sockets.follow('stage', { properties: ['moving'] }, {})
    const socket = last('stage')
    socket.open()
    leaveOne()
    leaveOne()
    socket.tell(valueOf('position', 1))
    expect(socket.closedBy).toBeUndefined()
    leaveTwo()
    expect(socket.closedBy).toEqual({ code: 1000, reason: 'no one follows the Thing' })
    expect(sockets.isOpen('stage')).toBe(false)
    socket.drop(1000)
    vi.advanceTimersByTime(LONGEST_WAIT)
    expect(opened).toHaveLength(1)
    expect(one.told).toEqual([['opened']])
    // Followed again, it is a new socket.
    sockets.follow('stage', { properties: ['position'] }, {})
    expect(opened).toHaveLength(2)
  })

  it('opens again after 250 ms, each wait twice the last, up to 10 s', () => {
    const { sockets, opened, last } = fakeSockets()
    sockets.follow('stage', { properties: ['position'] }, {})
    last('stage').drop()
    const waits: number[] = []
    for (let tries = 0; tries < 8; tries++) {
      const before = opened.length
      let waited = 0
      while (opened.length === before) {
        vi.advanceTimersByTime(1)
        waited++
      }
      waits.push(waited)
      last('stage').drop()
    }
    expect(waits).toEqual([250, 500, 1_000, 2_000, 4_000, 8_000, 10_000, 10_000])
    expect(FIRST_WAIT).toBe(250)
  })

  it('waits 250 ms again after it stayed open 5 s, but not after a shorter time open', () => {
    const { sockets, opened, last } = fakeSockets()
    sockets.follow('stage', { properties: ['position'] }, {})
    last('stage').drop()
    vi.advanceTimersByTime(250)
    last('stage').drop()
    vi.advanceTimersByTime(500)
    // Open for less than 5 s: the next wait is still twice the last, 1 s.
    last('stage').open()
    vi.advanceTimersByTime(4_999)
    last('stage').drop()
    vi.advanceTimersByTime(999)
    expect(opened).toHaveLength(3)
    vi.advanceTimersByTime(1)
    expect(opened).toHaveLength(4)
    // Open for 5 s: the first wait again.
    last('stage').open()
    vi.advanceTimersByTime(5_000)
    last('stage').drop()
    vi.advanceTimersByTime(249)
    expect(opened).toHaveLength(4)
    vi.advanceTimersByTime(1)
    expect(opened).toHaveLength(5)
  })

  it('tells its listeners it closed, and asks again for all they follow when it opens again', () => {
    const { sockets, opened, last } = fakeSockets()
    const one = keeping()
    sockets.follow('jobs', { properties: ['active'], events: ['changed'] }, one.listener)
    const leaving = sockets.follow('jobs', { properties: ['gone'] }, {})
    last('jobs').open()
    last('jobs').drop(1001)
    expect(one.told).toEqual([['opened'], ['closed']])
    // Left while closed: not asked for again.
    leaving()
    vi.advanceTimersByTime(FIRST_WAIT)
    expect(opened).toHaveLength(2)
    last('jobs').open()
    expect(last('jobs').sent).toEqual([observing('active'), subscribing('changed')])
    expect(one.told).toEqual([['opened'], ['closed'], ['opened']])
    last('jobs').tell(valueOf('active', []))
    expect(one.told.at(-1)).toEqual(['property', 'active', []])
  })

  it('opens one socket only for a listener that joins while it waits, when the wait ends', () => {
    const { sockets, opened, last } = fakeSockets()
    sockets.follow('stage', { properties: ['position'] }, {})
    last('stage').drop()
    const late = keeping()
    sockets.follow('stage', { properties: ['moving'] }, late.listener)
    expect(opened).toHaveLength(1)
    vi.advanceTimersByTime(FIRST_WAIT)
    expect(opened).toHaveLength(2)
    last('stage').open()
    expect(last('stage').sent).toEqual([observing('position'), observing('moving')])
    expect(late.told).toEqual([['opened']])
  })

  it('starts from the first wait again when followed anew, after all had left', () => {
    const { sockets, opened, last } = fakeSockets()
    const leave = sockets.follow('stage', { properties: ['position'] }, {})
    for (const wait of [0, 250, 500, 1_000]) {
      vi.advanceTimersByTime(wait)
      last('stage').drop()
    }
    leave()
    sockets.follow('stage', { properties: ['position'] }, {})
    expect(opened).toHaveLength(5)
    last('stage').drop()
    vi.advanceTimersByTime(249)
    expect(opened).toHaveLength(5)
    vi.advanceTimersByTime(1)
    expect(opened).toHaveLength(6)
  })

  it('tells nothing of a socket that failed to open, and opens no more once left in its wait', () => {
    const { sockets, opened, last } = fakeSockets()
    const one = keeping()
    const leave = sockets.follow('stage', { properties: ['position'] }, one.listener)
    last('stage').drop()
    expect(one.told).toEqual([])
    leave()
    vi.advanceTimersByTime(LONGEST_WAIT)
    expect(opened).toHaveLength(1)
  })

  it('hears nothing more of a socket it has dropped, though the old one goes on', () => {
    const { sockets, last } = fakeSockets()
    const one = keeping()
    sockets.follow('stage', { properties: ['position'] }, one.listener)
    const first = last('stage')
    first.open()
    first.drop()
    const onopen = first.onopen
    expect([onopen, first.onmessage, first.onclose, first.onerror]).toEqual([
      null,
      null,
      null,
      null,
    ])
    expect(sockets.isOpen('stage')).toBe(false)
    expect(one.told).toEqual([['opened'], ['closed']])
  })
})
