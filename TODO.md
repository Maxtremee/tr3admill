# TODO

Today the app only runs under WSL, because Bluetooth goes through Windows (`bridge.cs`, run by
Windows PowerShell). Native support needs a second Bluetooth backend per platform, picked when not
running under WSL.

What every backend has to do is small. Everything Windows-specific sits in `connect_services`,
`bridge_args` and `start_bridge` in `treadmill.py`, plus `bridge.cs`. The rest of the app only
depends on the bridge's line protocol, so a helper process that speaks the same lines drops in
without touching the protocol or UI code:

- stdout: `state <text>`, `seen <name> (<signal> dBm, <type>)`, `rx <hex>`
- stdin: `tx <hex>`
- an empty device name means scan only: print what is advertising for a few seconds, then exit
- exit when the link drops or stdin closes; `treadmill.py` starts it again

FitShow serial service and characteristics (service, write, notify): `fff0 fff2 fff1`, or
`ffe0 ffe1 ffe4`.

## 1. macOS (first)

- [ ] Native Bluetooth backend, e.g. a small Python helper using `bleak` (CoreBluetooth underneath).
- [ ] Skip `wslpath` and the PowerShell path when not under WSL.
- [ ] `run.sh` sets WSLg display variables; make sure they do no harm, or skip them.
- [ ] `t3status.py` reads `~/.t3`; check T3 Code keeps its state in the same place on macOS.
- [ ] Update the README's Requirements and Setup once it works.

<!-- macOS notes:
     - CoreBluetooth does not expose Bluetooth addresses, only per-machine UUIDs. Matching by
       advertised name, as bridge.cs does, still works.
     - The terminal (or the packaged app) needs the Bluetooth permission, or scans return nothing.
     - A connected treadmill stops advertising, so it will not show up in a scan.
     - Untested so far: nothing here has been run on a Mac. -->

## 2. Linux (second)

- [ ] Native Bluetooth backend. The macOS helper should work as is if it uses `bleak` (BlueZ over
      D-Bus underneath); otherwise write one.
- [ ] Tell WSL and native Linux apart (for example `/proc/version` mentions Microsoft under WSL) and
      keep the Windows bridge for WSL.
- [ ] Update the README's Requirements and Setup once it works.

<!-- Linux notes:
     - Needs BlueZ running and the user allowed to use it (usually automatic on desktop distros).
     - Under Wayland, QDialog placement and raise_() behave differently from X11; check the
       Settings dialog opens where it can be seen.
     - Untested so far: this machine is WSL, which has no Bluetooth of its own. -->
