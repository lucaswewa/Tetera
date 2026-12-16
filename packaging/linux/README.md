# Tetera as a systemd service in WSL

[`tetera.service`](tetera.service) runs Tetera's server under systemd in Ubuntu 24.04 in WSL2 ([ADR-0018](../../docs/adr/0018-the-service-in-wsl2-systemd-start-up-networking-and-devices.md)). It is the development install; P5.07 packages it as a `.deb`.

- **It runs** `/usr/local/bin/tetera-server` as a user of its own (`DynamicUser`), with its data in `/var/lib/tetera` and its configuration in `/etc/tetera/`.
- **That user is in `plugdev`** (`SupplementaryGroups`), so it opens the camera, whose device [the rule in `packaging/wsl`](../wsl/README.md) gives to that group ([ADR-0045](../../docs/adr/0045-devices-in-wsl2.md)).
- **It restarts on failure:** killed, crashed, or stopped on an error, it is started again 2 s later. A clean stop shuts it down gracefully, and it stays down.
- **A stop's SIGTERM goes to the server alone** (`KillMode=mixed`), which stops gracefully; what is left is killed after it. So the `systemctl` the `power` Thing runs to restart the service finishes, rather than being killed by the stop it asked for ([ADR-0024](../../docs/adr/0024-power-actions-under-wsl2.md)).
- **Its logs go to journald** (`journalctl -u tetera`), which the server detects.
- **Python extensions need uv where the service's user can run it:** in `/usr/local/bin`, not in your home folder. uv keeps its downloads in `/var/cache/tetera/uv`, and the Pythons that it downloads in `/var/lib/tetera/python`.
- **It needs systemd in WSL:** `/etc/wsl.conf` has `[boot] systemd=true`, as [the toolchain's setup](../../docs/setup/toolchain.md) makes it.

## Installing it for development

The owner runs these, as they need `sudo`. From the repository's root in WSL:

```bash
cargo build --release -p tetera-server
sudo install -m 755 target/release/tetera-server /usr/local/bin/tetera-server
sudo install -d /etc/tetera
sudo install -m 644 configs/tetera.toml configs/objectives.toml /etc/tetera/
sudo install -m 644 packaging/linux/tetera.service /etc/systemd/system/tetera.service
sudo systemctl daemon-reload
sudo systemctl enable --now tetera
```

Then:

```bash
systemctl status tetera
curl http://127.0.0.1:8310/system/version
journalctl -u tetera -f
```

For Python extensions, also copy uv to where the service can run it:

```bash
sudo install -m 755 ~/.local/bin/uv /usr/local/bin/uv
```

**To update it,** build and `install` the binary again, then `sudo systemctl restart tetera`. When the unit file changes, as P1.20c's `KillMode` and P2.08b's folders for uv did, install it again and `sudo systemctl daemon-reload` first.

## Letting the service restart itself

The `power` Thing's `restart_service` runs `systemctl restart --no-block tetera.service` as the service's own user, `tetera`. [`50-tetera-power.rules`](50-tetera-power.rules) lets polkit allow that, and nothing else: that unit, that verb, that user. The owner installs it:

```bash
sudo install -m 644 packaging/linux/50-tetera-power.rules /etc/polkit-1/rules.d/50-tetera-power.rules
```

polkit reads it at once. To try it, without restarting anything else, confirm a restart through the API:

```bash
curl -s -X POST -H 'Content-Type: application/json' -d '{"action": "restart_service"}' http://127.0.0.1:8310/power/request
# then, within 30 s, with the token it answered with:
curl -s -X POST -H 'Content-Type: application/json' -d '{"token": "<token>"}' http://127.0.0.1:8310/power/confirm
journalctl -u tetera -n 20
```

The journal shows `power: running`, then the service stopping and starting again, with a new PID. Without the rule, the confirmation fails with `systemctl`'s "Interactive authentication required". `sudo rm /etc/polkit-1/rules.d/50-tetera-power.rules` removes it.

**To see it restart,** kill it: `sudo systemctl kill -s KILL tetera`. `systemctl status tetera` shows it running again a few seconds later, with a new PID.

**To remove it:** `sudo systemctl disable --now tetera`, then delete the files installed above. `/var/lib/tetera` holds its data, and `/var/cache/tetera` uv's downloads.

## As a user unit, without `sudo`

For trying the unit without installing anything, the same unit runs as a user service, from the repository's build:

```bash
mkdir -p ~/.config/systemd/user
sed -e "s|/usr/local/bin/tetera-server|$PWD/target/release/tetera-server|" \
    -e "s|/etc/tetera/tetera.toml|$PWD/configs/tetera.toml|" \
    -e "s|/var/lib/tetera|%S/tetera|g" \
    -e "/^DynamicUser=/d" \
    -e "s|multi-user.target|default.target|" \
    packaging/linux/tetera.service > ~/.config/systemd/user/tetera.service
systemctl --user daemon-reload
systemctl --user start tetera
```

`%S` is `~/.local/state` for a user unit. `systemctl --user kill -s KILL tetera` shows the restart; `systemctl --user stop tetera` stops it.

A user unit restarts itself without polkit, as the user's own manager runs it. Its configuration needs `[power] user_unit = true`, so the `power` Thing runs `systemctl --user`.
