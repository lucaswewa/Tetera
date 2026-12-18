// A tetera-server of its own (ADR-0036, Q76), for a spec or the screenshots: the debug build,
// with a configuration, data root and scratch of its own, on a port the system picks, read
// from its listening line, or on the port of the server before it. Stopped by its process's id.

import { spawn } from 'node:child_process'
import { createWriteStream } from 'node:fs'
import { chmod, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'

const web = resolve(import.meta.dirname, '..')
const repository = resolve(web, '..')

/** The server's binary: `TETERA_SERVER`, or the workspace's debug build. */
export const binary = process.env.TETERA_SERVER ?? join(repository, 'target/debug/tetera-server')

/** The built app it serves. */
export const dist = join(web, 'dist')

/** How long a server may take to say it listens, ms: it assembles the instrument first. */
const READY_MS = 120_000

/** How long a server may take to stop when asked, ms, before it is killed. */
const STOP_MS = 30_000

const LISTENING = 'tetera-server: listening on http://'

/** A running server. */
export interface Server {
  /** Where it listens: `http://127.0.0.1:<port>`. */
  url: string
  /** Its port. */
  port: number
  /** Its process's id. */
  pid: number
  /** Its own folder: its configuration, data root, scratch and log. */
  folder: string
  /** Its log: what it wrote to standard output and error. */
  log: string
  /** Stops it by its process's id, and waits: its exit code, or the signal that ended it. */
  stop(): Promise<number | string | null>
}

/** What a server may be asked for beyond the usual. */
export interface Options {
  /** Its folder, which a server before it made: started again there, as it was configured. */
  folder?: string
  /** Its log kept in files, in its data root's `logs`, as the media routes serve them. */
  log?: boolean
  /** Its port, rather than one the system picks: the port of the server before it, for what
   * was connected to that one to find this one. */
  port?: number
  /** Its power actions acting, not as dry runs (P4.11d), on stand-ins in its folder, each of
   * which records its call in `ran.txt`: `bin/systemctl`, first on its `PATH`, and Windows's
   * `schtasks.exe` and `shutdown.exe` in `windows/`. Never the system's own: the service is the
   * user's `tetera-e2e.service`, and Windows is the stand-ins' folder. */
  acting?: boolean
  /** Its camera's table, `[camera]`'s lines: the simulator's camera unless said (P5.03c″). */
  camera?: string[]
}

/** The stand-ins an acting server's power runs, by where they are in its folder. */
const STAND_INS = ['bin/systemctl', 'windows/schtasks.exe', 'windows/shutdown.exe']

/** Its configuration: port 0 unless told, the data in `data`, the camera's table when given, the
 * simulator on the CPU with the small sensor, the shipped objectives, power as dry runs or on
 * the stand-ins in `folder` when acting; and the log in files when asked. */
export function configuration(
  data: string,
  { log = false, port = 0, acting = false, camera = [] }: Options = {},
  folder = dirname(data),
): string {
  const catalogue = join(repository, 'configs/objectives.toml')
  return [
    '[server]',
    `port = ${port}`,
    '[data]',
    `root = ${JSON.stringify(data)}`,
    ...(camera.length > 0 ? ['[camera]', ...camera] : []),
    '[simulator]',
    'gpu = false',
    'sensor = "small"',
    '[objectives]',
    `catalogue = ${JSON.stringify(catalogue)}`,
    '[power]',
    ...(acting
      ? [
          'dry_run = false',
          'unit = "tetera-e2e.service"',
          'user_unit = true',
          `windows = ${JSON.stringify(join(folder, 'windows'))}`,
        ]
      : ['dry_run = true']),
    ...(log ? ['[log]', 'file = { dir = "logs", name = "tetera.log" }'] : []),
    '',
  ].join('\n')
}

/** Starts a server of its own, or again in `options.folder`, and waits until it listens. */
export async function startServer(options: Options = {}): Promise<Server> {
  const folder = options.folder ?? (await mkdtemp(join(tmpdir(), 'tetera-e2e-')))
  const config = join(folder, 'tetera.toml')
  if (options.folder === undefined) {
    await writeFile(config, configuration(join(folder, 'data'), options, folder))
    if (options.acting === true) await standIns(folder)
  } else if (options.port !== undefined) {
    const before = await readFile(config, 'utf8')
    await writeFile(config, before.replace(/^port = \d+$/m, `port = ${options.port}`))
  }
  const log = join(folder, 'server.log')
  // A server started again adds to the log of the one before it.
  const written = createWriteStream(log, { flags: 'a' })
  // The stand-in `systemctl` of an acting server, if it has one, found before the system's.
  const child = spawn(binary, ['--config', config, '--web', dist], {
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, PATH: `${join(folder, 'bin')}:${process.env.PATH ?? ''}` },
  })
  child.stderr.pipe(written)
  const ended = new Promise<number | string | null>((resolve) =>
    child.once('exit', (code, signal) => resolve(code ?? signal)),
  )
  const url = await new Promise<string>((resolve, reject) => {
    const timer = setTimeout(() => {
      child.kill('SIGKILL')
      reject(new Error(`the server didn't listen within ${READY_MS} ms; its log: ${log}`))
    }, READY_MS)
    const lines = createInterface({ input: child.stdout })
    lines.on('line', (line) => {
      written.write(`${line}\n`)
      if (line.startsWith(LISTENING)) {
        clearTimeout(timer)
        resolve(`http://${line.slice(LISTENING.length)}`)
      }
    })
    child.once('error', (e) => {
      clearTimeout(timer)
      reject(new Error(`${binary} didn't start: ${e.message}; build it with cargo build`))
    })
    void ended.then(async (how) => {
      clearTimeout(timer)
      const said = await readFile(log, 'utf8').catch(() => '')
      reject(new Error(`the server ended before it listened (${how}):\n${said}`))
    })
  })
  const stop = async () => {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill('SIGTERM')
      const timer = setTimeout(() => child.kill('SIGKILL'), STOP_MS)
      const how = await ended
      clearTimeout(timer)
      return how
    }
    return ended
  }
  return { url, port: Number(new URL(url).port), pid: child.pid ?? 0, folder, log, stop }
}

/** Writes an acting server's stand-ins in `folder`. */
async function standIns(folder: string): Promise<void> {
  const record = join(folder, 'ran.txt')
  for (const path of STAND_INS) {
    const file = join(folder, path)
    await mkdir(dirname(file), { recursive: true })
    await writeFile(
      file,
      [
        '#!/bin/sh',
        `printf '%s %s\\n' "$(basename "$0")" "$*" >> ${JSON.stringify(record)}`,
        'echo "the stand-in for $(basename "$0") ran"',
        '',
      ].join('\n'),
    )
    await chmod(file, 0o755)
  }
}

/** What an acting server's stand-ins were run with, in order: each its name and arguments. */
export async function ran(server: Server): Promise<string[]> {
  const said = await readFile(join(server.folder, 'ran.txt'), 'utf8').catch(() => '')
  return said.split('\n').filter((line) => line !== '')
}

/** Removes a stopped server's folder. */
export async function removeServer(server: Server): Promise<void> {
  await rm(server.folder, { recursive: true, force: true })
}
