# Control

The Control tab, headed *Control and Live View*, is where you look through the microscope and drive it by hand. On the right is the camera's live view. On the left, a pane holds a panel for each part of the instrument: **Camera**, **Stage**, **Autofocus**, **Objective** and **Light**, with **Halt** pinned at its foot. A change made here shows at once in any other window open on the app, and a change made elsewhere shows here.

## Its parts

- **The live view:** the camera's frames, as they come. Under it, **Start** or **Stop**; the **Overlays**; **Steady**; **Crop to ROI** and **Whole sensor**; and the view's numbers: *Rate*, *Exposure to acknowledgement*, *Receipt to paint*, *Zoom*, *Frame*, *Pixel* and *Cursor*.
- **Camera:** *Mode*, *Bit depth*, *Binning* when the camera offers one, *Exposure, ms*, *Gain*, *Trigger* and *White balance*.
- **Stage:** where it is, its state, the **Step and jog** pad, **Move to**, and its speed.
- **Autofocus:** how sharpness is measured, how far to search, and what the last search found.
- **Objective:** the one fitted.
- **Light:** on or off, its intensity and its colour temperature.
- **Halt:** stops the stage at once. It is never disabled and never scrolls out of view.

## Start and stop the live view

1. Press **Start**. It says *Starting…*, then the frames come, and the button becomes **Stop**.
2. Press **Stop** to stop the camera. The view says *The camera is stopped.*

The view takes frames only while this tab is open and the page is shown. Leave the tab and come back, and the frames come again; the camera streams until you press **Stop**.

Under the view, *Rate* is frames a second; *Exposure to acknowledgement* and *Receipt to paint* are how long each frame took to reach the screen, in ms. *Frame* is the size of the frames sent, and their JPEG quality, with *lowered for the link* when the link is slow.

## Look closer

- **Zoom** with the wheel, about the pointer, or click the view and press `+` and `−`. `0` fits the frame to the view, and `1` shows it one to one. *Zoom* says 100 % at one to one; nearer than that, each pixel is a square.
- **Pan** by dragging.
- **Steady,** on at first, takes the microscope's vibration out of the view, and its reading says how far it shakes and how fast. It changes what is shown, not what is captured: a scan has [a switch of its own](scan.md#plan-a-scan).
- **The scale bar** at the frame's bottom left grows and shrinks with the zoom. *Pixel* is a pixel's size at the sample. Both say *nominal* until the pixel size is calibrated for the objective fitted: until then it is worked out from the camera's pixels and the objective's magnification.
- **Cursor** says the frame's pixel under the pointer, and how far it is from the frame's middle in µm.

## The overlays

Press each button beside **Start** to switch it on, and again to switch it off.

- **Crosshair:** lines through the frame's centre.
- **ROI:** a box, a region of interest, in the middle of what is shown. Drag it to move it, and drag a corner to stretch it. Hold Shift and drag to draw another. Under the view, *The ROI's statistics* gives each colour's mean, standard deviation, least and greatest.
- **Histogram:** each colour's counts, from 0 to full scale, in a panel over the view's top-left corner, with the share saturated. **Logarithmic** shows the counts on a log scale.
- **Saturation:** red blocks over every saturated part of the frame.
- **Profiles:** dashed lines across and down the frame, through a point, with each colour's values along the view's bottom and right edges. The point is the frame's middle until you click the view to choose another.


## Read only part of the sensor

With the **ROI** on, **Crop to ROI** makes the camera read that region alone, so frames come faster. Its edges are widened to what the camera can read, and the view fits the new frames. **Whole sensor** goes back to the whole frame. Both are there only for a camera that can read a region.

## Set the camera

Each field is sent as you commit it: press Enter, or leave the field. The camera goes on streaming; the view may miss a frame or two. A refusal shows at its field, in the camera's words.

1. Choose a **Mode**. Each says its size and its fastest rate.
2. Type the **Exposure, ms** and the **Gain**. Each field's range is under it; a value outside it is refused at the field, such as *At most …*, and nothing is sent.
3. **Trigger** is *Free-running* for the live view.
4. **White balance** sets the red, green and blue gains. [Settings, Camera](settings.md#camera) can also balance them for the light.

## Move the stage

The panel shows x, y and z in µm, and *State*: *Still*, *Moving*, *Jogging*, *Homing* or *In alarm*.

**To a place:**

1. Under **Move to**, type x, y and z. Each is held to its axis's travel as you type it.
2. Press **Move**. *State* says *Moving* until the stage is there.

**A step or a jog:** press a button of **Step and jog** to step, or hold it to jog until you let go. A press shorter than 0.3 s steps.

- *+y*, *−x*, *+x* and *−y* move along x and y; *+z, up* and *−z, down* along z.
- Choose the step for x and y, 1, 10, 100 or 1,000 µm, and for z, 0.5, 5 or 50 µm.
- The arrow keys do the same for x and y, and Page Up and Page Down for z, under the same terms as Escape below. ↑ is +y.
- A jog stops when you let go, or if the window loses the focus, or the page is hidden or closed.

**Halt** stops the stage, and cancels the job holding the instrument and any waiting behind it. Escape does the same, unless the focus is in a field, a list, a menu, a dialog, the rail or a slider.

**Speed, µm/s** is the speed of a move that names none, and of a jog, held to the axis's fastest. **Reset** puts back the server's own, 5000.

**In alarm:** the panel says *The stage is in alarm: … Home it to clear the alarm.* Press **Home**. *State* says *Homing*, and once the stage is homed the alarm clears.

## Choose the objective and set the light

Objectives are swapped by hand: say which one you fitted under **Fitted**, so that sizes in µm, scans and autofocus are right. Each is listed with its magnification and numerical aperture; under the field are the model and working distance of the one fitted. With *None fitted*, the camera sees nothing but its own noise.

Under **Light**, switch it **On** or off, and type its **Intensity, %** and **Colour temperature, K**. The colour temperature is empty, with *The light's own*, until you set it.

## Autofocus

1. Choose **How sharpness is measured**, or keep the one given.
2. Type **How far to search, depths of field**, each side of where the stage is. Once a search has run, its hint says the reach in µm with the objective fitted.
3. Press **Autofocus**. A bar shows how far the search has got; **Cancel** stops it where it is.

At its end the panel says where it found focus, and how far above or below where it started; or why it found none, such as *the curve is flat* over bare glass, and that the stage went back to where it started. The curve shows sharpness against z, a coarse sweep and a fine one, with the focus marked. *The curve's numbers* holds them as a table. The measure and the reach you chose are kept as you leave the tab. Autofocus needs an objective fitted, and holds the instrument while it runs.

## Centre a point

Once the pixel size is calibrated for the objective fitted ([Settings, Calibration](settings.md#calibration)):

- **Double-click a point** in the view, and the stage moves it to the frame's middle.
- **The pad and the arrows go by the image:** *Right in the image*, *Left in the image*, *Up in the image* and *Down in the image*. The view goes the way the arrow points.

Without a calibration, a double-click only shows a notice saying one is needed, and the pad and arrows move the stage's own axes.

## While a job holds the instrument

A scan, an autofocus, a calibration, a capture or a hardware workflow holds the instrument while it runs. The pane says *The … job is using the instrument: its controls wait until it ends.* The panels' controls are disabled until it ends, but **Halt**, which cancels the job.

## What it says

| It says | What it means |
|---|---|
| *Waiting for the first frame.* | The camera streams, and no frame has come yet. |
| *No new frame for a while: the stream has stopped, or is slow.* | Frames have stopped coming, as when the camera stopped elsewhere. |
| *The live view stopped: …* | The server refused the stream; it says why. |
| *busy: scan … is using the camera, as job …* | A camera setting was refused while a job holds the camera. Wait for it, or cancel it. |
| *The move was refused: …* or *The stage was refused: …* | The server refused the move, such as while a job holds the stage. |
| *The camera didn't take the ROI: …* | The camera refused the crop. |
| *A double-click centres a point once the pixel size is calibrated…* | Calibrate the pixel size first. |
| *The instrument is at Fault: …* | A notice from the Status Indicator, such as for an alarm. |

See also: [Scan](scan.md) · [Settings](settings.md) · [The keys](keys.md#the-control-tab) · [The guide](README.md) · [ADR-0041](../adr/0041-controlling-the-instrument-from-the-app.md) · [Checkpoint E](../m4/manual-tests.md#checkpoint-e-the-instrument-controlled-from-the-app)
