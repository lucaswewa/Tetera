// The look the reader chose, a theme and an accent (ADR-0037): kept by the browser, applied to
// the root at once, and the scheme in use known, for what the app draws itself. What it needs
// from the page arrives as its host, which the app provides and a test fakes (ADR-0035).
import { defineStore } from 'pinia'
import { computed, inject, ref, watchEffect, type InjectionKey } from 'vue'
import type { Computer } from '../../host/scheme'
import type { Kept } from '../../host/storage'
import { applyLook, LOOK_KEY, readLook, type Look, type Scheme } from '../../ui/theme'

/** What the look needs from the page. */
export interface LookHost {
  readonly kept: Kept
  readonly computer: Computer
  readonly root: HTMLElement
}

export const LOOK_HOST: InjectionKey<LookHost> = Symbol('the look host')

export const useLook = defineStore('look', () => {
  const host = inject(LOOK_HOST, null)
  if (host === null) throw new Error('the look needs its host, which app/create.ts provides')
  const kept = readLook(host.kept.read(LOOK_KEY))
  const theme = ref(kept.theme)
  const accent = ref(kept.accent)
  const computer = ref<Scheme>(host.computer.scheme())
  // Followed as long as the page is open: the store lives as long.
  host.computer.onScheme((scheme) => {
    computer.value = scheme
  })
  /** The scheme in use: the one chosen, or the computer's. */
  const scheme = computed<Scheme>(() => (theme.value === 'system' ? computer.value : theme.value))
  watchEffect(() => applyLook(host.root, { theme: theme.value, accent: accent.value }), {
    flush: 'sync',
  })

  /** Chooses `look`'s parts, applies them, and keeps the whole. */
  const choose = (look: Partial<Look>): void => {
    if (look.theme !== undefined) theme.value = look.theme
    if (look.accent !== undefined) accent.value = look.accent
    host.kept.keep(LOOK_KEY, JSON.stringify({ theme: theme.value, accent: accent.value }))
  }

  return { theme, accent, scheme, choose }
})
