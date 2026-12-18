# The instrument's hardware

What the instrument's camera, its SDK, its stage and its host are, as measured, in one place. Written in P5.01b from its spike in WSL, and from OScope's `hardware.md` (measured on Windows on this PC, 2026-11-12), carried over in Tetera's words; P5.01c adds the devices' place in WSL, and later phases what they find.

**Where things stand (2026-12-15):**

- **The camera** is on the microscope, attached to WSL over USB/IP, and read through Tucsen's Linux SDK. **In WSL it runs as fast and as whole as on Windows** (the verdict, below).
- **The stage controller** isn't connected. Tetera runs on the virtual stage until it is (P5.02 waits for it).
- **The lights** aren't chosen. A light set by hand stands in.

Each fact gives its source:

- **WSL:** measured in WSL on this PC by P5.01b's probe, 2026-12-15, with the camera on the microscope under its brightfield light and a checkerboard on the stage;
- **OScope:** OScope's `hardware.md`, measured or read on Windows on this PC, 2026-11-12 (its own sources: Tucsen's product page and properties document, the Windows SDK's headers, the owner's test tool);
- **SDK:** Tucsen's TUCam headers (`TUCamApi.h`, `TUDefine.h`) and documents, as installed on Windows, and the Linux kit itself;
- **owner:** stated by the owner.

## Camera: Tucsen MIChrome 20

| Item | Value | Source |
|---|---|---|
| Sensor | Sony IMX183, colour CMOS, **rolling shutter**, 5472 × 3648 pixels of 2.4 µm; 13.1 × 8.8 mm | OScope |
| USB | `5453:ec0b`, serial KCLH10224240. USB 3 SuperSpeed (5 Gb/s), on Windows' bus `1-17`; the SDK reports its bus as `0x310`, USB 3.1 | WSL |
| Connectors | USB only: no trigger, no other I/O; free-running | owner, OScope |
| Modes | `TUIDC_RESOLUTION` 0 to 2: **0, 5472 × 3648; 1, 2736 × 1824; 2, 1824 × 1216**; the SDK's text for each is its size, `5472x3648` (`TUCAM_Capa_GetValueText`) | WSL |
| Field of each mode | Modes 1 and 2 bin mode 0's whole field, or crop it: below | WSL |
| Bit depth | `TUIDC_BITOFDEPTH` 8 or 16 | WSL |
| Raw mosaic | One sample a pixel, **RGGB**, read from a cream and a blue square in mode 2: the top-left site the reddest, the bottom-right the bluest | WSL |
| Raw is processed | By the SDK: gamma, contrast and white balance applied; 16 bits rescaled to about 58,000 levels over a black offset of about 2,000 (here, a bright field read about 48,000 in each colour). Linear at gamma 128 and contrast 32, to ±1% over an 8× range of exposure. **Under Tetera's settings, no black offset and no rescale** (P5.03b′): the open sets the black level's offset to its default, 0, and the levels to the whole range; the blue sites read 0 where they are darkest, so black clips at 0, and 16 bits saturate at 65,517, a few at 65,535; 8 bits at 255 | OScope, WSL |
| Exposure | `TUIDP_EXPOSURETM`, in ms, its range by mode and depth, read once the mode and depth are set: at 8 bits 0.0184 to 19,340 ms in mode 0, 0.0050 to 5,272 in mode 1, 0.0039 to 4,136 in mode 2; at 16 bits twice those, read out in full. It is in rows: its step and its least a row's time, its most 1,048,560 rows, its default 830. **A frame takes 3,743 rows' time,** in every mode at every depth: Windows' six rates over these rows' times (P5.03a″). An ROI doesn't change it. Set, it rounds to the nearest row's time: 1,192.49 rows read 1,192, 1,192.51 read 1,193; below the least, the least (P5.03a‴). Changing the mode or the depth takes about 160 ms, and keeps the exposure in ms, rounded to the new row's time, and the gain. (P5.01b's notes had modes 0 and 2 the other way round; P5.03a′ read each.) **Auto exposure on by default;** turned off, it leaves the gain at 0 and the exposure at its least | WSL, OScope |
| Gain | Global gain 0 to 240, default 30, in every mode at both depths, in steps of 1: set between them, it is cut to the step below, 10.6 and 239.6 reading 10 and 239 (P5.03a‴); each colour's gain 0 to 1,366, 256 neutral, on channels 1 to 3 of `TUIDP_CHNLGAIN`. **Auto white balance on by default:** at open, under the halogen, it read red 516, green 256, blue 465 | WSL |
| Other processing | Brightness, sharpness (0 to 160, default 25), gamma (64 to 255, default 210), contrast (0 to 63, default 33), levels (the whole range, 0 to 255 at 8 bits and 0 to 65,535 at 16, put back to it when the depth changes), saturation, hue, colour temperature; mirroring and a vertical flip, which Windows' SDK turns on by default; turns, a negative, HDR. **The SDK keeps a camera's last settings in a profile** (`MIchrome 20_PIDec0b_<serial>.xml`) in the folder `TUCAM_Api_Init` is given, and puts them back at the next open: the mode, the flips, the gain, gamma, sharpness and the colours' gains, not the ROI. Tetera sets each at open (P5.03a′, ADR-0046) | WSL, OScope |
| What it offers | Of the 78 capabilities and 46 properties Tucsen's header names, **26 and 21.** Not offered (`TUCAMRET_NOT_SUPPORT`): enhancement, defect correction, denoising, the image mode, the SDK's image processing and its averaged binning, the data format, timestamps; the black level, the noise level, temperature, HDR's K value. Flat-field correction is offered, but without a flat taken it refuses to be set even to off (`TUCAMRET_NO_RESOURCE`, `0x80000102`), and reads 0 | WSL |
| A frame's numbers | `TUCAM_FRAME`'s `ucDepth` is a code, not bits: 0 at 8 bits, 2 at 16. `ucElemBytes` is the bytes a sample, 1 or 2 | WSL |
| Timestamps | **None.** The SDK's frame index stays 0, so a dropped frame is found by its interval | OScope, WSL |
| ROI | Accepted, but doesn't raise the rate: only the data shrinks. x offset and width rounded down to even; an odd y offset turns the mosaic to GBRG. Off, it reads as the mode's whole frame (`TUCAM_Cap_GetROI`); set (`TUCAM_Cap_SetROI`, before a capture), it reads back as set, and its frames are its size: 912 × 608 in mode 2. **A change of mode turns it off;** a change of depth keeps it. Past the frame's edge, it is accepted and cut to the frame: 1,000 wide at x 2,000 in mode 1 read 736 (P5.03a‴). In WSL too, the rate is the whole frame's: mode 2 at 8 bits about 59 fps whole, 912 × 608 or 1368 × 304; mode 0 at 16 bits 3.3 fps whole or 2736 × 1824, on 2026-12-17's link (P5.03b) | OScope, WSL |
| Rolling shutter | Readout about 60 ms at full resolution, about 15 ms in mode 2 | OScope |
| A fault | **In mode 1 at 8 bits, some frames come with their green sites missing,** wholly or in part, raw as well as colour; never at 16 bits, nor in modes 0 and 2 | OScope, WSL |
| Another fault | **It stops sending, and only a power cycle brings it back** (2026-12-16, in P5.03a's stress step, after hours of captures): a capture started, and the SDK's wait for a frame never returned, whatever its timeout, while one of its threads spun at a whole core. It still answered every other call, opening, reading and setting. Neither a detach and attach, a USB reset from WSL, nor clearing a halt on its endpoints brought frames back; unplugging it did. Not seen again under the same load. **Again that evening** (P5.03a″), in a G1's tests step, after the driver's rate test had streamed every mode at both depths, an hour after Windows had crashed and the camera had been attached again; unplugged and plugged in again, it streamed. Both times it ran at Windows' pace, after a re-attach. **A third time on 2026-12-17** (P5.03a″), in socket 1-17 with the readout slowed by the SDK, in the third run of the driver's rate test in ten minutes, each a new open streaming every mode at both depths | WSL |

## Measured in WSL

P5.01b's probe (`cargo run --release -p tetera-tucsen --example probe`), on 2026-12-15: the SDK's raw mosaic, each frame copied out of its buffer as a driver would; 1 ms exposure, auto exposure off; 30 s a run. A **gap** is an interval over 1.5 times the median, a frame missed; a **broken** frame's green sites' mean is under a quarter of its red and blue sites'. Windows' rates are OScope's, at the same settings.

| Raw | Mode | Frames | Rate | Of Windows' | Data | Interval: median, p99, most | Gaps | Broken |
|---|---|---|---|---|---|---|---|---|
| 16-bit | 0: 5472 × 3648 | 228 | 7.75 fps | 107% | 311 MB/s | 129.8, 131.9, 136.8 ms | 0 | 0 |
| | 1: 2736 × 1824 | 851 | 28.62 fps | 108% | 286 MB/s | 34.1, 37.5, 38.8 ms | 0 | 0 |
| | 2: 1824 × 1216 | 1,089 | 36.63 fps | 108% | 163 MB/s | 27.3, 28.7, 32.0 ms | 0 | 0 |
| 8-bit | 0 | 459 | 15.49 fps | 107% | 310 MB/s | 64.6, 65.7, 70.9 ms | 0 | 0 |
| | 1 | 1,698 | 57.14 fps | 108% | 285 MB/s | 17.6, 18.4, 27.3 ms | 1 | **4** |
| | 2 | 2,148 | 72.17 fps | 107% | 160 MB/s | 13.6, 15.5, 18.3 ms | 0 | 0 |
| **16-bit, 10 minutes** | 0 | 4,527 | **7.55 fps** | 104% | 302 MB/s | 132.2, 149.6, 152.1 ms | **0** | **0** |

- **The rates are Windows' and a little more,** in every mode at both depths: about 310 MB/s at full resolution, against Windows' 289. USB/IP carries the camera's whole rate; the probe's own work was at most 14 ms a frame, and the probe's thread about 30% of a core.
- **The first run of a session** gave mode 0 at 8 bits 11.53 fps, with 94 gaps (115 frames missed); four runs after it, none. OScope saw the same on Windows: its first run of the day, 10.89 fps with 108 gaps, and none when repeated.
- **Mode 1's broken frames** came again at 8 bits: 83 of 1,680 in that first session's run, 4 of 1,698 in the table's; Windows' 281 of 1,595 counted partly-missing green too, by a looser test.
- **The camera's pace that moved was WSL's clock** (found in P5.03a″). WSL's clock runs fast or slow by several per cent, differently from one start of WSL to another, and is stepped to Windows' every 32 s (R11); the journal's steps give its rate hour by hour. A rate timed on it reads high or low by as much. The table's were timed with it 6% to 7% slow: on Windows' clock they are Windows' rates, within a few per cent. Later readings moved with the clock, not the camera: after a detach and attach on 2026-12-16 (P5.01c), mode 0 at 16 bits at 7.26 fps, mode 1 at 16 bits 26.60 and mode 2 at 8 bits 67.29, against Windows' 7.24, 26.57 and 67.26, with the clock 2% slow; after the owner's replug that morning, mode 2 at 8 bits at 72.16 fps, 107%, with it 7% slow; that evening, with it not stepped at all, 100%. The modes still differ by a few per cent: at 13:24 that afternoon (P5.03a″), by the median interval, with the clock 6% slow, the 16-bit modes read 109% and modes 1 and 2 at 8 bits 102% and 100%, on Windows' clock about 102% and 94% to 96%. The driver's capabilities take each mode's rate from its rows' time, as the SDK reads it out at that open.
- **The SDK slows the camera's readout for the link the camera reports** (P5.03a″). At each open the SDK prints the camera's USB transfer rate and the blanking it chooses: until 2026-12-16's afternoon, in socket 1-17, 300.5 or 301.2 MB/s and a blanking of `0x530`; that evening, in socket 1-19, 276.5 and `0x530`; on 2026-12-17, in 1-19, after a cold start and again after a restart of Windows, 217.5 and `0xba5`, every row 2.245 times as long. The camera then read out at 45% of its full rate in mode 0, 49% in mode 1 and 86% to 88% in mode 2, steadily and without a gap, its exposure's ranges 2.245, 2.06 and 1.17 times as long; the frames came at the rows' rate, 58.26 fps in mode 2 at 8 bits against 58.11. Opened again in the same process, the SDK at times chose `0x1a23`, 2.245 times longer again. Moved back to socket 1-17 that afternoon, it reported 255.4 to 255.5 and the SDK chose `0xaae` or `0xaaf`, a readout of 49% of the full rate in mode 0, 53% in mode 1 and 94% in mode 2. The frames came a little slower, at 92% to 95% of the rows' rate: mode 0 at 16 bits at 3.34 fps, mode 1 at 8 bits at 26.48, mode 2 at 8 bits at 58.67, about 131 MB/s in every mode, which is what the link carried. In 1-19 too they came at about 130 MB/s, the rows' rate just under it; on 2026-12-16, in 1-17, the link carried 290 MB/s, mode 0 at 16 bits at 7.26 fps. What lowered it isn't known: since then Windows crashed once and was started again twice, and the camera was replugged three times. The figure moves a little from one open to the next, so the SDK measures it, likely timed on WSL's clock (R11), which ran 4% to 7% slow when it read 300.5 and 2% fast when it read 255.4; Windows was idle. The SDK's info call for it answers 0 on Linux, and it offers no setting for the blanking. Somewhere between 255.5 and 276.5 MB/s, the SDK stops reading out in full.
- **A minute in each mode at each depth** (P5.03b′, 2026-12-17's link, the SDK's blanking `0xa9e`): frames at 92.7% to 93.0% of the rate the rows give, the whole frame at 1 ms, without a gap, a drop or an error; mode 1 at 8 bits gave no broken frame in 1,580. In 10 s at each, 92% to 93.4%, the first frame 0.9 to 1.6 s after the start.
- **Frames come late, and the next early** (P5.03b′): about three times a minute in mode 2 at 8 bits, a frame came 6 to 10 ms after its time, and the next as much before its own, the two together two frames' time: none was missed. An interval over 1.5 frames' time, the probe's gap, took each for one; the driver counts slots of the frames' pace instead (ADR-0046).
- **A frame's time is the longer of its readout and its exposure,** 7.5% more on WSL's clock: in mode 2 at 8 bits, with a readout of 15.7 ms by the rows, frames came 16.9 ms apart at 1, 10 and 15 ms, 18.3 at 17, 21.6 at 20, 32.3 at 30, 53.7 at 50, and 109.5 at 100 (P5.03b′).
- **The SDK's buffer** is asked for one frame at a time, as Tucsen's samples do. Asked for two, every mode ran at about 53% of these rates, the frames' intervals steady: each wait seems to have returned a pair; asked for eight, the SDK crashed. The SDK queues two frames of its own whatever is asked ("Can get 2 frames").

**Each mode's field** against mode 0's (`--field`): one raw 16-bit frame of each mode, its 2 × 2 cells summed, profiled along the rows and columns at a quarter, a half and three quarters of the frame; the checkerboard's edges found where each profile crosses halfway between its darkest and brightest tenths; and each edge matched with the nearest of mode 0's on the same line. **Modes 1 and 2 see mode 0's whole field: they bin it, and don't crop it.** In three runs, the median distance of their edges from mode 0's was 0.09%, 0.10% and 0.15% for mode 1, and 0.20%, 0.24% and 0.07% for mode 2, of the frame; a crop of a twentieth would move an edge a fifth of the frame from its centre by 1%. The board's squares fill most of the field at this magnification, so each line crosses one or two edges; the one on the column at three quarters, which runs along a tilted edge, wanders by 3%.

**The scratch disk** (WSL's own disk, a file on the SSD): `tetera-acquire`'s `recorder` example kept every frame of the virtual camera at full resolution, 12 bits in 16, at the camera's 289 MB/s: 28 of 28 in 4 s, the camera never held, and the first frame read back the same. Writing 16 GiB of random data in 64 MiB blocks, flushed every GiB, took 10.0 s: **1,713 MB/s overall, each GiB 1,111 to 2,361 MB/s,** more than five times the camera's 310 MB/s. That is within the SSD's fast cache; past it, OScope measured 1.10 to 1.17 GB/s on Windows. (Blocks of zeros wrote at 3.9 GB/s: the virtual disk skips them, so they measure nothing.)

### The verdict (Q103)

**USB/IP carries the camera.** Q103's shortfall is mode 0 at 16 bits, or any mode at 8 bits, under 95% of Windows' rate, or mode 0 at 16 bits dropping a frame in 10 minutes. Every mode ran at 107% or 108% of Windows' rate, and mode 0 at 16 bits ran 10 minutes at 104% without a gap, timed on WSL's clock, then 6% to 7% slow: on Windows' clock, Windows' rates within a few per cent. So the plan's path holds: the camera's driver runs in WSL, on Tucsen's Linux SDK, and the Windows bridge (R1) isn't needed.

## Camera SDK: TUCam for Linux

| Item | Value | Source |
|---|---|---|
| The kit | The owner's, outside the repository (ADR-0002): Tucsen's Ubuntu 18.04 kit of 2024-06-28, `libTUCam.so.1.0.0` (the string `2.0.7.0` inside it; Windows' is 2.0.8.0). Its `bin` folder has a sample with its own C library, not used | WSL |
| Its version | **The SDK gives none:** `TUIDI_VERSION_API` and `TUIDI_VERSION_FRMW` read 0 with no text, and `TUIDI_VERSION_FPGA` isn't supported. So Tetera reads it from the library, the first string of four numbers, `2.0.7.0`, for `cargo xtask doctor` | WSL |
| Its texts | **None:** `TUCAM_Dev_GetInfo` gives no text for any id, the camera's model (`TUIDI_CAMERA_MODEL`) included, so the driver names a camera by its USB ids | WSL |
| What it needs | `libudev.so.1` (Ubuntu's); the CameraLink grabber's `libphxapi-x86_64.so`, beside it in the kit, which it has no path to, so it is loaded first, global; and it carries its own libusb, which opens `/dev/bus/usb` itself | WSL |
| Its configuration | **`/etc/tucam/tuusb.conf`,** at that fixed path: without it, the SDK exits the process. The kit's `install.sh`, run with sudo, writes it and copies the library to `/usr/lib` (not the grabber's, and without `ldconfig`) | WSL |
| The cameras it sees | Only those in that file's `<VPD>` list, by vendor and product. **The kit's list lacks the MIChrome 20,** so the SDK found no camera until the owner added `5453  EC0B          MIchrome 20` | WSL |
| Its names | **C++'s, mangled:** `_Z14TUCAM_Api_InitP14_tagTUCAM_INITi`, not `TUCAM_Api_Init`; 312 `TUCAM_` functions. The header isn't in the kit; Windows' declares the same calls, and its structs match | WSL, SDK |
| Its files | `TUCAM_Api_Init`'s configuration folder receives the camera's profile, `MIchrome 20_PIDec0b_KCLH10224240.xml` | WSL |
| Its noise | It probes for a CameraLink grabber on every start, and prints that it fails (`[PhxCoreOpen]…Failed to open channel`); it also prints the USB rate it reads from the camera, 301.2 MB/s | WSL |
| Its wait | **`TUCAM_Buf_WaitForFrame` doesn't keep its timeout:** it holds until a frame comes, however long. Given 5 ms, 20 ms, 100 ms or 2 s, it waited out a frame's whole time, 17 ms in mode 2, 155 ms in mode 0, 3.2 s at a 3 s exposure, and never timed out (P5.03b). So a camera that stops sending holds it for ever, as the probe did when the camera stalled | WSL |
| Its abort | **`TUCAM_Buf_AbortWait` ends a wait in progress at once,** with `TUCAMRET_ABORT`, and the capture runs on: the next wait gave the frame then being exposed. With no wait in progress it does nothing: the next wait still holds for a frame. Tucsen's sample aborts, lets its waiting thread end, then stops and releases. A stop from another thread, aborting first, took 70 ms during a 3 s exposure (P5.03b) | WSL, SDK |
| A capture's start | `TUCAM_Buf_Alloc` and `TUCAM_Cap_Start` take 0.5 to 0.6 s; the first frame comes 0.27 s after in mode 2 at 1 ms, 0.8 to 0.9 s after in mode 0, and an exposure's time more on a long one (P5.03b) | WSL |
| Licence | None in the kit, and none published, so the owner installs it and Tetera loads it at run time (ADR-0002) | OScope |

## What WSL changes

Set up as [`docs/setup/camera.md`](setup/camera.md) has it, in order; [ADR-0045](adr/0045-devices-in-wsl2.md) has why.

- **The camera is Windows' until it is attached.** It is shared once, as administrator (`usbipd bind`, done 2026-12-15, on bus id 1-17), and then attached to WSL whenever WSL runs, by the logon task `Tetera attach camera` ([`packaging/windows`](../packaging/windows/README.md#attaching-the-camera)); while attached, Windows' programs can't see it.
- **usbipd's attach loop runs inside WSL,** as root (`usbip-auto-attach <host> --busid 1-17`), started by `usbipd attach --auto-attach` on Windows; it ends with WSL, and outlives the Windows command that started it. It watches the bus id, not the camera's ids, so it follows the socket.
- **Detached** (`usbipd detach`, which the camera sees as an unplugging), the camera was back in WSL 2.3 to 5.4 s later, five times of five, as a new device at a new address.
- **Unplugged while it streams** (P5.03c, by `usbipd detach`, 2026-12-18): the camera sends nothing and the SDK says nothing; its wait for a frame holds until aborted (12 s in the survey), and every call on its old handle answers as if it were there, even once the camera is back at another address. Its device left `/sys` 0.16 to 0.20 s after the detach, or the last frame, and was back 1.1 to 5.0 s after, at the next address, in six runs. The SDK opens it again only once uninitialised and initialised: opened on the same SDK, `TUCAM_Dev_Open` answers `FAILOPEN_CAMERA`; restarted, the SDK found it at the first try, and Tetera's open, setting it as Tetera does, took 3.1 to 3.3 s after the device was back; its first frame came 0.86 to 0.89 s after the stream started again.
- **Its device** is `/dev/bus/usb/<bus>/<address>`, root's alone unless a rule says otherwise. `packaging/wsl/99-tetera-tucsen.rules` gives it to `plugdev`, read and write, by the camera's ids; the service's user is in `plugdev` by its unit's `SupplementaryGroups`, as `DynamicUser` gives it no groups.
- **`cargo xtask doctor`** reads `/sys/bus/usb/devices` for the camera and its speed, opens its device, finds the SDK and its version, and reads `tuusb.conf`: each line says what to do when it isn't so.
- **No rate is lost** (the table). WSL's kernel has `vhci_hcd` and `usbip` as modules.

## Stage controller: grblHAL

**Not connected yet.** Tetera runs on the virtual stage, which behaves like grblHAL. P5.02 records its board, firmware, axes, limits, status reports and encoders when it is connected: OScope's list of what to read is in its `hardware.md`.

## Lights

**Not chosen** (owner). A light set by hand stands in for the camera that isn't the simulator's (P5.01a); the simulator's lights for the virtual instrument.

## Host

The same PC as OScope's: an Intel Core i9-12900 (16 cores, 24 threads), 64 GB, an NVIDIA RTX A2000 12 GB, Intel USB 3.20 and 3.10 controllers, and one 1 TB NVMe SSD that is also the system disk, on Windows 11. On Windows it sustained 1.10 to 1.17 GB/s of writes past its 55 GB cache (OScope). WSL's disk is a file on that SSD (OScope, WSL).
