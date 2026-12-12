# ADR-0041: Controlling the instrument from the app

- Status: Accepted
- Date: 2026-12-11
- Phase: P4.06a; amended in P4.06a′ (2026-12-12): the view's ROI made the camera's, and a mode's pixel size, decisions 5 and 6; in P4.06b (2026-12-12): the stage held by a job, a jog held by its page, and an alarm's reason, decisions 3, 7 and 8; in P4.06b′ (2026-12-12): a press told from a hold, and the stage's keys, decision 9; in P4.06c (2026-12-12): the objective and the light observed and held by a job, and the controls waiting while one runs, decisions 1, 3 and 10; in P4.06c′ (2026-12-12): the live view in µm, decision 11; in P4.06c″ (2026-12-12): a point centred, and the arrows as the image shows them, decision 12; and in P4.07b″ (2026-12-12): a halt cancelling the hardware jobs, decision 13

## Context

- **The Control tab sets the instrument while the user watches it** (plan §9, P4.06). Several pages may be open, and a scan, a capture, an autofocus, a calibration or an extension's workflow may set the camera too, through the HAL, not the Things.
- **The camera's settings were functional properties:** `config`, `mode`, `exposure`, `gain`, `bit_depth`, `binning` and `roi`, each read from the camera when asked. teta-wot observes data properties only (its `FunctionalProperty` isn't observable), so the app read each of them every second ([ADR-0039](0039-the-typed-client-and-live-properties.md)), and a change made elsewhere reached a page only at its next read.
- **The camera takes a configuration only while stopped** (the HAL's contract). A write to the camera while it streamed failed as `busy`, a 500: the user had to stop the live view, change the exposure, and start it again.
- **The jobs run hardware jobs one at a time** (ADR-0020). A write between a scan's frames either failed, if the scan's stream ran, or changed the scan's own settings.
- **The HAL tells its changes:** each device's events, `Configured` among the camera's, go to every subscriber on a channel of its own.
- **Q51:** what teta-wot lacks is added upstream first. Observing a functional property would be such an addition.
- **The stage moves while the user watches too** (P4.06b). A jog runs until it is told to stop: a page that went mid-jog, closed, crashed or cut off, left the stage running to the end of its travel. A move during a scan was taken, and moved the scan's stage under it. An alarm's reason reached only the stage's subscribers, not the Thing. A halt during a job stopped the move in progress only: the job's next step moved the stage again (P4.07b″).

## Decision

1. **The instrument's settings are observed through read-only data properties beside the functional ones** (Q83). The camera's is `configured`: the configuration as the camera last took it, whoever set it, kept from the HAL's `Configured` event on a thread of the camera Thing's own, and read once when the Thing starts, after it subscribed. Pages observe `configured`, and write `config` or one of its parts, whose API is unchanged. Nothing is needed from teta-wot. The objective's is `current`, the objective fitted in full or `null`, and the light's `state`, its channel's, each kept from its mount's events, `Fitted` and `Changed`, the same way (P4.06c).
2. **A write while the camera streams is made around a stop and a start** (Q82):
   - the configuration is checked against the capabilities first, so a value the camera doesn't take is refused while the stream goes on;
   - then the camera is stopped, configured, and started again into the live view's sink, the frame bus, as a capture's `restore` does;
   - writes are made one at a time, under a lock held across the stop and the start.
3. **A write while a hardware job runs is refused, naming the job** (Q85): `busy: <job> is using the camera, as job <id>`. A queued job doesn't hold the camera, and a compute job never does. The stage is held the same way (P4.06b): a move, a jog or homing is refused, `busy: <job> is using the stage, as job <id>`; a halt and a jog's end never are. So are the objective and the light (P4.06c): an objective fitted or removed, and the light turned on or off, dimmed or its colour temperature set, are refused, `busy: <job> is using the objective`, or `the light`. All ask the jobs, by one check of theirs.
4. **The camera panel shows `configured` and writes each setting to its own property,** so a refusal is shown at that field, in the camera's words. The trigger, which has no property of its own, is written with the configuration. Its choices and ranges come from the camera's capabilities.
5. **The live view's ROI is made the camera's own** (P4.06a′). *Crop to ROI* turns the view's ROI, in frame pixels, into the camera's, in the mode's pixels before binning: offset by the region read out now, multiplied by the binning, and widened outward to the camera's `roi_step` on each axis, held inside the sensor. *Whole sensor* writes the configuration with its ROI cleared: teta-wot takes a property's body of `null` as no body, even for one that may be `null`. Both are offered only for a camera with an `roi_step`. The view fits each new frame, and places its ROI afresh in its middle.
6. **A mode tells its pixel's size,** µm on the sensor, a binned mode's pixel being its sites together (`pixel_um`; unknown when absent). The µm without a calibration come from it (Q86).
7. **A jog is held by the page that asked for it** (Q84, P4.06b). `jog` takes `hold_ms`, 500 by default, 50 to 10,000: asked for again along the same axis at the same speed while the stage jogs, it goes on, held anew; not asked for within its hold, the stage Thing stops it. Any other jog is refused until it stops. The watchdog is the Thing's, a task of the server's, counting the server's own time, so every stage driver has it.
8. **An alarm says why** (P4.06b): the stage Thing's `alarm`, observed, is the stage's last failure while it is in alarm, and `null` when it isn't, kept from the HAL's `Error` events as `configured` is from the camera's.
9. **A press steps, and a hold jogs** (P4.06b′). A button or key let go within 300 ms steps, by `move_by`; held past it, it jogs at the stage's speed, held to the axis's fastest, asked for again every 200 ms with a hold of 500, and stopped on release. A renewal isn't asked for while the last is unanswered, and the stop waits for it. One press at a time. A press lost, the page hidden or left, the window's focus gone or the pad disabled, stops its jog and makes no step. The keys are the Control tab's while it is open, outside a field, a list, a menu, a dialog, a toolbar, a group of tabs or a slider, and not once something else has taken them: the arrows for x and y, up being +y, Page Up and Page Down for z, and Escape to halt.
10. **While a hardware job runs, the Control tab's controls wait** (P4.06c). The tab reads the hardware job running from `jobs.active`, names it in a status line under its title, and tells each panel it is held: the camera's fields, the stage's moves, homing, pad and speed, the objective's chooser and the light's controls are disabled. *Halt* never is. The server's refusal stays the guard, and a refusal at a field still shows one already on its way.
11. **The live view in µm** (P4.06c′). A frame pixel's size is a sensor pixel's at the sample, unbinned, times the first mode's width over the mode's and times the camera's binning, as the workflows take it. The sensor pixel is the calibration's, from `calibration.current` when its objective is the one fitted, or else nominal, the first mode's pitch over the objective's magnification, and said to be. There is none without an objective. `calibration.current` is read, not observed: the page reads it again when the objective changes and when a hardware job ends, as a calibration is one, and once a minute besides. With it come a scale bar over the frame, 1, 2 or 5 × 10ⁿ µm, the shortest at least 60 CSS pixels long, in the overlays' line and halo; and, among the view's numbers, the frame pixel's size and the cursor's place, in frame pixels and in µm from the frame's middle.
12. **A point centred, and the arrows as the image shows them** (P4.06c″), through the calibration's `camera_to_stage` for the objective fitted. A double-click on the frame moves the stage by `M · p`: `p` the point's offset from the frame's middle, taken to the sensor's unbinned pixels by the first mode's width over the mode's and the camera's binning, as the SDK's `to_stage` takes it. Without a calibration, a notice says one is needed, and nothing moves. The pad's ways along x and y, and the arrow keys, go right, left, up and down in the image, and the buttons are named so: the stage goes towards what lies that way. A step is one `move_by` along the image's way exactly; a jog is along the stage's axis nearest it, as a jog is along one axis, the two ways always taking an axis each. Without a calibration they are the stage's own axes, as in decision 9. z is never the image's. Both features take the calibration from one place, `api/calibration.ts`.
13. **A halt cancels the hardware jobs** (P4.07b″), the one running and those waiting, as their next step would move the stage again. Those waiting are cancelled first, so none starts as the one running ends. Until they have ended, a move that one makes before it hears its cancel is stopped as it is seen, every 10 ms. The halt ends when the stage is still, and doesn't wait for the jobs; until they have ended, a move is refused as in decision 3. Compute jobs go on. A scan keeps the tiles it has taken, as when it is cancelled, and takes none where the halt left the stage. *Halt* and Escape don't ask first. The Control tab's status line says so while a job runs.

## Consequences

- **Gains:**
  - A change reaches every page as it is made, with nothing read each second.
  - The exposure is changed in one step while watching the frames, which is what the Control tab is for.
  - A job's settings are its own until it ends.
  - The camera reads out only the region looked at, and a smaller one sooner: the virtual camera's frames of half the rows come at 100 a second rather than 53.
  - No page can leave the stage jogging, and no page can move it under a scan.
  - While a job runs, no control is offered that the server would refuse, and the job is named once for all of them.
  - What is seen is measured in µm as soon as an objective is fitted, and in the calibration's µm once there is one, the same as a scan's dataset says.
  - What the user sees is what they point at: a feature is centred by a double-click, and an arrow moves the view the way it points, however the camera is turned (P4.06c″).
  - After a halt nothing asked for before it moves the stage, whichever page or program asked (P4.07b″).
- **Costs:**
  - A write while streaming leaves a gap of a frame or two in the live view.
  - Each Thing with such settings keeps a mirror and a thread to follow its device's events.
  - The camera's `configured` and its functional properties say the same thing twice in its description, and so do the objective's `current` and the light's `state`.
  - The virtual camera renders the whole sensor for a cut, so a crop costs it what the whole frame does.
  - After a crop, the view's ROI is placed afresh, not kept on the same sample.
  - A page whose renewals are late by more than the hold, a stalled tab or a slow network, stops its jog: the safe side, and it starts again on the next press.
  - A jog begins 300 ms after the press, the time it takes to tell it from a step.
  - The arrows are the stage's in the Control tab, and so don't scroll its pane.
  - A nominal µm is off by the objective's own error, about 0.6 % on the simulator; it is said to be nominal.
  - The arrows change their meaning when the pixel size is first calibrated: on the simulator ↑ goes from the stage's +y to its −y. The buttons' names and the pad's hint say which (P4.06c″).
  - A held arrow jogs up to 45° off the image's way on a camera turned that far; by the camera's own turn, usually under a degree.
  - A halt meant only for a moment ends a scan that may have taken hours, its tiles kept, and Escape is pressed more easily than *Halt*. It is the safe side: the stage may be stopped for what it is about to touch (P4.07b″).
- **To watch:**
  - A real camera that takes long to stop or start makes each write that long (M5's Tucsen).
  - A device whose events can be lost would leave its mirror stale; the HAL's channels don't lose events.
  - The Tucsen's ROI step and its timing, and the pixel size its driver gives (M5).
  - Whether 300 ms suits the hand on a real stage, and whether a step of the pad should follow the objective (P4.06c).
  - grblHAL's own jog ends at its soft limits; the hold adds the end a page's going needs, over the serial line's latency (the real stage's driver, M5).

## Alternatives considered

- **Observable functional properties in teta-wot,** upstream first (Q51): the server would have to read each one on a timer or be told when to, which is what the mirror does with the device's own events; the mirror needs no release of teta-wot.
- **An event, `configured`, after which the app reads every setting again:** the app's live properties already read again after a Thing's events ([ADR-0039](0039-the-typed-client-and-live-properties.md)), but each change would cost a read of every setting, and the polled reads would stay.
- **Refusing a write while streaming, and having the page stop and start the stream around it:** every client would have to do it, and two pages doing it at once would fight.
- **Holding the camera with a lock a job takes:** the jobs already run one hardware job at a time; asking the jobs which one runs needs no second lock to keep in step with them.
- **A jog's end left to the page,** with `stop_jog` on release and on the page's `pagehide`: a page that crashes, or loses the network, sends nothing, which is the case to guard.
- **A jog of a set distance, asked for again and again:** each a move that ends by itself, as grblHAL's own jogs are; but the stage would stop and start between them, and each would be refused as busy while the last ran.
- **A step on press and a jog only on a double press, or a jog on press and no step:** a step and a jog are both wanted from the same button, and a hold is how a hand tells them apart; 300 ms is about the longest a tap takes.
- **Each control left enabled while a job runs, its write refused at its field** (P4.06a and P4.06b, until P4.06c): each refusal is found by trying, four panels' worth, and the job is named at whichever field was tried.
- **`calibration.current` observed,** kept by the server as the objective's `current` is: the server would have to follow the calibration store's changes as well as the objective's; a calibration is made only by a job, whose end the page sees, so a read then is as soon.
- **The scale bar in the theme's colours:** its text's colour is light in the dark theme, and a light bar is lost on a bright field; the overlays' line and halo are seen on either, as the crosshair's are.
- **The arrows as the live view's, panning it:** the view pans by dragging, and the stage is what an arrow is for in the Control tab; the view's own handles keep their arrows.
- **A jog along the image's way exactly,** by two axes at once: the stage's `jog` takes one axis, as grblHAL's pendants do, and a held arrow is for going somewhere, not for going straight; a step is exact.
- **The arrows always the stage's axes:** an arrow that moves the view at an angle, or the other way, is what the calibration is there to end.
- **Centring nominally, without a calibration:** the pixel's size is known within a per cent, but not which way the camera is turned or mirrored, so the stage could go the wrong way.
- **A halt pausing a scan, not cancelling it** (P4.07b″): the tile it stopped short of would have to be moved to again on resuming, and no other job can be paused, so the same button would do two things. A scan's resume from a halt can be added to this.
- **A cancelled job refused the stage by the HAL** (P4.07b″): every workflow would need a stage of its own that knows its job. Stopping what moves until the jobs have ended needs nothing of them, an extension's workflow included, at the cost of a move of some 10 ms at worst.
