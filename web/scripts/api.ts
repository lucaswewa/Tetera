/**
 * The API's types, made from the server's own OpenAPI document by openapi-typescript (P4.03a,
 * ADR-0039). `npm run api:generate` writes them. `npm run api:check`, the gates' freshness
 * step, makes them again in memory and names the first line that differs from what is
 * committed. The document comes from the server the specs run, `target/debug/tetera-server`
 * unless `TETERA_SERVER` names another: `--openapi` prints it without serving.
 */
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import openapiTS, { astToString, type OpenAPI3 } from 'openapi-typescript'

/** The files made, by their paths in `web/`. */
export const FILES = { types: 'src/api/schema.d.ts', version: 'src/api/version.ts' } as const

type Made = Record<keyof typeof FILES, string>

const HEADER = [
  '/**',
  ' * Made by `npm run api:generate` from `tetera-server --openapi`, by openapi-typescript: not to',
  ' * be edited.',
  ' */',
  '',
  '',
].join('\n')

/** The server whose document the types are made from. */
export const SERVER =
  process.env.TETERA_SERVER ??
  fileURLToPath(new URL('../../target/debug/tetera-server', import.meta.url))

/** The document `server` prints with `--openapi`. */
export function document(server = SERVER): OpenAPI3 {
  const printed = execFileSync(server, ['--openapi'], { encoding: 'utf8', maxBuffer: 1 << 26 })
  return JSON.parse(printed) as OpenAPI3
}

/** The files' texts for `document`: its types, and the API's version they were made from. */
export async function made(document: OpenAPI3): Promise<Made> {
  const version = JSON.stringify(document.info.version)
  return {
    types: HEADER + astToString(await openapiTS(document)),
    version: [
      '// Made by `npm run api:generate` from `tetera-server --openapi`: not to be edited.',
      '',
      "/** The API's version the types in `schema.d.ts` were made from, for the connection's check. */",
      `export const API_VERSION = ${version}`,
      '',
    ].join('\n'),
  }
}

/** Where two texts first differ: its line, from 1, and each one's line there, if it has one. */
export interface Difference {
  line: number
  want: string | undefined
  have: string | undefined
}

/** Where `have` first differs from `want`, line endings aside; `undefined` if nowhere. */
export function firstDifference(want: string, have: string): Difference | undefined {
  const [wanted, had] = [want.split(/\r?\n/), have.split(/\r?\n/)]
  for (let at = 0; at < Math.max(wanted.length, had.length); at += 1) {
    if (wanted[at] !== had[at]) return { line: at + 1, want: wanted[at], have: had[at] }
  }
  return undefined
}

/** What is stale of `files` against what `read` finds, a line for each file: none if in step. */
export function stale(files: Made, read: (path: string) => string | undefined): string[] {
  return (Object.keys(FILES) as (keyof Made)[]).flatMap((file) => {
    const found = firstDifference(files[file], read(FILES[file]) ?? '')
    if (found === undefined) return []
    const [want, have] = [found.want, found.have].map((line) =>
      line === undefined ? 'nothing' : JSON.stringify(line.trim()),
    )
    return [`${FILES[file]}:${found.line} is ${have}, where the document makes ${want}`]
  })
}

/** Writes `line` to `stream`: a script's output, not the app's console. */
function say(stream: NodeJS.WriteStream, line: string): void {
  stream.write(`${line}\n`)
}

function read(path: string): string | undefined {
  try {
    return readFileSync(new URL(`../${path}`, import.meta.url), 'utf8')
  } catch {
    return undefined
  }
}

async function main(task: string | undefined): Promise<number> {
  if (task !== 'generate' && task !== 'check') {
    say(process.stderr, 'usage: node scripts/api.ts generate|check')
    return 2
  }
  let files: Made
  try {
    files = await made(document())
  } catch (e) {
    say(process.stderr, `${SERVER} --openapi failed: ${String(e)}`)
    say(process.stderr, '`cargo build -p tetera-server` builds it.')
    return 2
  }
  if (task === 'generate') {
    for (const file of Object.keys(FILES) as (keyof Made)[]) {
      writeFileSync(new URL(`../${FILES[file]}`, import.meta.url), files[file])
    }
    say(process.stdout, `${Object.values(FILES).join(' and ')}: made from ${SERVER}`)
    return 0
  }
  const found = stale(files, read)
  for (const line of found) say(process.stderr, line)
  if (found.length > 0) {
    say(process.stderr, "The API's types are stale: `npm run api:generate` makes them again.")
    return 1
  }
  say(process.stdout, "The API's types are in step with the server's document.")
  return 0
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv[2])
}
