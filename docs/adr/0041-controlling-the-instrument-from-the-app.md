# ADR-0041: Controlling the instrument from the app

- Status: Accepted
- Date: 2026-12-11
- Phase: P4.06a; amended in P4.06a′ (2026-12-12): the view's ROI made the camera's, and a mode's pixel size, decisions 5 and 6

## Context

- **The Control tab sets the instrument while the user watches it** (plan §9, P4.06). Several pages may be open, and a scan, a capture, an autofocus, a calibration or an extension's workflow may set the camera too, through the HAL, not the Things.
- **The camera's settings were functional properties:** `config`, `mode`, `exposure`, `gain`, `bit_depth`, `binning` and `roi`, each read from the camera when asked. teta-wot observes data properties only (its `FunctionalProperty` isn't observable), so the app read each of them every second ([ADR-0039](0039-the-typed-client-and-live-properties.md)), and a change made elsewhere reached a page only at its next read.
- **The camera takes a configuration only while stopped** (the HAL's contract). A write to the camera while it streamed failed as `busy`, a 500: the user had to stop the live view, change the exposure, and start it again.
- **The jobs run hardware jobs one at a time** (ADR-0020). A write between a scan's frames either failed, if the scan's stream ran, or changed the scan's own settings.
- **The HAL tells its changes:** each device's events, `Configured` among the camera's, go to every subscriber on a channel of its own.
- **Q51:** what teta-wot lacks is added upstream first. Observing a functional property would be such an addition.

## Decision

1. **The instrument's settings are observed through read-only data properties beside the functional ones** (Q83). The camera's is `configured`: the configuration as the camera last took it, whoever set it, kept from the HAL's `Configured` event on a thread of the camera Thing's own, and read once when the Thing starts, after it subscribed. Pages observe `configured`, and write `config` or one of its parts, whose API is unchanged. Nothing is needed from teta-wot.
2. **A write while the camera streams is made around a stop and a start** (Q82):
   - the configuration is checked against the capabilities first, so a value the camera doesn't take is refused while the stream goes on;
   - then the camera is stopped, configured, and started again into the live view's sink, the frame bus, as a capture's `restore` does;
   - writes are made one at a time, under a lock held across the stop and the start.
3. **A write while a hardware job runs is refused, naming the job** (Q85): `busy: <job> is using the camera, as job <id>`. A queued job doesn't hold the camera, and a compute job never does.
4. **The camera panel shows `configured` and writes each setting to its own property,** so a refusal is shown at that field, in the camera's words. The trigger, which has no property of its own, is written with the configuration. Its choices and ranges come from the camera's capabilities.
5. **The live view's ROI is made the camera's own** (P4.06a′). *Crop to ROI* turns the view's ROI, in frame pixels, into the camera's, in the mode's pixels before binning: offset by the region read out now, multiplied by the binning, and widened outward to the camera's `roi_step` on each axis, held inside the sensor. *Whole sensor* writes the configuration with its ROI cleared: teta-wot takes a property's body of `null` as no body, even for one that may be `null`. Both are offered only for a camera with an `roi_step`. The view fits each new frame, and places its ROI afresh in its middle.
6. **A mode tells its pixel's size,** µm on the sensor, a binned mode's pixel being its sites together (`pixel_um`; unknown when absent). The µm without a calibration come from it (Q86).

## Consequences

- **Gains:**
  - A change reaches every page as it is made, with nothing read each second.
  - The exposure is changed in one step while watching the frames, which is what the Control tab is for.
  - A job's settings are its own until it ends.
  - The camera reads out only the region looked at, and a smaller one sooner: the virtual camera's frames of half the rows come at 100 a second rather than 53.
- **Costs:**
  - A write while streaming leaves a gap of a frame or two in the live view.
  - Each Thing with such settings keeps a mirror and a thread to follow its device's events.
  - The camera's `configured` and its functional properties say the same thing twice in its description.
  - The virtual camera renders the whole sensor for a cut, so a crop costs it what the whole frame does.
  - After a crop, the view's ROI is placed afresh, not kept on the same sample.
- **To watch:**
  - A real camera that takes long to stop or start makes each write that long (M5's Tucsen).
  - A device whose events can be lost would leave its mirror stale; the HAL's channels don't lose events.
  - The Tucsen's ROI step and its timing, and the pixel size its driver gives (M5).

## Alternatives considered

- **Observable functional properties in teta-wot,** upstream first (Q51): the server would have to read each one on a timer or be told when to, which is what the mirror does with the device's own events; the mirror needs no release of teta-wot.
- **An event, `configured`, after which the app reads every setting again:** the app's live properties already read again after a Thing's events ([ADR-0039](0039-the-typed-client-and-live-properties.md)), but each change would cost a read of every setting, and the polled reads would stay.
- **Refusing a write while streaming, and having the page stop and start the stream around it:** every client would have to do it, and two pages doing it at once would fight.
- **Holding the camera with a lock a job takes:** the jobs already run one hardware job at a time; asking the jobs which one runs needs no second lock to keep in step with them.
