// What lies over a frame (P4.08b″): its results' same frame, then what was made of it, the dataset's
// own and its results'; labels told from pictures by their samples.
import { describe, expect, it } from 'vitest'
import { artifactOf, datasetOf, resultOf } from '../../../test/gallery'
import { isLabels, isPicture, over, pictureOf, pixelOf, type Artifact, type Result } from './layers'

const source = datasetOf('liver', 'b', { frames: 3 })
const labels = { channels: 1, sample: 'u16', pixel_size_um: 0.25 }
const result = (name: string, frames: number, ...artifacts: Result['artifacts']): Result => {
  const one = resultOf(source, name)
  return { ...one, dataset: { ...one.dataset, frames }, artifacts }
}

describe('what lies over a frame', () => {
  it('is each result’s same frame, then what was made of it, its own first', () => {
    const flat = result(
      'flat',
      3,
      artifactOf(source, 'nuclei', 'image', { frame: 1, about: labels }),
    )
    const short = result('short', 1)
    const own = [
      artifactOf(source, 'overview', 'pyramid', { frame: 1 }),
      artifactOf(source, 'mask', 'image', { frame: 0, about: labels }),
      artifactOf(source, 'counts', 'table', { frame: 1 }),
    ]
    expect(over(1, own, [flat, short])).toEqual([
      { id: 'id-flat', name: 'flat', kind: 'result', picture: { dataset: 'id-flat', frame: 1 } },
      { id: 'id-b/cells.count/overview', name: 'overview', kind: 'image', picture: 'id-overview' },
      {
        id: 'id-b/cells.count/nuclei',
        name: 'nuclei',
        kind: 'labels',
        picture: { labels: 'id-nuclei' },
      },
    ])
    // The same of every frame, so that one chosen stays chosen.
    expect(over(0, own, [flat]).map(({ id }) => id)).toEqual(['id-flat', 'id-b/cells.count/mask'])
    expect(over(2, own, [short])).toEqual([])
  })

  it('is, last, the outlines found in it, its own and its results’, but not the shapes drawn', () => {
    const found = (
      name: string,
      frame: number,
      maker = 'nuclei.find',
      file = 'annotations',
    ): Artifact => {
      const one = artifactOf(source, name, 'annotations', { frame })
      const path = `artifacts/id-${name}/${file}.json`
      const files = [{ path: 'artifacts/x/artifact.json', kind: 'artifact', bytes: 9 }]
      files.push({ path, kind: file, bytes: 99 })
      return { ...one, info: { ...one.info, maker: { ...one.info.maker, id: maker }, files } }
    }
    const flat = result('flat', 1, found('cells', 0))
    const own = [
      found('nuclei', 0),
      found('later', 1),
      found('shapes', 0, 'user'),
      found('odd', 0, 'nuclei.find', 'table'),
      { ...found('tabled', 0), info: { ...found('tabled', 0).info, kind: 'table' as const } },
    ]
    expect(over(0, own, [flat])).toEqual([
      { id: 'id-flat', name: 'flat', kind: 'result', picture: { dataset: 'id-flat', frame: 0 } },
      {
        id: 'id-b/nuclei.find/nuclei',
        name: 'nuclei',
        kind: 'outlines',
        artifact: 'id-nuclei',
        dataset: 'id-b',
        path: 'artifacts/id-nuclei/annotations.json',
      },
      {
        id: 'id-b/nuclei.find/cells',
        name: 'cells',
        kind: 'outlines',
        artifact: 'id-cells',
        dataset: 'id-b',
        path: 'artifacts/id-cells/annotations.json',
      },
    ])
  })

  it('gives outlines the table and the report of the run that found them', () => {
    /** An artifact of the source's, of frame 0, made by `maker` at `key`, with its file. */
    const made = (
      name: string,
      kind: 'annotations' | 'table' | 'report',
      key: string | null,
      { maker = 'nuclei.find', about = {} as object, dataset = 'id-b' } = {},
    ): Artifact => {
      const one = artifactOf(source, name, kind, { frame: 0, about })
      const file = { annotations: 'annotations.json', table: 'table.csv', report: 'report.md' }
      const files = [{ path: `artifacts/id-${name}/${file[kind]}`, kind, bytes: 9 }]
      const { info } = one
      const by = { ...info.maker, id: maker }
      return { ...one, info: { ...info, key, dataset, maker: by, files } }
    }
    const columns = { columns: [{ name: 'nucleus', type: 'integer' }], rows: 2 }
    const elsewhere = { dataset: 'id-other' }
    const own = [
      // Another dataset's, whose files aren't the outlines' dataset's: none of them.
      made('away', 'report', 'k2', { ...elsewhere, about: { shows: ['id-found', 'id-cells'] } }),
      made('nuclei', 'table', 'k1', { ...elsewhere, about: { columns: [] } }),
      // The report that shows the outlines, of another run, and the table beside them, not the
      // run's own.
      made('found', 'annotations', 'k1'),
      made('also', 'table', 'k1'),
      made('summary', 'report', 'k5', { about: { shows: ['id-nuclei', 'id-found'] } }),
      made('nuclei', 'table', 'kx', { about: columns }),
      // A report that shows none: the run's report, and its table, by the same node at the
      // same key.
      made('cells', 'annotations', 'k2'),
      made('theirs', 'table', 'k2', { maker: 'cells.count' }),
      made('counts', 'table', 'k2'),
      made('notes', 'report', 'k2'),
      made('later', 'report', 'k9'),
      // Made by no run: nothing is the same run's.
      made('drawn', 'annotations', null),
      made('loose', 'table', null),
    ]
    const outlines = over(0, own, []).filter((one) => one.kind === 'outlines')
    const path = (name: string, file: string) => `artifacts/id-${name}/${file}`
    expect(outlines.map((one) => [one.name, one.table, one.report])).toEqual([
      [
        'found',
        {
          artifact: 'id-nuclei',
          name: 'nuclei',
          path: path('nuclei', 'table.csv'),
          about: columns,
        },
        { artifact: 'id-summary', name: 'summary', path: path('summary', 'report.md') },
      ],
      [
        'cells',
        { artifact: 'id-counts', name: 'counts', path: path('counts', 'table.csv'), about: {} },
        { artifact: 'id-notes', name: 'notes', path: path('notes', 'report.md') },
      ],
      ['drawn', undefined, undefined],
    ])
    // Without a key of their own in it: not with a key of none.
    expect(Object.keys(outlines[2]!)).not.toContain('table')
  })

  it('tells labels, a whole number a pixel, from a picture, and a picture from the rest', () => {
    expect(isLabels(artifactOf(source, 'a', 'image', { about: labels }))).toBe(true)
    expect(isLabels(artifactOf(source, 'a', 'image', { about: { ...labels, channels: 3 } }))).toBe(
      false,
    )
    expect(
      isLabels(artifactOf(source, 'a', 'image', { about: { ...labels, sample: 'f32' } })),
    ).toBe(false)
    expect(isLabels(artifactOf(source, 'a', 'pyramid', { about: labels }))).toBe(false)
    expect(isPicture(artifactOf(source, 'a', 'volume'))).toBe(false)
    expect(pictureOf(artifactOf(source, 'a', 'image', { about: { channels: 3 } }))).toBe('id-a')
    expect(pixelOf(artifactOf(source, 'a', 'image', { about: labels }))).toBe(0.25)
    expect(pixelOf(artifactOf(source, 'a', 'image', { about: { pixel_size_um: null } }))).toBe(
      undefined,
    )
  })
})
