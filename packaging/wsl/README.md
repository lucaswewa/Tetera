# The camera's device in WSL

Once usbipd has attached the camera to WSL ([`packaging/windows`](../windows/README.md#attaching-the-camera)), Linux makes its device, `/dev/bus/usb/<bus>/<address>`, root's alone. [`99-tetera-tucsen.rules`](99-tetera-tucsen.rules) gives it to the group `plugdev`, read and write, by the camera's ids, `5453:ec0b`, so Tetera's service and its developers open it without root ([ADR-0045](../../docs/adr/0045-devices-in-wsl2.md)).

- **The service's user** is in `plugdev` by its unit's `SupplementaryGroups` ([`packaging/linux`](../linux/README.md)).
- **A developer** is in `plugdev` already as Ubuntu's first user; `groups` says.
- **The device is new each time** the camera is attached, at a new address, and the rule applies to each.

## Installing it

The owner runs these, as they need `sudo`. From the repository's root in WSL:

```bash
sudo install -m 644 packaging/wsl/99-tetera-tucsen.rules /etc/udev/rules.d/
```

```bash
sudo udevadm control --reload
```

```bash
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=5453
```

It replaces the rule written by hand in P5.01b, `/etc/udev/rules.d/99-tucsen.rules`, which gave `plugdev` every Tucsen device; with this one installed, that one may go (`sudo rm /etc/udev/rules.d/99-tucsen.rules`). Another Tucsen camera needs a line of its own, with its product id.

## Checking it

```bash
cargo xtask doctor
```

`camera device` says whether the device opens for this user, and what to do if not. For the service's user:

```bash
sudo systemd-run --wait --pipe -p DynamicUser=yes -p SupplementaryGroups=plugdev sh -c 'test -r /dev/bus/usb/002/002 && test -w /dev/bus/usb/002/002 && echo "opens"'
```

with the bus and address that the doctor names.
