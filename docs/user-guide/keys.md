# The keys

Every key the app answers, by where the focus is. Tab and Shift+Tab move from control to control everywhere, and Enter or Space presses the button with the focus. The keys of the shell, the Control tab, the Gallery's cards and the viewers do nothing with Alt, Ctrl or ⌘ held. A key taken by the place with the focus isn't also taken by the shell: the live view's `1` doesn't open the Control tab, and Escape in the status panel doesn't halt the stage.

## The shell

| Key | Where | What it does |
|---|---|---|
| Tab | At the page's top | Reaches **Skip to the content** first, which takes the focus to the tab's heading. |
| 1 to 8 | Anywhere but a field, a list, a menu or a dialog | Opens the tab of that place in the rail: 1 Control, 2 Scan, 3 Gallery, 4 Workspace, 5 Settings, 6 Logging, 7 About, 8 Power. Held, it opens one. |
| ↑ ↓ ← → | On the rail | Moves to the tab before or after, round from the last to the first. Without Shift. |
| Home, End | On the rail | Moves to the first or the last tab. |
| Enter | On the rail | Opens the tab with the focus. |
| Escape | In the status panel | Closes it, and gives the focus back to the Status Indicator. |
| F8 | Anywhere | Takes the focus to the first notice shown. |
| Escape | On a notice | Closes it. |

## Controls and dialogs

| Key | Where | What it does |
|---|---|---|
| Enter | In a number field | Sends its value. Leaving the field sends it too. |
| Escape | In a number field | Puts back the value it had. |
| ↑ ↓ | In a number field | Steps it up or down. |
| Enter | In a field with **Apply** beside it | Applies it, as in [Settings, System](settings.md#system). |
| ← → ↑ ↓ | On a row of choices, such as **What to scan** | Moves among them. Tab reaches the one chosen. |
| ← → ↑ ↓, Home, End, Page Up, Page Down | On a slider | The browser's own: moves it. |
| Enter, Space, ↑ ↓ | On a list that opens, such as **Mode** | Opens it, moves among its choices, and takes one. Escape closes it unchanged. |
| Escape | In a dialog | Closes it. A press beside it does the same. |
| Enter | In a dialog that asks for a name | Gives the name, as **Make it** does. |
| Escape | In a dialog that asks to confirm | Cancels. It opens on **Cancel**, and a press beside it does nothing. |

## The Control tab

| Key | Where | What it does |
|---|---|---|
| ← → | In the tab, but a field, a list, a menu, a dialog, the rail or a slider | Steps the stage along x, or jogs it while held. Once the pixel size is calibrated, left and right in the image. |
| ↑ ↓ | The same | Steps or jogs along y; once calibrated, up and down in the image. |
| Page Up, Page Down | The same | Steps or jogs z, up and down. |
| Escape | The same | Halts the stage, and cancels the job holding the instrument and those waiting. |
| `+` or `=`, `−` | On the live view | Zooms in or out about the middle. |
| 0 | On the live view | Fits the frame to the view. |
| 1 | On the live view | Shows the frame one to one. |
| ← → ↑ ↓ | On the ROI's box or a corner | Moves it, or the corner, a pixel; ten with Shift. |
| ← → ↑ ↓ | On the profiles' point | Moves it a pixel; ten with Shift. |

The step is the one chosen in **Step and jog**. A key's press shorter than 0.3 s steps; held longer, it jogs until you let go.

## The Gallery

| Key | Where | What it does |
|---|---|---|
| ← → ↑ ↓ | On a dataset's card | Moves to the card beside, above or below. The cards are one Tab stop. |
| Home, End | On a card | Moves to the first or the last card. |
| Enter | On a card | Opens its dataset. |
| Delete | On a card | Asks to delete its dataset. |

### The viewer

| Key | Where | What it does |
|---|---|---|
| `+` or `=`, `−` | On the picture | Zooms nearer or farther. |
| 0 | On the picture | Shows the whole frame. |
| ← → ↑ ↓ | On the picture | Moves the view, unless a shape is chosen with **Choose**. |
| Page Up, Page Down | On the picture | Goes to the frame before or after. |
| Delete or Backspace | On the picture, a shape chosen | Removes the shape. |
| ← → ↑ ↓ | On the picture, with **Choose**, a shape chosen | Nudges the shape a pixel of the frame; ten with Shift. |
| Escape | On the picture, with **Choose**, a shape chosen | Chooses no shape. |
| Space | On the picture, drawing | Adds a point at the crosshair in the middle of the view. Move the view under it with the arrows. |
| Enter | On the picture, drawing a polygon | Ends the polygon. |
| Escape | On the picture, drawing | Lets go of the shape begun. |

### 3D and the surface

| Key | Where | What it does |
|---|---|---|
| ← → ↑ ↓ | On the volume or the surface | Turns it 10°; 45° with Shift. |
| `+` or `=`, `−` | On the volume or the surface | Zooms nearer or farther. |
| 0 | On the volume or the surface | Shows the volume from in front, or the surface from above. |
| ← → ↑ ↓ | On the map, under the surface | Moves the profile's line a pixel; ten with Shift. |
| ← ↓, → ↑ | On the profile's chart | Goes to the sample before or after; ten with Shift. |
| Home, End | On the profile's chart | Goes to the first or the last sample. |

## The Workspace

| Key | Where | What it does |
|---|---|---|
| Ctrl+Z or ⌘+Z | In the recipe or template editor, outside a text field | Undoes the last change. |
| Ctrl+Shift+Z or Ctrl+Y, with ⌘ the same | The same | Redoes it. |
| Alt+↑, Alt+↓ | In a recipe's step | Moves the step up or down. |
| Alt+↑, Alt+↓ | In a template's block | Moves the block up or down. |
| ↓ ↑ | In **Search the nodes** and its list | Moves between the search and the nodes. |
| Escape | In **Search the nodes** and its list | Closes it. |
| Escape | In the name of an input, a step or an output | Puts back the name it had. |

In a text field, Ctrl+Z is the field's own undo.

See also: [The guide](README.md) · [Control](control.md) · [Gallery](gallery.md) · [Workspace](workspace.md) · [Settings](settings.md) · [Power](power.md)
