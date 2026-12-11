// The fixture extension `ext-fixture-artifacts` (P2.07a′), packed and installed on a spec's
// server (P4.03a′), as the Rust examples install it: its workflow `fixture.keeps` makes the
// pyramids and volumes its parameters say, which no Thing of the server's own makes. Its
// library is the workspace's debug build, which the gate's `web server` step builds.

import { readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { crc32 } from 'node:zlib'

const repository = resolve(import.meta.dirname, '../..')

/** The fixture's library: `TETERA_FIXTURE_ARTIFACTS`, or the workspace's debug build. */
export const library =
  process.env.TETERA_FIXTURE_ARTIFACTS ??
  join(repository, 'target/debug/libext_fixture_artifacts.so')

/** Its manifest, as the Rust example `volume-routes` gives it. */
const MANIFEST = `id = "org.example.artifacts"
name = "Artifacts"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Makes the artifacts its parameters say."
extension-api = "^1.1"
kind = "rust"

[provides]
nodes = ["fixture.makes"]
workflows = ["fixture.keeps"]

[rust]
library = "lib/libext_fixture_artifacts.so"
`

/** A zip of `files`, each stored as it is: what a package is (ADR-0025). */
export function zip(files: Record<string, Uint8Array>): Uint8Array<ArrayBuffer> {
  const parts: Uint8Array[] = []
  const directory: Uint8Array[] = []
  let at = 0
  for (const [name, data] of Object.entries(files)) {
    const named = new TextEncoder().encode(name)
    const sum = crc32(data)
    // Version 2.0, no flags, stored, 1980-01-01 00:00.
    const local = new DataView(new ArrayBuffer(30))
    local.setUint32(0, 0x04_03_4b_50, true)
    local.setUint16(4, 20, true)
    local.setUint16(12, 0x21, true)
    local.setUint32(14, sum, true)
    local.setUint32(18, data.length, true)
    local.setUint32(22, data.length, true)
    local.setUint16(26, named.length, true)
    const central = new DataView(new ArrayBuffer(46))
    central.setUint32(0, 0x02_01_4b_50, true)
    central.setUint16(4, 20, true)
    central.setUint16(6, 20, true)
    central.setUint16(14, 0x21, true)
    central.setUint32(16, sum, true)
    central.setUint32(20, data.length, true)
    central.setUint32(24, data.length, true)
    central.setUint16(28, named.length, true)
    central.setUint32(42, at, true)
    parts.push(new Uint8Array(local.buffer), named, data)
    directory.push(new Uint8Array(central.buffer), named)
    at += 30 + named.length + data.length
  }
  const size = directory.reduce((sum, part) => sum + part.length, 0)
  const end = new DataView(new ArrayBuffer(22))
  end.setUint32(0, 0x06_05_4b_50, true)
  end.setUint16(8, Object.keys(files).length, true)
  end.setUint16(10, Object.keys(files).length, true)
  end.setUint32(12, size, true)
  end.setUint32(16, at, true)
  const all = [...parts, ...directory, new Uint8Array(end.buffer)]
  const bytes = new Uint8Array(at + size + 22)
  let offset = 0
  for (const part of all) {
    bytes.set(part, offset)
    offset += part.length
  }
  return bytes
}

/** The fixture's package. */
export async function fixturePackage(): Promise<Uint8Array<ArrayBuffer>> {
  const built = await readFile(library).catch((e: unknown) => {
    const why = e instanceof Error ? e.message : String(e)
    throw new Error(`${why}: build it with cargo build -p ext-fixture-artifacts`)
  })
  return zip({
    'manifest.toml': new TextEncoder().encode(MANIFEST),
    'lib/libext_fixture_artifacts.so': new Uint8Array(built),
  })
}

/** Installs the fixture on the server at `url`: it loads at the server's next start. */
export async function installFixture(url: string): Promise<void> {
  const body = await fixturePackage()
  const answer = await fetch(`${url}/extensions/packages`, {
    method: 'POST',
    headers: { 'content-type': 'application/octet-stream' },
    body,
  })
  if (!answer.ok) {
    throw new Error(`the fixture wasn't installed: ${answer.status} ${await answer.text()}`)
  }
}
