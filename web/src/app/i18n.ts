// The app's strings, through vue-i18n: English only (Q50), every string by its key.
import { createI18n } from 'vue-i18n'
import en from './strings/en'

/** The shape of the strings: every language has the same keys as English. */
export type Strings = typeof en

/** The strings' plugin. */
export function createStrings() {
  return createI18n<[Strings], 'en', false>({
    legacy: false,
    locale: 'en',
    fallbackLocale: 'en',
    messages: { en },
  })
}
