// An upload (P4.08c′) by an XMLHttpRequest by hand: the file sent as the body under its name, its
// bytes told as they go, the file staged, each refusal the server makes, no answer, and its
// caller's abort; and an extension's package (P4.11b″), sent to the extensions' own route, and
// installed.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { failure } from '../../test/fetch'
import { fakeUploads } from '../../test/uploads'
import { Api } from './client'
import { install, upload } from './uploads'

const api = new Api('http://tetera.test')
const file = (name = 'my cells.png', size = 1_000) => new File([new Uint8Array(size)], name)

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('an upload', () => {
  it('sends the file as its body, under its name, and tells its bytes as they go', async () => {
    const { last } = fakeUploads()
    const told: [number, number][] = []
    const sending = file()
    const staging = upload(api, sending, { sent: (bytes, of) => told.push([bytes, of]) })
    const request = last()
    expect(request.method).toBe('POST')
    expect(request.url).toBe('http://tetera.test/api/v1/uploads?name=my%20cells.png')
    expect(request.headers['content-type']).toBe('application/octet-stream')
    expect(request.body).toBe(sending)
    request.progress(400, 1_000)
    request.progress(1_000, 1_000)
    // A length the browser doesn't know is the file's own.
    request.progress(700, 0, false)
    expect(told).toEqual([
      [400, 1_000],
      [1_000, 1_000],
      [700, 1_000],
    ])
    request.answer(201, { id: 'u-1', name: 'my cells.png', bytes: 1_000 })
    expect(await staging).toEqual({ id: 'u-1', name: 'my cells.png', bytes: 1_000 })
  })

  it('names a file of any characters', async () => {
    const { last } = fakeUploads()
    void upload(api, file('a&b=c?#.tif')).catch(() => undefined)
    expect(last().url).toBe('http://tetera.test/api/v1/uploads?name=a%26b%3Dc%3F%23.tif')
  })

  it('fails as the server refuses it, in its words', async () => {
    const cases = [
      [413, 'too_large', 'the file is larger than 4294967296 bytes', 'refused'],
      [422, 'invalid_argument', 'a file named "CON.png": Windows keeps that name', 'invalid'],
      [507, 'no_room', 'the scratch disk has 5 bytes free', 'server'],
    ] as const
    for (const [status, kind, error, as] of cases) {
      const { last } = fakeUploads()
      const staging = upload(api, file())
      last().answer(status, { kind, error })
      const e = await failure(staging)
      expect([e.kind, e.status, e.message]).toEqual([as, status, error])
      expect(e.body).toEqual({ kind, error })
    }
  })

  it("fails as the server's answer can't be read, or there is none", async () => {
    const { last } = fakeUploads()
    let staging = upload(api, file())
    last().answer(201, { id: 'u-1' })
    let e = await failure(staging)
    // The route named without the file's name.
    expect([e.kind, e.message]).toEqual(['server', "the answer to /api/v1/uploads can't be read"])
    // An upload is staged, 201: what any other success says isn't read.
    staging = upload(api, file())
    last().answer(200, { id: 'u-1', name: 'x.png', bytes: 3 })
    e = await failure(staging)
    expect([e.kind, e.status]).toEqual(['server', 200])
    staging = upload(api, file())
    last().answer(201, { name: 'x.png', bytes: 3 })
    expect((await failure(staging)).kind).toBe('server')
    staging = upload(api, file())
    last().answer(200, 'staged')
    expect((await failure(staging)).kind).toBe('server')
    staging = upload(api, file())
    last().answer(500, 'it broke')
    expect((await failure(staging)).message).toBe('it broke')
    staging = upload(api, file())
    last().fail()
    expect((await failure(staging)).kind).toBe('network')
  })

  it('stops at its caller’s abort, and is never sent once given up', async () => {
    const { made, last } = fakeUploads()
    const stopping = new AbortController()
    const staging = upload(api, file(), { signal: stopping.signal })
    stopping.abort()
    expect(last().aborted).toBe(true)
    expect((await failure(staging)).kind).toBe('aborted')
    const gone = await failure(upload(api, file(), { signal: stopping.signal }))
    expect(gone.kind).toBe('aborted')
    expect(made).toHaveLength(1)
  })
})

describe("an extension's package", () => {
  const installed = { id: 'fixture', version: '0.2.0', sha256: 'ab12', changed: true }

  it('is sent to the extensions’ route as the body, its bytes told, and installed', async () => {
    const { last } = fakeUploads()
    const told: [number, number][] = []
    const sending = file('fixture-0.2.0.tetx', 2_000)
    const installing = install(api, sending, { sent: (bytes, of) => told.push([bytes, of]) })
    const request = last()
    expect(request.method).toBe('POST')
    expect(request.url).toBe('http://tetera.test/extensions/packages')
    expect(request.headers['content-type']).toBe('application/octet-stream')
    expect(request.body).toBe(sending)
    request.progress(500, 2_000)
    expect(told).toEqual([[500, 2_000]])
    request.answer(200, installed)
    expect(await installing).toEqual(installed)
  })

  it('fails as the server refuses it, in its words', async () => {
    const cases = [
      [413, 'too_large', 'the package is larger than 268435456 bytes', 'refused'],
      [422, 'invalid_argument', 'the package has no manifest', 'invalid'],
      [409, 'busy', 'an install is under way', 'refused'],
    ] as const
    for (const [status, kind, error, as] of cases) {
      const { last } = fakeUploads()
      const installing = install(api, file())
      last().answer(status, { kind, error })
      const e = await failure(installing)
      expect([e.kind, e.status, e.message]).toEqual([as, status, error])
    }
  })

  it("fails as the answer can't be read: an upload's, or one with a part missing", async () => {
    const { last } = fakeUploads()
    let installing = install(api, file())
    last().answer(201, { id: 'u-1', name: 'x.tetx', bytes: 3 })
    let e = await failure(installing)
    expect([e.kind, e.message]).toEqual([
      'server',
      "the answer to /extensions/packages can't be read",
    ])
    for (const part of ['id', 'version', 'sha256', 'changed'] as const) {
      const rest: Partial<typeof installed> = { ...installed }
      delete rest[part]
      installing = install(api, file())
      last().answer(200, rest)
      e = await failure(installing)
      expect(e.kind, part).toBe('server')
    }
    installing = install(api, file())
    last().answer(200, { ...installed, changed: 'yes' })
    expect((await failure(installing)).kind).toBe('server')
    // A package is installed, 200: what any other success says isn't read.
    installing = install(api, file())
    last().answer(201, installed)
    e = await failure(installing)
    expect([e.kind, e.status]).toEqual(['server', 201])
  })
})
