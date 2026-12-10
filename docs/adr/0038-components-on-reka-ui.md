# ADR-0038: Components on reka-ui

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.02b; amended in P4.02b′ (2026-12-10): buttons, checkboxes and switches, decisions 10 to 13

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
10. **Buttons take three of the five props,** `id`, `label` and `disabled`, as ARIA gives a button neither a read-only nor an invalid state; a press is told as `click`, and a disabled button, natively so, is out of the tab order. Each is a button, not a form's submit, unless asked.
    - **`Button`** in four kinds: primary, one to a task; outlined, unless another is asked; dangerous, to delete or shut down; bare. Its label is its text, and an icon may stand before it, saying nothing more.
    - **`IconButton`:** its label is required, and is its name as `aria-label`, as nothing else names it. One control square, bare unless asked.
11. **The buttons' looks are the pairs ADR-0037 promises:** primary, the accent's fill with its text, darker under the pointer and held down; outlined, the accent's text in a field's line, on the tint under the pointer; dangerous, the danger's text and line, the line doubled under the pointer, as the danger's text isn't promised on the hover's grey; bare, the text, on the hover's grey. A border not drawn is kept, clear, so forced colours draw it: `--line-clear`, a token, as colours are written nowhere else.
12. **`Checkbox` and `Switch` are reka-ui's,** 2.11.0, on the five props, on or off as a boolean `v-model`:
    - buttons in the roles of a checkbox and a switch: Space turns a checkbox, and Enter doesn't, as WAI-ARIA's pattern has it; Space or Enter turns a switch;
    - **read-only is ours,** as reka-ui's have no such state: `aria-readonly`, still in the tab order, and a change reka-ui asks for isn't taken;
    - in a field, the field's label is `for` it, so pressing the label turns it;
    - no mixed state yet: a page that needs one adds it.
13. **Their target is the least a control may be,** 24 px (2.5.8), with what is drawn centred in it: the box, the track and the knob at the tokens' sizes. On, the accent's fill, the state said by the check or the knob in the fill's text; invalid, the danger's line doubled by a ring outside it, so it shows on the fill; read-only, the open surface with a hairline, the check or the knob in the text; disabled, the pane, muted.

## Consequences

- **Gains:**
  - A page sets a control's name, states and value the same way for every control, and a field wires itself.
  - A number is read the same on every computer, and a wrong one is never taken quietly.
  - Every page is checked by axe as it is built, in both themes.
  - A checkbox and a switch keep WAI-ARIA's keys without our writing them, and are read-only like the fields.
- **Costs:**
  - The number field is ours to keep: its reading, its keys and its words.
  - A control's id given inside a field reaches the field's label one tick after the first draw.
  - reka-ui ships with the app, with what it needs, among them `@floating-ui` and `@vueuse`: 17 packages, each MIT or Apache-2.0.
  - A checkbox's or a switch's read-only state is ours to keep in step with reka-ui's: its tests hold it.
- **To watch:**
  - **axe has no rule that a hint describes its control:** `Field`'s unit tests hold that, not the specs.
  - **What a live region says** isn't checked by axe or by Playwright: a screen reader, by hand, is the check.
  - **An invalid checkbox's ring** is a shadow, which forced colours don't draw; its line still is.
  - **Chromium doesn't pass `aria-readonly` on a checkbox or a switch** to its accessibility tree, on any element, as of Chromium 156, though it does on a text box: a screen reader in Chromium says such a control's state, not that it is read-only. The attribute is ARIA 1.2's, kept for those that do.

## Alternatives considered

- **reka-ui's number field:** it moved a value out of range into it without a word, and read numbers by the computer's locale (OScope's finding).
- **`<input type="number">`:** browsers show and take the decimal separator by locale, give an empty value for one they can't read rather than refusing it, and draw spin buttons under 24 px.
- **Ids passed by hand** from a field to its control: each page would wire them, and one forgotten leaves a control unnamed.
- **A form library:** a new class of dependency for what provide and inject do here.
- **`<input type="checkbox">`, drawn by our own styles:** it has no switch and no read-only state either, so the guard would be ours as it is; reka-ui gives a switch its role and both their states to style, and the same library is P4.02c's choosers and what floats.
- **Buttons taking all five props:** a read-only or invalid button means nothing to a screen reader, and `aria-readonly` isn't allowed on one.
