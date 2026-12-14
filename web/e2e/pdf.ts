// A PDF read as far as the specs need (P4.10d⁗): its pages in order, the pictures drawn on each and
// the text shown on each, as Chromium prints them (PDF 1.4, without object streams; ISO 32000-1).
// Objects are read in turn, each stream skipped by its length (§7.3.8); the page tree walked
// (§7.7.3); a page's image XObjects found in its resources, drawn directly or within a form
// XObject (§8.9.5, §8.10); and its content streams' text read (§9.4), each font's codes made
// characters by its ToUnicode map (§9.10.3). A picture split across two pages is drawn on both,
// its object the same; one whole is drawn on one.

import { inflateSync } from 'node:zlib'

/** A picture: its object's number, and its size in pixels. */
export interface Picture {
  object: number
  width: number
  height: number
}

/** A page: the pictures drawn on it, in the order drawn, and its text, its runs a space apart. */
export interface PdfPage {
  pictures: Picture[]
  text: string
}

interface PdfObject {
  /** Its dictionary's text, if it is one, or the object as written. */
  body: string
  /** Where its stream's bytes start, if it has one. */
  stream?: number
}

/** Each page of `pdf`, in order: its pictures and its text. */
export function pagesOf(pdf: Buffer): PdfPage[] {
  const text = pdf.toString('latin1')
  const objects = new Map<number, PdfObject>()
  const object = (n: number) => {
    const found = objects.get(n)
    if (found === undefined) throw new Error(`the PDF has no object ${n}`)
    return found
  }
  /** An integer `/key` holds in `body`, written there or by reference. */
  const integer = (body: string, key: string) => {
    const ref = new RegExp(`/${key}\\s+(\\d+) 0 R`).exec(body)
    if (ref !== null) return Number(object(Number(ref[1])).body.trim())
    const value = new RegExp(`/${key}\\s+(\\d+)`).exec(body)
    return value === null ? undefined : Number(value[1])
  }
  // The objects, in turn: each stream's bytes skipped where its length is written in it, as they
  // may hold anything.
  const start = /(\d+) 0 obj\s*/g
  for (let found = start.exec(text); found !== null; found = start.exec(text)) {
    const at = found.index + found[0].length
    if (!text.startsWith('<<', at)) {
      const end = text.indexOf('endobj', at)
      objects.set(Number(found[1]), { body: text.slice(at, end) })
      start.lastIndex = end
      continue
    }
    const end = closed(text, at)
    const body = text.slice(at, end)
    const stream = /^\s*stream\r?\n/.exec(text.slice(end, end + 16))
    objects.set(Number(found[1]), {
      body,
      stream: stream === null ? undefined : end + stream[0].length,
    })
    start.lastIndex = stream === null ? end : end + stream[0].length
    const length = /\/Length\s+(\d+)(?!\s+0 R)/.exec(body)
    if (stream !== null && length !== null) start.lastIndex += Number(length[1])
  }
  /** `n`'s stream, decompressed if it is compressed. */
  const bytes = (n: number): Buffer => {
    const { body, stream } = object(n)
    if (stream === undefined) throw new Error(`the PDF's object ${n} has no stream`)
    const length = integer(body, 'Length')
    if (length === undefined) throw new Error(`the PDF's stream ${n} has no length`)
    const raw = pdf.subarray(stream, stream + length)
    return /\/Filter\s*\/FlateDecode/.test(body) ? inflateSync(raw) : raw
  }
  /** The dictionary `/key` names in `body`, written there or by reference. */
  const dictionary = (body: string, key: string): string | undefined => {
    const at = body.indexOf(`/${key}`)
    if (at === -1) return undefined
    const rest = body.slice(at + key.length + 1).trimStart()
    const ref = /^(\d+) 0 R/.exec(rest)
    if (ref !== null) return object(Number(ref[1])).body
    if (!rest.startsWith('<<')) return undefined
    return rest.slice(0, closed(rest, 0))
  }
  /** The objects `resources`' dictionary `/key` names, by name. */
  const named = (resources: string | undefined, key: string) => {
    const names = resources === undefined ? undefined : dictionary(resources, key)
    return new Map(
      [...(names ?? '').matchAll(/\/([^\s/<>[\]()]+)\s+(\d+) 0 R/g)].map(([, name, n]) => [
        name!,
        Number(n),
      ]),
    )
  }
  /** The pictures `resources`' XObject `name` draws, through a form's too. */
  const drawn = (resources: string | undefined, name: string): Picture[] => {
    const n = named(resources, 'XObject').get(name)
    if (n === undefined) return []
    const { body } = object(n)
    if (/\/Subtype\s*\/Image/.test(body))
      return [{ object: n, width: integer(body, 'Width')!, height: integer(body, 'Height')! }]
    if (!/\/Subtype\s*\/Form/.test(body)) return []
    return read(bytes(n), dictionary(body, 'Resources')).pictures
  }
  /** Each font's characters, by its object. */
  const fonts = new Map<number, Font>()
  const fontOf = (resources: string | undefined, name: string): Font => {
    const n = named(resources, 'Font').get(name)
    if (n === undefined) return LATIN1
    let font = fonts.get(n)
    if (font === undefined) {
      const map = /\/ToUnicode\s+(\d+) 0 R/.exec(object(n).body)
      font = map === null ? LATIN1 : fontFrom(bytes(Number(map[1])).toString('latin1'))
      fonts.set(n, font)
    }
    return font
  }
  /** What `content` draws, by `resources`: its pictures and its text. */
  const read = (content: Buffer, resources: string | undefined): PdfPage => {
    const pictures: Picture[] = []
    const runs: string[] = []
    let font = LATIN1
    let run = ''
    const operands: string[] = []
    for (const [token] of content.toString('latin1').matchAll(TOKEN)) {
      if (!/^[A-Za-z'"*]+$/.test(token)) {
        operands.push(token)
        continue
      }
      if (token === 'Tf') font = fontOf(resources, operands.at(-2)!.slice(1))
      else if (token === 'Tj' || token === "'" || token === '"')
        run += font(stringOf(operands.at(-1)!))
      else if (token === 'TJ')
        run += operands
          .filter((one) => one.startsWith('(') || (one.startsWith('<') && one !== '<<'))
          .map((one) => font(stringOf(one)))
          .join('')
      else if (token === 'ET') {
        runs.push(run)
        run = ''
      } else if (token === 'Do') pictures.push(...drawn(resources, operands.at(-1)!.slice(1)))
      operands.length = 0
    }
    return { pictures, text: runs.join(' ') }
  }
  /** The pages under the page tree's node `body`, in order. */
  const pages = (body: string): string[] => {
    if (!/\/Type\s*\/Pages\b/.test(body)) return [body]
    const kids = /\/Kids\s*\[([^\]]*)\]/.exec(body)?.[1] ?? ''
    return [...kids.matchAll(/(\d+) 0 R/g)].flatMap(([, n]) => pages(object(Number(n)).body))
  }
  const catalog = [...objects.values()].find(({ body }) => /\/Type\s*\/Catalog\b/.test(body))
  if (catalog === undefined) throw new Error('the PDF has no catalog')
  const root = dictionary(catalog.body, 'Pages')
  if (root === undefined) throw new Error("the PDF's catalog has no pages")
  return pages(root).map((page) => {
    const contents = /\/Contents\s*(\[[^\]]*\]|\d+ 0 R)/.exec(page)?.[1] ?? ''
    const streams = [...contents.matchAll(/(\d+) 0 R/g)].map(([, n]) => bytes(Number(n)))
    return read(Buffer.concat(streams), dictionary(page, 'Resources'))
  })
}

/** A content stream's tokens: strings, hex strings, names, numbers, the brackets of an array and
 * of a dictionary, and operators. */
const TOKEN =
  /\((?:\\[\s\S]|[^\\)])*\)|<<|>>|<[0-9A-Fa-f\s]*>|\/[^\s/<>[\]()]*|[-+]?(?:\d+\.?\d*|\.\d+)|[[\]]|[A-Za-z'"*]+/g

/** A font's characters, from its codes. */
type Font = (codes: Buffer) => string

const LATIN1: Font = (codes) => codes.toString('latin1')

/** A string's bytes, written as hex or as a literal, its escapes read. */
function stringOf(token: string): Buffer {
  if (token.startsWith('<')) return Buffer.from(token.slice(1, -1).replace(/\s/g, ''), 'hex')
  const escapes: Record<string, string> = { n: '\n', r: '\r', t: '\t', b: '\b', f: '\f' }
  const text = token
    .slice(1, -1)
    .replace(/\\([0-7]{1,3}|[\s\S])/g, (_, one: string) =>
      /^[0-7]/.test(one) ? String.fromCharCode(parseInt(one, 8)) : (escapes[one] ?? one),
    )
  return Buffer.from(text, 'latin1')
}

/** A font's characters by its ToUnicode map, `cmap`: its codes as wide as its code space's, each
 * read by a `bfchar` or a `bfrange`. */
function fontFrom(cmap: string): Font {
  const width = (/begincodespacerange\s*<([0-9A-Fa-f]+)>/.exec(cmap)?.[1]?.length ?? 2) / 2
  const chars = new Map<number, string>()
  const utf16 = (hex: string) =>
    String.fromCharCode(...(hex.match(/.{4}/g) ?? []).map((unit) => parseInt(unit, 16)))
  for (const [, section] of cmap.matchAll(/beginbfchar([\s\S]*?)endbfchar/g))
    for (const [, code, unicode] of section!.matchAll(/<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>/g))
      chars.set(parseInt(code!, 16), utf16(unicode!))
  for (const [, section] of cmap.matchAll(/beginbfrange([\s\S]*?)endbfrange/g))
    for (const [, low, high, to] of section!.matchAll(
      /<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*(<[0-9A-Fa-f]+>|\[[^\]]*\])/g,
    )) {
      const from = parseInt(low!, 16)
      const listed = [...to!.matchAll(/<([0-9A-Fa-f]+)>/g)].map(([, unicode]) => unicode!)
      for (let code = from; code <= parseInt(high!, 16); code++) {
        if (to!.startsWith('[')) chars.set(code, utf16(listed[code - from] ?? ''))
        else {
          // The range's first character, its last unit counted on.
          const first = listed[0]!
          const last = (parseInt(first.slice(-4), 16) + code - from).toString(16)
          chars.set(code, utf16(first.slice(0, -4) + last.padStart(4, '0')))
        }
      }
    }
  return (codes) => {
    let out = ''
    for (let at = 0; at + width <= codes.length; at += width)
      out += chars.get(codes.readUIntBE(at, width)) ?? '�'
    return out
  }
}

/** Where the dictionary that opens at `at` in `text` ends: just after its `>>`, those nested in it
 * counted. */
function closed(text: string, at: number): number {
  let depth = 0
  for (let i = at; i < text.length - 1; i++) {
    if (text.startsWith('<<', i)) {
      depth++
      i++
    } else if (text.startsWith('>>', i)) {
      depth--
      i++
      if (depth === 0) return i + 1
    }
  }
  throw new Error("a dictionary in the PDF isn't closed")
}
