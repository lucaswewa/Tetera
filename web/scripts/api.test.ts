// @vitest-environment node
// The API types' freshness check (P4.03a): in step with the document they were made from, and
// a changed document's first difference named, by its file and line.
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { OpenAPI3 } from 'openapi-typescript'
import { describe, expect, it } from 'vitest'
import { FILES, firstDifference, made, stale } from './api'

/** A server's document: one property, its value a number. */
function document(about = 'Its exposure, ms.', version = '0.1.0'): OpenAPI3 {
  const answer = { content: { 'application/json': { schema: { type: 'number' as const } } } }
  return {
    openapi: '3.1.0',
    info: { title: 'Tetera', version },
    paths: {
      '/camera/exposure': {
        get: { description: about, responses: { '200': { description: 'Its value.', ...answer } } },
      },
    },
  }
}

/** A reader of the files `files` holds, by their paths. */
function reading(files: Record<keyof typeof FILES, string>) {
  const by = new Map<string, string>(
    Object.entries(FILES).map(([file, path]) => [path, files[file as keyof typeof FILES]]),
  )
  return (path: string) => by.get(path)
}

describe('the types made', () => {
  it("hold the document's paths, the version, and the note that they are made", async () => {
    const files = await made(document())
    expect(files.types).toContain('"/camera/exposure": {')
    expect(files.types).toMatch(/^\/\*\*\n \* Made by `npm run api:generate`/)
    expect(files.version).toContain('export const API_VERSION = "0.1.0"')
  })

  it('are the same each time from the same document', async () => {
    expect(await made(document())).toEqual(await made(document()))
  })
})

describe('the check', () => {
  it('finds nothing stale when the files are what the document makes', async () => {
    const files = await made(document())
    expect(stale(files, reading(files))).toEqual([])
  })

  it("names a changed document's first difference, by its file and line", async () => {
    const before = await made(document())
    const after = await made(document('Its exposure, in milliseconds.'))
    const found = stale(after, reading(before))
    const line =
      before.types.split('\n').findIndex((text) => text.includes('Its exposure, ms.')) + 1
    expect(line).toBeGreaterThan(0)
    expect(found).toEqual([
      `src/api/schema.d.ts:${line} is "/** @description Its exposure, ms. */", where the document makes "/** @description Its exposure, in milliseconds. */"`,
    ])
  })

  it("names the version's line when only the API's version changed", async () => {
    const found = stale(await made(document(undefined, '0.2.0')), reading(await made(document())))
    expect(found).toEqual([
      'src/api/version.ts:4 is "export const API_VERSION = \\"0.1.0\\"", where the document makes "export const API_VERSION = \\"0.2.0\\""',
    ])
  })

  it('names the first line of a file that is not there', async () => {
    const files = await made(document())
    expect(stale(files, () => undefined)).toEqual([
      'src/api/schema.d.ts:1 is "", where the document makes "/**"',
      'src/api/version.ts:1 is "", where the document makes "// Made by `npm run api:generate` from `tetera-server --openapi`: not to be edited."',
    ])
  })
})

describe('the first difference', () => {
  it('is nowhere between the same lines, whatever their endings', () => {
    expect(firstDifference('a\nb\n', 'a\r\nb\r\n')).toBeUndefined()
  })

  it('is the first line that differs, or the first that one side lacks', () => {
    expect(firstDifference('a\nb\nc', 'a\nB\nc')).toEqual({ line: 2, want: 'b', have: 'B' })
    expect(firstDifference('a\nb', 'a\nb\nc')).toEqual({ line: 3, want: undefined, have: 'c' })
    expect(firstDifference('a\nb\nc', 'a\nb')).toEqual({ line: 3, want: 'c', have: undefined })
  })
})

describe('the script', () => {
  const script = fileURLToPath(new URL('api.ts', import.meta.url))

  /** `node scripts/api.ts check`, its document from `server`: its exit code, and what it said. */
  function check(server: string) {
    const run = spawnSync(process.execPath, [script, 'check'], {
      encoding: 'utf8',
      env: { ...process.env, TETERA_SERVER: server },
    })
    return { code: run.status, said: run.stderr }
  }

  it('fails, exit 1, naming the line, when the types are not what the document makes', () => {
    const folder = mkdtempSync(join(tmpdir(), 'tetera-api-check-'))
    try {
      // A server whose document is another's: the committed types aren't what it makes.
      const server = join(folder, 'tetera-server')
      const printed = JSON.stringify(JSON.stringify(document()))
      writeFileSync(server, `#!/usr/bin/env node\nprocess.stdout.write(${printed})\n`)
      chmodSync(server, 0o755)
      const { code, said } = check(server)
      expect(code).toBe(1)
      expect(said).toMatch(/^src\/api\/schema\.d\.ts:\d+ is ".*", where the document makes ".*"$/m)
      expect(said).toContain("The API's types are stale: `npm run api:generate` makes them again.")
    } finally {
      rmSync(folder, { recursive: true, force: true })
    }
  })

  it('fails, exit 2, saying how to build the server, when there is none', () => {
    const { code, said } = check('/nowhere/tetera-server')
    expect(code).toBe(2)
    expect(said).toContain('`cargo build -p tetera-server` builds it.')
  })
})
