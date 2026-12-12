# ADR-0038: Components on reka-ui

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.02b; amended in P4.02b′ (2026-12-10): buttons, checkboxes and switches, decisions 10 to 13; in P4.02c (2026-12-10): choosers, tooltips, and what is drawn at the page's root, decisions 14 to 17; in P4.02c′ (2026-12-10): dialogs and notices, decisions 18 to 21; and in P4.07c (2026-12-12): a form from a schema, decisions 22 to 25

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

14. **`Select` is reka-ui's,** on the five props, the chosen value as `v-model`, from options each with a value, a label and perhaps switched off:
    - **its field's text is written from its own options,** never from reka-ui's items: they go as the list closes, and the field showed its placeholder for a moment after each choice (OScope's finding, measured here 19 times in 20);
    - its list opens under its field, at least as wide;
    - **read-only, it is reached and doesn't open:** its opening is ours, and refused; `aria-readonly`, allowed on a combobox. Closed, reka-ui takes no key as a choice.
15. **`ToggleGroup` is reka-ui's,** one of a few, as pressed buttons in a group: Tab reaches the chosen one, the arrows the others. **Never none:** reka-ui takes a press on the chosen one as none, and that is refused. **Read-only,** a press is refused; ARIA has no read-only group of buttons, so only its look says so. **In a field, it is named by the label's id,** `aria-labelledby`, as `<label for>` can't name a group: `Field` gives its label an id, and tells its control.
16. **`Tooltip` is reka-ui's,** shown under the pointer after half a second, or at once for the keyboard's focus:
    - **it stays while the keyboard's focus holds its control, until Escape.** reka-ui hides a tooltip whose control scrolls, and Tab scrolls a control into view, so one reached by Tab never showed (OScope's finding). A pointer's press focuses a control too, but doesn't hold its tooltip;
    - **its control is described by it,** through the hidden copy reka-ui gives it; what is drawn is hidden from a screen reader, which would otherwise meet it again at the page's root;
    - **`IconButton` shows its label in one, and isn't described by it,** or a screen reader would say its name twice. What a page puts on an icon button goes to its button, as the tooltip around it draws no element.
17. **What reka-ui draws at the page's root is styled by one stylesheet,** `ui/layer.css`, in classes that start `ui-`, loaded with the tokens: a scoped style doesn't reach a portal. A list is raised, with the floating shadow, its chosen option on the tint and the one under the pointer or the keys on the hover's grey; a tooltip is on the tooltip's surface, in its text. **What a background shows has a clear line too,** `--line-clear`, which contrast themes draw as they override the background: the tooltip's edge, the option under the keys outlined, the chosen toggle underlined. **axe checks what hides the page from a screen reader,** as an open list does, by itself: the page's own rules then have no page to judge.

18. **`Dialog` and `AlertDialog` are reka-ui's,** open as `v-model:open`, over the page dimmed by `--scrim`:
    - **each is named by its title and described by its description,** both required: without one, reka-ui warns and points `aria-describedby` at nothing;
    - **its buttons are at its foot on the right, the primary last;**
    - **the focus goes into it and stays.** Escape or a press beside it closes a dialog. An alert dialog opens on *Cancel*, takes Escape as *Cancel*, and ignores a press beside it; its confirming button is last, primary or dangerous;
    - **the focus goes back to what had it as it opened,** by our own hand, read as it opens: reka-ui gives it back only to a trigger of its own, and a dialog opens from wherever the page likes.
19. **Notices are ours,** not reka-ui's, whose notices each closed on any Escape in the window and let the focus fall to the page (OScope's finding). **One store,** `ui/notices.ts`, in pinia, raises them from anywhere:
    - four levels, information, success, warning and failure;
    - three shown at once, oldest first, the rest waiting their turn;
    - information and success go after six seconds, which run only while a notice shows and stop while the notices are under the pointer or hold the focus; a warning and a failure stay until closed (WCAG 2.2.1);
    - each kept in a history, newest first, the last hundred, which the status panel reads (P4.04b).
20. **One region draws them,** `NoticeRegion`, which the app mounts once, at the page's bottom right:
    - each a stripe of its level's colour, its icon, its text and a bare close button; its level said before its text to a screen reader;
    - **read out as each shows,** without taking the focus: politely, but at once for a warning or a failure, through two live regions always in the page (WCAG 4.1.3);
    - **F8 takes the focus to the first.** Escape on a notice closes it alone; whether by Escape or its button, the focus passes to the next, or back where it was.
21. **A warning has a colour of its own,** `--warning`, promised as a line, 3 to 1, on what a page and what floats sit on, as success's and danger's are.

22. **A form from a JSON Schema is ours,** `ui/schema/`, for the schemas schemars and Tetera's Python make (M4's Q87): objects, switches, numbers, texts, choices, one of a few objects told apart by a constant, lists, fixed arrays, null or left out, and references, with what stands beside one said over what it refers to. **Anything else is typed as JSON,** and so is a schema where it begins again in itself. The reading is a module of its own, with no Vue in it.
23. **What must be given comes first, in `required`'s order,** which is the order its author declared: schemars sorts the properties by name. The rest goes under *More settings*, where there are two or more of it. Labels are titles, or names with their unit said as one; descriptions are hints.
24. **A value typed is never guessed at:**
    - what is required and has no default starts empty, and is lacking until it is typed;
    - what may be unset is so when it is emptied, or by a choice or a button of its own: null where the schema takes null, left out where it may be;
    - **`check`, before it is sent,** says at each field what it lacks, opens what hides the first, and takes the focus to it.
25. **The server's check is the last word.** Its refusal is shown whole: at the field it names, in code marks or in words after *its*, which takes the focus; or above the form, read out, if it names none, or two. **What sends a form stands beside it:** under it, it moves from under a press as what the last field lacked is said no more.

## Consequences

- **Gains:**
  - A page sets a control's name, states and value the same way for every control, and a field wires itself.
  - A number is read the same on every computer, and a wrong one is never taken quietly.
  - Every page is checked by axe as it is built, in both themes.
  - A checkbox and a switch keep WAI-ARIA's keys without our writing them, and are read-only like the fields.
  - A select never shows its placeholder once chosen, and a tooltip reached by Tab shows; an icon button is named once, and shown in words under the pointer and the focus.
  - A dialog gives the focus back wherever it was opened from; a notice that matters stays until read, and one Escape sends away only what it was meant for.
- **Costs:**
  - The number field is ours to keep: its reading, its keys and its words.
  - A control's id given inside a field reaches the field's label one tick after the first draw.
  - reka-ui ships with the app, with what it needs, among them `@floating-ui` and `@vueuse`: 17 packages, each MIT or Apache-2.0.
  - A checkbox's or a switch's read-only state is ours to keep in step with reka-ui's: its tests hold it.
  - Each of reka-ui's quirks worked around is ours to watch at each of its upgrades: a test fails without each workaround.
  - The notices, their time, their reading out and their keys are ours to keep.
- **To watch:**
  - **axe has no rule that a hint describes its control:** `Field`'s unit tests hold that, not the specs.
  - **What a live region says** isn't checked by axe or by Playwright: a screen reader, by hand, is the check.
  - **An invalid checkbox's ring** is a shadow, which forced colours don't draw; its line still is.
  - **The select's flash is a race in reka-ui:** the spec saw it 19 times in 20 with reka-ui's label back. The unit test that the label is written from the select's own options catches that every time.
  - **A read-only toggle group says nothing to a screen reader** of being read-only.
  - **A tooltip describes its control from hidden text,** which the accessible-name computation allows when the text is pointed at; a screen reader, by hand, is the check.
  - **A notice raised while a dialog is open is read out, but not reached nor pressed until it closes:** reka-ui hides everything outside a modal dialog from a screen reader but live regions, and keeps the pointer for the dialog.
  - **reka-ui doesn't mark a dialog `aria-modal`;** it hides the rest of the page instead, so a list a dialog opens, drawn at the page's root, stays readable.
  - **reka-ui listens for a press beside a dialog only a moment after it shows,** so the press that opened it can't close it: one in the first frame or two is missed. No hand is that fast; the specs wait two frames.
  - **Chromium doesn't pass `aria-readonly` on a checkbox, a switch or a combobox** to its accessibility tree, on any element, as of Chromium 156, though it does on a text box: a screen reader in Chromium says such a control's state, not that it is read-only. A read-only select is in the same case. The attribute is ARIA 1.2's, kept for those that do.

## Alternatives considered

- **reka-ui's number field:** it moved a value out of range into it without a word, and read numbers by the computer's locale (OScope's finding).
- **`<input type="number">`:** browsers show and take the decimal separator by locale, give an empty value for one they can't read rather than refusing it, and draw spin buttons under 24 px.
- **Ids passed by hand** from a field to its control: each page would wire them, and one forgotten leaves a control unnamed.
- **A form library:** a new class of dependency for what provide and inject do here.
- **A form library that reads schemas:** it would bring components of its own beside these, and not read `oneOf` as schemars writes it.
- **The schema checked in the browser too,** by a validator: the server checks it in the extension's own code, which knows more than the schema says; two would differ.
- **`<input type="checkbox">`, drawn by our own styles:** it has no switch and no read-only state either, so the guard would be ours as it is; reka-ui gives a switch its role and both their states to style, and the same library is P4.02c's choosers and what floats.
- **reka-ui's `SelectValue`** for the select's field: the placeholder flashed after each choice.
- **reka-ui's `Toast`** for the notices: each closed on any Escape in the window, and dropped the focus when it went.
- **reka-ui's `DialogTrigger`,** to have the focus given back: a dialog would open only from a button beside it.
- **A `title` for an icon button:** the browser shows it only under the pointer, late, and never for the keyboard's focus.
- **A tooltip that describes an icon button too:** its name, twice.
- **Buttons taking all five props:** a read-only or invalid button means nothing to a screen reader, and `aria-readonly` isn't allowed on one.
