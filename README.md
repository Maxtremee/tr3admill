# Tr3admill

A walking-pad controller that sets the belt speed from your T3 Code threads:
it slows down when a thread is finished or waiting for you, and speeds up when every thread is busy.

![Tr3admill running](screenshot.png)

> **Safety.** This program changes the speed of a moving belt on its own. Keep the safety key
> attached, keep the treadmill's own stop within reach, and use it at your own risk. It comes with
> no warranty of any kind.

## Requirements

- macOS with T3 Code installed, or Windows with WSL2, WSLg and T3 Code installed in WSL
- Bluetooth and a treadmill that speaks the FitShow protocol (names usually start with `FS-`)
- Python 3.10 or newer

On macOS, open T3 Code once so it creates its CLI launcher in `~/.t3/bin`. The app uses Bleak
with CoreBluetooth. On Windows, PowerShell compiles and runs `bridge.cs` on demand.

## Setup

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
./run.sh
```

On macOS, allow Bluetooth access when prompted. If scanning fails, check **System Settings →
Privacy & Security → Bluetooth** for the app you launched the controller from.

On the first run, open **Settings**, press **Scan** with the treadmill awake, and pick it from the
list (or type its name). The choice is remembered. Close the treadmill's phone app first: the
treadmill accepts one connection at a time.

## How it works

Every five seconds the app asks T3 Code for your top-level threads, leaving out settled and snoozed
ones:

| Threads | Belt speed |
| --- | --- |
| Any thread finished, failed or waiting for input | slow (3.0 km/h by default) |
| Otherwise | fast (4.2 km/h by default) |

Both speeds are set in Settings. Start and Stop are always manual: the app only changes the speed of
a belt you have started.

## Limits

- Speeds are limited to 1.0–6.0 km/h, the range of the treadmill this was built on. For another
  model, change `MIN_KMH` and `MAX_KMH` in `treadmill.py`.
- Some FitShow units take speed in mph whatever the display says. If the belt runs about 1.6 times
  too fast, set `SPEED_SCALE` in `treadmill.py` as its comment describes.
- Tested on one treadmill under WSL. The macOS backend still needs a physical treadmill test.

## Tests

```sh
.venv/bin/python -m unittest test_ui test_bridge
.venv/bin/python treadmill.py --test
python3 t3status.py --test
```

None of them touch Bluetooth or T3 Code.

## Credits

The FitShow protocol follows [qdomyos-zwift](https://github.com/cagnulein/qdomyos-zwift)
(`fitshowtreadmill.cpp`), with the session-total units from
[milltender](https://github.com/sstjohn/milltender).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
