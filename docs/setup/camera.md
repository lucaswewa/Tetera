# Setting up the camera

The Tucsen MIChrome 20 in WSL, through usbipd-win and Tucsen's Linux SDK ([ADR-0045](../adr/0045-devices-in-wsl2.md), [`docs/hardware.md`](../hardware.md)). Each step was run on the owner's PC on 2026-12-15 and 2026-12-16; `cargo xtask doctor` checks the result. The steps with `sudo` and as administrator are the owner's.

## On Windows

1. **usbipd-win,** as an administrator ([the toolchain](toolchain.md#on-windows), step 5):

   ```powershell
   winget install --exact dorssel.usbipd-win
   ```

2. **The camera plugged into a USB 3 socket,** and shared, once, as an administrator:

   ```powershell
   usbipd bind --hardware-id 5453:ec0b
   ```

3. **WSL kept running:** `instanceIdleTimeout=-1` in `.wslconfig`, and the `Tetera WSL` task that starts it at logon ([Starting WSL at logon](../../packaging/windows/README.md#starting-wsl-at-logon)).

4. **The task that attaches the camera,** as the Windows user who runs WSL, from the repository's `packaging\windows` folder ([Attaching the camera](../../packaging/windows/README.md#attaching-the-camera)):

   ```powershell
   powershell -ExecutionPolicy Bypass -File register-camera-attach-task.ps1
   ```

## In WSL

5. **Tucsen's Linux kit,** from Tucsen, never in the repository ([ADR-0002](../adr/0002-clean-room-and-dependency-licences.md)), unpacked under `~/sdk/tucam`, so that `~/sdk/tucam/<kit>/sdk` holds `libTUCam.so.1` and `libphxapi-x86_64.so`. Elsewhere, `TETERA_TUCSEN_SDK` names its `sdk` folder.

6. **The kit's installer,** from that `sdk` folder, which writes `/etc/tucam/tuusb.conf` and the libraries' links:

   ```bash
   sudo ./install.sh
   ```

7. **The camera in the SDK's list:** the kit of 2024-06-28 lacks it. In `/etc/tucam/tuusb.conf`'s `<VPD>` list, with sudo, add the line:

   ```text
   5453  EC0B          MIchrome 20
   ```

8. **The camera's device given to `plugdev`,** by the udev rule ([`packaging/wsl`](../../packaging/wsl/README.md)):

   ```bash
   sudo install -m 644 packaging/wsl/99-tetera-tucsen.rules /etc/udev/rules.d/
   ```

   ```bash
   sudo udevadm control --reload
   ```

   ```bash
   sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=5453
   ```

9. **The service,** if it is installed, with its unit from [`packaging/linux`](../../packaging/linux/README.md), whose user is in `plugdev`.

## Checking it

```bash
cargo xtask doctor
```

Its last four lines are the camera's: `camera`, attached and at 5000 Mb/s; `camera device`, open to this user; `tucsen sdk`, its folder and version; `tuusb.conf`, listing the camera. Each says what to do when it isn't so; they fail nothing on a PC that only builds Tetera.

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-tucsen --example probe -- --smoke
```

captures for 5 s and prints the rate ([`crates/tetera-tucsen`](../../crates/tetera-tucsen/README.md)).
