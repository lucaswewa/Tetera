// Every unit test's console, watched: what a test writes there fails it (ADR-0035), as Vue and
// its libraries say there what is wrong.
import { vi } from 'vitest'

const LEVELS = ['debug', 'error', 'info', 'log', 'trace', 'warn'] as const

let said: string[] = []

/** Starts watching the console, from nothing said. */
export function watchConsole(): void {
  said = []
  for (const level of LEVELS) {
    vi.spyOn(console, level).mockImplementation((...args: unknown[]) => {
      said.push(`console.${level}: ${args.map(String).join(' ')}`)
    })
  }
}

/** What the console was told since it was last asked, and forgets it. */
export function takeConsole(): string[] {
  const out = said
  said = []
  return out
}
