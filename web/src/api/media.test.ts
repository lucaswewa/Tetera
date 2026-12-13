// @vitest-environment node
// The media routes (P4.03a′): their addresses, a volume's header and voxels read from the
// server's own bytes, a DZI file read, and each call's answer and refusal, given the answers a
// server gave (`test/media.json`, held to a real server by `e2e/media.spec.ts`).
import { describe, expect, it } from 'vitest'
import { answering, failure, silent } from '../../test/fetch'
import media from '../../test/media.json'
import { Api } from './client'
import {
  brick,
  brickPath,
  datasetFile,
  dzi,
  dziPath,
  filePath,
  HEADER,
  logFile,
  logFilePath,
  metaPath,
  readDzi,
  readHeader,
  readVoxels,
  slice,
  slicePath,
  thumbnail,
  thumbnailPath,
  tile,
  tilePath,
  volumeMeta,
} from './media'

/** `hex`'s bytes. */
const bytesOf = (hex: string) => Uint8Array.from(hex.match(/../g) ?? [], (b) => parseInt(b, 16))

/** A slice's answer: the server's header, then `samples`. */
function answer(header: string, samples: ArrayBufferView): ArrayBuffer {
  const bytes = new Uint8Array(HEADER + samples.byteLength)
  bytes.set(bytesOf(header))
  bytes.set(new Uint8Array(samples.buffer, samples.byteOffset, samples.byteLength), HEADER)
  return bytes.buffer
}

/** The raw slice the server gave, across x at 5: the fixture's samples, `x + 2y + 3z`. */
function rawSlice(): ArrayBuffer {
  const samples = new Uint16Array(30 * 20)
  for (let z = 0; z < 20; z++) for (let y = 0; y < 30; y++) samples[z * 30 + y] = 5 + 2 * y + 3 * z
  return answer(media.rawSlice.header, samples)
}

const octets = (buffer: ArrayBuffer) =>
  new Response(buffer, { status: 200, headers: { 'content-type': 'application/octet-stream' } })

describe('the addresses', () => {
  it("names a dataset's thumbnail and its files, each segment encoded and the slashes kept", () => {
    expect(thumbnailPath('d 1')).toBe('/api/v1/datasets/d%201/thumbnail.jpg')
    expect(filePath('d1', 'image.ome.zarr/zarr.json')).toBe(
      '/api/v1/datasets/d1/files/image.ome.zarr/zarr.json',
    )
    expect(filePath('d1', 'a b/c#d.txt')).toBe('/api/v1/datasets/d1/files/a%20b/c%23d.txt')
  })

  it("names a pyramid's DZI file and tiles, with a look only as far as it is given", () => {
    expect(dziPath('p1')).toBe('/api/v1/zoom/p1/image.dzi')
    expect(dziPath('p1', { white: 4095 })).toBe('/api/v1/zoom/p1/image.dzi?white=4095')
    // A number written with an exponent's +, which a query would read as a space.
    expect(dziPath('p1', { white: 1e21 })).toBe('/api/v1/zoom/p1/image.dzi?white=1e%2B21')
    expect(tilePath('p1', 10, [3, 2])).toBe('/api/v1/zoom/p1/image_files/10/3_2.jpg')
    expect(tilePath('p1', 0, [0, 0], { black: 10, white: 200, gamma: 2.2 })).toBe(
      '/api/v1/zoom/p1/image_files/0/0_0.jpg?black=10&white=200&gamma=2.2',
    )
  })

  it("names a frame's DZI file and tiles, and an image's labels', in PNG", () => {
    const frame = { dataset: 'd 1', frame: 4 }
    expect(dziPath(frame)).toBe('/api/v1/datasets/d%201/frames/4/image.dzi')
    expect(tilePath(frame, 9, [1, 0], { white: 255 })).toBe(
      '/api/v1/datasets/d%201/frames/4/image_files/9/1_0.jpg?white=255',
    )
    expect(dziPath({ labels: 'a1' })).toBe('/api/v1/zoom/a1/labels.dzi')
    expect(tilePath({ labels: 'a1' }, 10, [3, 2])).toBe('/api/v1/zoom/a1/labels_files/10/3_2.png')
  })

  it("names a volume's metadata, slices and bricks, the query in the server's order", () => {
    expect(metaPath('v1')).toBe('/api/v1/volume/v1/meta')
    expect(slicePath('v1', { gamma: 2, at: 3, axis: 'z' })).toBe(
      '/api/v1/volume/v1/slice?axis=z&at=3&gamma=2',
    )
    expect(slicePath('v1', { axis: 'x', at: 5, level: 1, raw: true })).toBe(
      '/api/v1/volume/v1/slice?axis=x&at=5&level=1&raw=true',
    )
    expect(brickPath('v1')).toBe('/api/v1/volume/v1/brick')
    expect(brickPath('v1', { w: 10, x: 2, voxels: 1 << 27, black: 0 })).toBe(
      '/api/v1/volume/v1/brick?x=2&w=10&voxels=134217728&black=0',
    )
    expect(brickPath('v1', { y: 1, z: 2, h: 3, d: 4, raw: false, white: 9 })).toBe(
      '/api/v1/volume/v1/brick?y=1&z=2&h=3&d=4&raw=false&white=9',
    )
  })

  it("names the log's files", () => {
    expect(logFilePath('tetera.log.1')).toBe('/api/v1/logs/files/tetera.log.1')
  })
})

describe("a volume's header", () => {
  it('is read from the bytes a server gave: each field where the server puts it', () => {
    expect(readHeader(bytesOf(media.rawSlice.header).buffer)).toEqual({
      sample: 'u16',
      channels: 1,
      level: 0,
      size: [1, 30, 20],
      at: [5, 0, 0],
      scale: [1, 1, 1],
      voxelUm: [0.25, 0.25, 0.5],
    })
    expect(readHeader(bytesOf(media.lookSlice.header).buffer)).toMatchObject({
      sample: 'u8',
      size: [40, 30, 1],
      at: [0, 0, 3],
    })
  })

  it('reads every field from its own bytes, and the level and voxel at their places', () => {
    const bytes = bytesOf(media.rawSlice.header)
    const view = new DataView(bytes.buffer)
    view.setUint8(6, 2)
    view.setUint8(7, 3)
    view.setUint32(8, 7, true)
    view.setUint32(44, 4, true)
    view.setFloat32(52, 1.5, true)
    expect(readHeader(bytes.buffer)).toEqual({
      sample: 'f32',
      channels: 3,
      level: 7,
      size: [1, 30, 20],
      at: [5, 0, 0],
      scale: [1, 1, 4],
      voxelUm: [0.25, 1.5, 0.5],
    })
  })

  it("is refused when it is short, isn't TVOL's, of another version, or of unknown samples", () => {
    const changed = (at: number, value: number) => {
      const bytes = bytesOf(media.rawSlice.header)
      bytes[at] = value
      return bytes.buffer
    }
    const refused = (bytes: ArrayBuffer) => {
      try {
        readHeader(bytes)
      } catch (e) {
        return e
      }
      return undefined
    }
    const cases: [ArrayBuffer, string][] = [
      [bytesOf(media.rawSlice.header).slice(0, 63).buffer, 'fewer than 64 bytes'],
      [changed(0, 0x55), "it doesn't begin with TVOL"],
      [changed(3, 0x4d), "it doesn't begin with TVOL"],
      [changed(4, 2), 'version 2, not 1'],
      [changed(5, 1), 'version 257, not 1'],
      [changed(6, 3), 'samples of code 3'],
    ]
    for (const [bytes, why] of cases) {
      expect(refused(bytes)).toMatchObject({
        kind: 'server',
        message: `not a volume's header: ${why}`,
      })
    }
  })
})

describe("a slice's or a brick's voxels", () => {
  it("are the answer's own samples, x first, then y, then z", () => {
    const { header, samples } = readVoxels(rawSlice())
    expect(header.size).toEqual([1, 30, 20])
    expect(samples).toBeInstanceOf(Uint16Array)
    expect(samples.length).toBe(600)
    expect([samples[0], samples[1], samples[30], samples[599]]).toEqual([5, 7, 8, 5 + 58 + 57])
  })

  it('are 8 bits, or floats, as the header says', () => {
    const eight = readVoxels(answer(media.lookSlice.header, new Uint8Array(1200).fill(9)))
    expect(eight.samples).toBeInstanceOf(Uint8Array)
    expect([eight.samples.length, eight.samples[0], eight.samples[1199]]).toEqual([1200, 9, 9])
    const header = bytesOf(media.rawSlice.header)
    header[6] = 2
    const hex = Array.from(header, (b) => b.toString(16).padStart(2, '0')).join('')
    const floats = readVoxels(answer(hex, new Float32Array(600).fill(0.5)))
    expect(floats.samples).toBeInstanceOf(Float32Array)
    expect(floats.samples[599]).toBe(0.5)
  })

  it("are each voxel's channels together, as many as the header says", () => {
    const header = bytesOf(media.rawSlice.header)
    header[7] = 3
    const hex = Array.from(header, (b) => b.toString(16).padStart(2, '0')).join('')
    const colour = new Uint16Array(3 * 600).map((_, i) => i)
    const { samples } = readVoxels(answer(hex, colour))
    expect([samples.length, samples[0], samples[1799]]).toEqual([1800, 0, 1799])
    expect(() => readVoxels(answer(hex, new Uint16Array(600)))).toThrow(
      'not voxels: 1264 bytes, where the header says 3664',
    )
  })

  it('are refused when there are more or fewer bytes than the header says', () => {
    for (const count of [599, 601]) {
      const bytes = answer(media.rawSlice.header, new Uint16Array(count))
      expect(() => readVoxels(bytes)).toThrow(
        `not voxels: ${64 + 2 * count} bytes, where the header says 1264`,
      )
    }
  })
})

describe('a DZI file', () => {
  it("is read for the picture's size and its tiles'", () => {
    expect(readDzi(media.dzi.body)).toEqual({
      width: 600,
      height: 400,
      tileSize: 256,
      overlap: 0,
      format: 'jpg',
    })
  })

  it('is refused when it lacks any of them', () => {
    const without = (part: RegExp) => media.dzi.body.replace(part, '')
    const cases: [string, string][] = [
      [without(/<Image\b/), 'no Image'],
      [without(/Format="jpg"/), 'no Format'],
      [media.dzi.body.replace('Format="jpg"', 'Format=""'), 'no Format'],
      [without(/TileSize="256"/), 'no TileSize'],
      [without(/Overlap="0"/), 'no Overlap'],
      [without(/Width="600"/), 'no Width'],
      [media.dzi.body.replace('Height="400"', 'Height="-4"'), 'no Height'],
    ]
    for (const [xml, why] of cases) expect(() => readDzi(xml)).toThrow(`not a DZI file: ${why}`)
  })
})

describe('the calls', () => {
  const jpeg = new Response(new Uint8Array([0xff, 0xd8, 0xff]), {
    headers: { 'content-type': 'image/jpeg' },
  })

  it('give a thumbnail, a file and a tile as their bytes, each at its address', async () => {
    const { api, asked } = answering(() => Promise.resolve(jpeg.clone()))
    for (const got of [
      await thumbnail(api, 'd1'),
      await datasetFile(api, 'd1', 'metadata.json'),
      await tile(api, 'p1', 9, [1, 0], { gamma: 2 }),
    ]) {
      expect(got.type).toBe('image/jpeg')
      expect(new Uint8Array(await got.arrayBuffer())).toEqual(new Uint8Array([0xff, 0xd8, 0xff]))
    }
    expect(asked.map((r) => [r.method, r.url])).toEqual([
      ['GET', 'http://tetera.test/api/v1/datasets/d1/thumbnail.jpg'],
      ['GET', 'http://tetera.test/api/v1/datasets/d1/files/metadata.json'],
      ['GET', 'http://tetera.test/api/v1/zoom/p1/image_files/9/1_0.jpg?gamma=2'],
    ])
  })

  it("give a DZI file read, a volume's metadata, its voxels, and a log's text", async () => {
    const answers = [
      media.dzi,
      media.meta,
      { status: 200, type: 'text/plain', body: '{"level":"INFO"}\n' },
    ]
    const { api, asked } = answering(() => answers.shift() ?? media.noArtifact)
    expect(await dzi(api, 'p1')).toMatchObject({ width: 600, height: 400 })
    expect(await volumeMeta(api, 'v1')).toEqual(media.meta.body)
    expect(await logFile(api, 'tetera.log')).toBe('{"level":"INFO"}\n')
    const voxels = answering(() => Promise.resolve(octets(rawSlice())))
    const raw = await slice(voxels.api, 'v1', { axis: 'x', at: 5, raw: true })
    expect([raw.header.at, raw.samples.length]).toEqual([[5, 0, 0], 600])
    const boxed = await brick(voxels.api, 'v1', { x: 5, w: 1 })
    expect(boxed.samples[1]).toBe(7)
    expect(asked.map((r) => r.url.slice('http://tetera.test'.length))).toEqual([
      '/api/v1/zoom/p1/image.dzi',
      '/api/v1/volume/v1/meta',
      '/api/v1/logs/files/tetera.log',
    ])
    expect(voxels.asked.map((r) => r.url.slice('http://tetera.test'.length))).toEqual([
      '/api/v1/volume/v1/slice?axis=x&at=5&raw=true',
      '/api/v1/volume/v1/brick?x=5&w=1',
    ])
  })

  it("are refused in the server's words, with its status", async () => {
    const cases = [
      [() => thumbnail(answering(() => media.noDataset).api, 'nothing'), media.noDataset],
      [() => volumeMeta(answering(() => media.noArtifact).api, 'nothing'), media.noArtifact],
      [() => dzi(answering(() => media.badLook).api, 'p1', { white: 0 }), media.badLook],
      [
        () => slice(answering(() => media.pastEdge).api, 'v1', { axis: 'z', at: 99 }),
        media.pastEdge,
      ],
      [() => logFile(answering(() => media.noLogFile).api, 'nothing'), media.noLogFile],
    ] as const
    for (const [call, recorded] of cases) {
      const error = await failure(call())
      expect([error.kind, error.status, error.message]).toEqual([
        'refused',
        recorded.status,
        recorded.body,
      ])
    }
  })

  it("fail as the server's when an answer isn't what it says it is", async () => {
    const odd = { status: 200, type: 'application/json', body: 'not JSON' }
    const meta = await failure(volumeMeta(answering(() => odd).api, 'v1'))
    expect([meta.kind, meta.status]).toEqual(['server', 200])
    expect(meta.message).toMatch(/^the answer to \/api\/v1\/volume\/v1\/meta can't be read: /)
    const short = octets(new Uint8Array(10).buffer)
    const voxels = await failure(
      slice(answering(() => Promise.resolve(short)).api, 'v1', { axis: 'z', at: 0 }),
    )
    expect([voxels.kind, voxels.message]).toEqual([
      'server',
      "not a volume's header: fewer than 64 bytes",
    ])
  })

  it("keep the client's time limit and its caller's abort", async () => {
    const api = new Api('http://tetera.test', silent)
    const late = await failure(thumbnail(api, 'd1', { timeLimit: 1 }))
    expect(late.kind).toBe('timeout')
    const caller = new AbortController()
    caller.abort()
    const given = await failure(volumeMeta(api, 'v1', { signal: caller.signal }))
    expect(given.kind).toBe('aborted')
  })

  it('give up reading an answer when its caller does, as aborted', async () => {
    const caller = new AbortController()
    const { api } = answering((request) => {
      // A body that never ends, until the request is given up.
      const body = new ReadableStream({
        start(stream) {
          request.signal.addEventListener('abort', () => stream.error(request.signal.reason))
          caller.abort()
        },
      })
      return Promise.resolve(new Response(body, { status: 200 }))
    })
    const given = await failure(volumeMeta(api, 'v1', { signal: caller.signal }))
    expect(given.kind).toBe('aborted')
  })
})
