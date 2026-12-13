import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { effectScope, ref } from 'vue'
import { answering, response, silent, type Recorded } from '../../../test/fetch'
import { NEAR, useOutlines, type Asked } from './useOutlines'

const asking = (artifact: string): Asked => ({
  artifact,
  name: `outlines ${artifact}`,
  dataset: 'kidney',
  path: `artifacts/${artifact}/annotations.json`,
})
const A = asking('a')
const B = asking('b')

/** A file of boxes, each `[x, y, side]`. */
const file = (...boxes: [number, number, number][]): Recorded => ({
  status: 200,
  type: 'application/json',
  body: {
    width: 100,
    height: 80,
    shapes: boxes.map(([x, y, side]) => ({
      at: { shape: 'box', x, y, width: side, height: side },
    })),
  },
})
const FILES: Record<string, Recorded> = {
  a: file([0, 0, 10], [20, 20, 10]),
  b: file([5, 5, 10]),
}

/** `useOutlines` in a scope of its own, asked what `asked` holds. */
function outlines(answer: (request: Request) => Recorded | Promise<Response>, first: Asked[] = []) {
  const { api, asked: requests } = answering(answer)
  const asked = ref<Asked[]>(first)
  const scope = effectScope()
  const found = scope.run(() => useOutlines(api, () => asked.value))!
  const paths = () => requests.map(({ url }) => new URL(url).pathname)
  return { found, asked, requests, paths, scope }
}
const byFile = (request: Request) => FILES[new URL(request.url).pathname.split('/')[7]!]!

describe('the outlines chosen', () => {
  it('are read from their files, and shown in the order asked', async () => {
    const { found, asked, paths } = outlines(byFile)
    asked.value = [B, A]
    await flushPromises()
    expect(paths()).toEqual([
      '/api/v1/datasets/kidney/files/artifacts/b/annotations.json',
      '/api/v1/datasets/kidney/files/artifacts/a/annotations.json',
    ])
    expect(found.shown.value.map(({ artifact, name }) => [artifact, name])).toEqual([
      ['b', 'outlines b'],
      ['a', 'outlines a'],
    ])
    expect(found.shown.value[1]!.outlines.outlines.map(({ box }) => box.left)).toEqual([0, 20])
    expect(found.shown.value[1]!.outlines.width).toBe(100)
  })

  it('are read at once when asked for from the start', async () => {
    const { found, paths } = outlines(byFile, [A])
    await flushPromises()
    expect(paths()).toHaveLength(1)
    expect(found.shown.value.map(({ artifact }) => artifact)).toEqual(['a'])
  })

  it('are read once while they are being read, as more are asked for', async () => {
    const { asked, paths, requests } = outlines((request) =>
      request.url.includes('/a/') ? silent(request) : FILES.b!,
    )
    asked.value = [A]
    await flushPromises()
    asked.value = [A, B]
    await flushPromises()
    expect(paths().map((path) => path.split('/')[7])).toEqual(['a', 'b'])
    expect(requests[0]!.signal.aborted).toBe(false)
  })

  it('are read once again, asked for again while a read let go is ending', async () => {
    const held: ((one: Response) => void)[] = []
    const { asked, paths } = outlines((request) =>
      request.url.includes('/a/')
        ? new Promise<Response>((resolve) => held.push(resolve))
        : FILES.b!,
    )
    asked.value = [A]
    await flushPromises()
    asked.value = []
    await flushPromises()
    asked.value = [A]
    await flushPromises()
    // The first read, let go, ends while the second is still being read.
    held[0]!(response(FILES.a!))
    await flushPromises()
    asked.value = [A, B]
    await flushPromises()
    expect(paths().map((path) => path.split('/')[7])).toEqual(['a', 'a', 'b'])
  })

  it('are each read once while they are asked for', async () => {
    const { found, asked, paths } = outlines(byFile)
    asked.value = [A]
    await flushPromises()
    asked.value = [A, B]
    await flushPromises()
    asked.value = [B, A]
    await flushPromises()
    expect(paths()).toHaveLength(2)
    expect(found.shown.value.map(({ artifact }) => artifact)).toEqual(['b', 'a'])
  })

  it('are let go once they aren’t, and read again when they are', async () => {
    const { found, asked, paths } = outlines(byFile)
    asked.value = [A, B]
    await flushPromises()
    asked.value = [B]
    await flushPromises()
    expect(found.shown.value.map(({ artifact }) => artifact)).toEqual(['b'])
    asked.value = [A, B]
    await flushPromises()
    expect(paths()).toHaveLength(3)
    expect(found.shown.value.map(({ artifact }) => artifact)).toEqual(['a', 'b'])
  })

  it('stop being read once they aren’t asked for', async () => {
    const { asked, requests } = outlines((request) =>
      request.url.includes('/a/') ? silent(request) : FILES.b!,
    )
    asked.value = [A, B]
    await flushPromises()
    asked.value = [B]
    await flushPromises()
    expect(requests.map(({ signal }) => signal.aborted)).toEqual([true, false])
  })

  it('aren’t shown, nor read as had, when their file comes after they were let go', async () => {
    let answer: (one: Response) => void = () => undefined
    const { found, asked, paths } = outlines((request) =>
      paths().length === 1
        ? new Promise<Response>((resolve) => (answer = resolve))
        : byFile(request),
    )
    asked.value = [A]
    await flushPromises()
    asked.value = []
    await flushPromises()
    answer(response(FILES.a!))
    await flushPromises()
    expect(found.shown.value).toEqual([])
    expect(found.unread.value).toBeUndefined()
    asked.value = [A]
    await flushPromises()
    expect(paths()).toHaveLength(2)
    expect(found.shown.value).toHaveLength(1)
  })

  it('say why one couldn’t be read, until the outlines asked for change', async () => {
    const { found, asked } = outlines((request) =>
      request.url.includes('/a/')
        ? { status: 200, type: 'application/json', body: { width: 3 } }
        : FILES.b!,
    )
    asked.value = [A, B]
    await flushPromises()
    expect(found.unread.value).toBe('not an annotations file: it has no width, height and shapes')
    expect(found.shown.value.map(({ artifact }) => artifact)).toEqual(['b'])
    asked.value = [B]
    await flushPromises()
    expect(found.unread.value).toBeUndefined()
  })

  it('say why when the server refuses one', async () => {
    const { found, asked } = outlines(() => ({
      status: 404,
      type: 'application/problem+json',
      body: { title: 'Not found', status: 404, detail: 'not_found: no such file' },
    }))
    asked.value = [A]
    await flushPromises()
    expect(found.unread.value).toContain('no such file')
  })

  it('don’t say why one failed once it was let go', async () => {
    let refuse: (why: Error) => void = () => undefined
    const { found, asked } = outlines(() => new Promise<Response>((_, reject) => (refuse = reject)))
    asked.value = [A]
    await flushPromises()
    asked.value = []
    await flushPromises()
    refuse(new Error('too late'))
    await flushPromises()
    expect(found.unread.value).toBeUndefined()
  })

  it('stop being read as the page goes', async () => {
    const { asked, requests, scope } = outlines(silent)
    asked.value = [A, B]
    await flushPromises()
    scope.stop()
    expect(requests.map(({ signal }) => signal.aborted)).toEqual([true, true])
  })
})

describe('the outline chosen', () => {
  it('is the one under a click, of the last set that has one there', async () => {
    const { found, asked } = outlines(byFile)
    asked.value = [A, B]
    await flushPromises()
    found.pick({ x: 8, y: 8 }, 1)
    expect(found.chosen.value).toEqual({ artifact: 'b', index: 0 })
    found.pick({ x: 2, y: 2 }, 1)
    expect(found.chosen.value).toEqual({ artifact: 'a', index: 0 })
    found.pick({ x: 25, y: 25 }, 1)
    expect(found.chosen.value).toEqual({ artifact: 'a', index: 1 })
    found.pick({ x: 50, y: 50 }, 1)
    expect(found.chosen.value).toBeUndefined()
  })

  it('is within so many CSS pixels of one that doesn’t close', async () => {
    const { found, asked } = outlines(() => ({
      status: 200,
      type: 'application/json',
      body: { width: 100, height: 80, shapes: [{ at: { shape: 'point', x: 50, y: 50 } }] },
    }))
    asked.value = [A]
    await flushPromises()
    expect(NEAR).toBe(4)
    found.pick({ x: 52, y: 50 }, 2)
    expect(found.chosen.value).toEqual({ artifact: 'a', index: 0 })
    found.pick({ x: 52.1, y: 50 }, 2)
    expect(found.chosen.value).toBeUndefined()
  })

  it('is none once its outlines aren’t shown', async () => {
    const { found, asked } = outlines(byFile)
    asked.value = [A, B]
    await flushPromises()
    found.pick({ x: 2, y: 2 }, 1)
    asked.value = [B]
    await flushPromises()
    expect(found.chosen.value).toBeUndefined()
  })
})
