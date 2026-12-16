# ADR-0045: Devices in WSL2

- Status: Accepted
- Date: 2026-12-16
- Phase: P5.01c

## Context

- **USB devices reach WSL2 only through usbipd-win** (ADR-0018, part 6): a Windows service that shares a device over USB/IP, and attaches it to WSL's virtual host controller (`vhci_hcd`). While WSL has it, Windows' programs can't see it.
- **The camera runs in WSL at Windows' rate** (P5.01b, [`hardware.md`](../hardware.md#the-verdict-q103)): every mode at 107% or 108% of OScope's Windows rates in the spike's session, 100% after the camera had been detached and attached again (P5.01c), and mode 0 at 16 bits for 10 minutes without a gap. So the Windows camera bridge, the owner's fallback (plan R1), isn't built.
- **By hand, it lasts until WSL stops.** P5.01b shared the camera once as administrator (`usbipd bind`) and attached it after each start of WSL (`usbipd attach --wsl`); WSL's restart, Windows', or the camera unplugged, each left it on Windows.
- **usbipd's `--auto-attach` runs its loop inside WSL,** as root (`usbip-auto-attach <host> --busid <id>`), and ends when WSL stops; it watches a bus id, a socket, and attaches again whatever is shared there. Its Windows command waits on it, but ending that command doesn't end the loop. It attaches only to a running WSL.
- **The device's node is new at each attach,** `/dev/bus/usb/<bus>/<address>`, root's to write (0664) unless a udev rule says otherwise; Tucsen's SDK opens it through its own libusb.
- **The service runs as a `DynamicUser`** (ADR-0018), which has no groups of its own.

## Decision

1. **Shared once, attached by a logon task.** The camera is shared once, as administrator, by its ids (`usbipd bind --hardware-id 5453:ec0b`). A Windows task, `Tetera attach camera`, registered by the owner with `packaging/windows/register-camera-attach-task.ps1`, runs at logon as the user who runs WSL. It waits until the distribution runs, without starting it, then runs `usbipd attach --wsl <distribution> --hardware-id 5453:ec0b --auto-attach`; when that ends, as it does when WSL stops, it waits again. Its script runs from a copy in `%LOCALAPPDATA%\Tetera`, as the repository is inside WSL.
2. **When the camera goes and comes back,** usbipd's loop in WSL attaches it again, at a new address, within seconds: 2.3 to 5.4 s after a detach, five times of five. Plugged into another socket, it has another bus id and isn't attached; the README says to plug it back, or to share it there and restart the task. What the service does while the camera is gone is the driver's (P5.03).
3. **A udev rule gives the device to `plugdev`** by the camera's ids, read and write (`packaging/wsl/99-tetera-tucsen.rules`, installed by the owner). The service's unit puts its user in `plugdev` (`SupplementaryGroups=plugdev`); developers are in it already as Ubuntu's first user. Nothing opens the camera as root.
4. **The SDK is found** where `TETERA_TUCSEN_SDK` says, or else as the last kit by name under `~/sdk/tucam` whose `sdk` folder holds both its libraries. Its version is read from its library, as the SDK reports none.
5. **`cargo xtask doctor` checks it all,** each line with what to do: the camera in `/sys/bus/usb/devices` by its ids, and at USB 3's speed; its device open to this user; the SDK and its version; `/etc/tucam/tuusb.conf` listing the camera. They are needed on the instrument only, so they fail nothing on a PC that only builds Tetera.

## Consequences

- **Gains:** the camera is in WSL whenever WSL runs, after a restart of WSL or Windows and after it is unplugged, without a hand on it, and the service opens it as itself. The doctor says what is missing, in order.
- **Costs:** two Windows steps for the owner, as administrator once and as the user once, beside the two `sudo` steps in WSL. While WSL runs, Windows' programs (OScope among them) can't use the camera, and a detach alone doesn't lend it back, as the loop attaches it again: the task is stopped, the loop ended in WSL with `sudo`, then the camera detached; starting the task takes it again. A PowerShell window flickers at logon.
- **To watch:** the loop follows a socket, not the camera. usbipd-win's changes to its attach loop (5.3.0 here). The camera's rate after a re-attach (P5.03). Starting at boot without a logon (Q12) is P5.07's, and moves the task to a boot trigger with the distribution started by it.

## Alternatives considered

- **The Windows camera bridge** (R1): a Windows process with Tucsen's Windows SDK sending frames into WSL. Not needed: P5.01b measured WSL at Windows' rate, and the bridge would add a process, a transport and a second SDK.
- **The task attaching by bus id with `--unplugged`,** which waits for an unplugged camera: it ties the task to one socket from the start. By ids, the camera is found in whichever shared socket it is in at logon; the loop then follows that socket either way.
- **The task starting WSL** before attaching: it would undo a `wsl --shutdown` that someone meant. Starting WSL is the `Tetera WSL` task's, and the attach waits for it.
- **The task running as `SYSTEM`,** without a logon: usbipd attaches to the WSL of the user who runs it, which `SYSTEM` doesn't have.
- **A udev rule by the vendor alone,** as P5.01b's hand-written one: it gives `plugdev` every Tucsen device, where Tetera needs one.
- **`MODE="0666"`,** the device open to everyone: any process in WSL could take the camera from the service.
- **The service as root,** or a fixed user: `DynamicUser` keeps its files its own (ADR-0018), and a group is enough.
