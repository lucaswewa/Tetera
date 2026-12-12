// What a form from a schema tells the fields in it (P4.07c).
import type { InjectionKey, Ref } from 'vue'

export interface FormContext {
  /** What is wrong with a field, by its path. */
  readonly errors: Readonly<Ref<ReadonlyMap<string, string>>>
  /** The controls whose typing is refused, by their own ids: the value isn't what they show. */
  readonly unsettled: Set<string>
}

export const FORM: InjectionKey<FormContext> = Symbol('the form')
