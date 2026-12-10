# ADR-0038: Components on reka-ui

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.02b

## Context

- **Every page from P4.03 on is made of controls:** fields to type into, buttons, checkboxes and switches, then selects, dialogs and tooltips (P4.02c). Each must be reached and used by keyboard alone, read rightly by a screen reader, and drawn from P4.02a's tokens (ADR-0037).
- **They must be alike** in how a page uses them, or every page learns each control anew, and the faults differ from one to the next.
- **Some patterns are intricate:** a listbox's roving focus, a dialog's trapped focus, a popup placed beside what opened it. reka-ui, in the approved stack, does those for Vue, unstyled.
- **OScope's ADR-0042,** read under ADR-0002: reka-ui only where the pattern is intricate; the same five props on every control; a number field of its own, as reka-ui's moved a value into its range without saying so and read numbers by the computer's locale.

## Decision

1. **Components are in `ui/`,** each named in one word for what it is, knowing nothing of any feature. Their words are vue-i18n keys under `controls.` in the app's strings; their tests give words of their own, as `ui/` doesn't import `app/`.
2. **reka-ui only where the pattern is intricate:** a checkbox's states and a switch from P4.02b′, then the choosers and what floats in P4.02c. Where an HTML element does the work, as a text input does, the element is used as it is.
3. **Every control takes the same five props,** `id`, `label`, `disabled`, `readonly` and `invalid`, with its value as `v-model`. `label` is the control's name, as `aria-label`, when no field labels it; in a field, the field's label names it.
4. **Read-only is reached and read, not changed:** the `readonly` attribute keeps the control in the tab order, and a screen reader says it. It is drawn on the open surface with a hairline; a disabled control, out of the tab order, in muted text on the pane.
5. **`Field` labels and describes its control:** a label, a hint and an error. It provides its context, and the control injects it: the label is `for` the control's id, the control is `aria-describedby` the hint and then the error, and an error makes it `aria-invalid`. A control given its own id tells the field. An empty error is none.
6. **`NumberField` is the app's own:**
   - a text input in the role of a spin button, with its value and range, typed with a decimal keyboard;
   - it commits on Enter or when it loses focus, not as it is typed;
   - it reads a point as the only decimal separator, with a sign, an exponent and space around them, whatever the computer's locale;
   - it refuses a value that isn't a number, one with a comma (and says to use a point), and one out of range, and it never moves a typed value into its range. It says why in a line that is both a polite live region and the input's description, and the input is invalid until the next commit. What was typed stays, to be put right; Escape takes it back;
   - the arrows step it from what is typed, if that reads, rounded to 15 significant digits so tenths add up as written, and stop at the range's ends, as a step asked for may;
   - read-only or disabled, it neither commits nor steps. A value set from outside is shown, and a refusal forgotten.
7. **Their look is the tokens':** a field one control high, on the field's surface with its line, the danger's line when invalid. Disabled controls are drawn but not held to 1.4.3 and 1.4.11, as WCAG exempts them. The focus ring is the base styles'.
8. **axe-core checks every page in the specs,** in both themes: WCAG 2.2's rules at A and AA, and axe's best practices. Each fault is named by its rule, impact, element and summary. axe-core is a tool, MPL-2.0, put in the page from `node_modules`; nothing of it ships.
9. **A console error or warning fails a spec,** as an uncaught error does (ADR-0035): Vue's warnings among them. A spec that writes one on purpose says so.

## Consequences

- **Gains:**
  - A page sets a control's name, states and value the same way for every control, and a field wires itself.
  - A number is read the same on every computer, and a wrong one is never taken quietly.
  - Every page is checked by axe as it is built, in both themes.
- **Costs:**
  - The number field is ours to keep: its reading, its keys and its words.
  - A control's id given inside a field reaches the field's label one tick after the first draw.
- **To watch:**
  - **axe has no rule that a hint describes its control:** `Field`'s unit tests hold that, not the specs.
  - **What a live region says** isn't checked by axe or by Playwright: a screen reader, by hand, is the check.

## Alternatives considered

- **reka-ui's number field:** it moved a value out of range into it without a word, and read numbers by the computer's locale (OScope's finding).
- **`<input type="number">`:** browsers show and take the decimal separator by locale, give an empty value for one they can't read rather than refusing it, and draw spin buttons under 24 px.
- **Ids passed by hand** from a field to its control: each page would wire them, and one forgotten leaves a control unnamed.
- **A form library:** a new class of dependency for what provide and inject do here.
