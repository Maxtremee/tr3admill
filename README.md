# Tr3admill

A walking-pad controller that sets the belt speed from your T3 Code threads:
it slows down when a thread is finished or waiting for you, and speeds up when every thread is busy.

Tr3admill uses Rust and [GPUI Kit](https://gpui-kit.com/component/).

> **Safety.** This program changes the speed of a moving belt on its own. Keep the safety key
> attached, keep the treadmill's own stop within reach, and use it at your own risk. It comes with
> no warranty of any kind.

## Requirements

- macOS with T3 Code installed, or Windows with WSL2, WSLg and T3 Code installed in WSL
- Bluetooth and a treadmill that speaks the FitShow protocol (names usually start with `FS-`)

Building from source also requires

- Stable Rust and Cargo (install with [rustup](https://rustup.rs/))
- macOS Command Line Tools, or a WSL2 Linux build environment with X11, Vulkan and font support

Open T3 Code once so it creates its CLI launcher in `~/.t3/bin`. On macOS, the Rust helper
uses CoreBluetooth. Under WSL, Windows PowerShell compiles and runs `bridge.cs` on demand.

## Setup

### Download a release

Publishing a [GitHub release](https://github.com/Maxtremee/tr3admill/releases) starts
the builds. The archives appear under **Assets** as each build finishes.

- **macOS** — Download the ARM64 zip for Apple Silicon or x86_64 for Intel.
  Extract and open `Tr3admill.app`. The app is ad-hoc signed and unnotarized,
  so macOS may block it on first launch.
- **WSL2** — Extract the x86_64 tarball inside WSL (built on Ubuntu 24.04).
  Run `cd tr3admill`, then `./tr3admill --demo` or `./tr3admill` for live control.
  Keep `bridge.cs` in that working directory.

### Build from source

Run from the checkout. The first build downloads and compiles dependencies.

```sh
./run.sh --demo  # simulated belt and threads, no Bluetooth or saved preferences
./run.sh         # live controller
```

On macOS the launcher builds an ad-hoc signed app in `target/`. Under WSL run the launcher
from the Linux shell with Windows interoperability enabled. WSLg needs working graphics
acceleration or a compatible Vulkan software renderer.

### First launch

On first live launch, the controller imports the Qt device, slow and fast preferences from
`~/Library/Preferences/com.tr3admill.tr3admill.plist` on macOS or
`~/.config/tr3admill/tr3admill.conf` under WSL. It leaves them intact. Subsequent launches
use `~/.config/tr3admill/settings.toml`. A configured absolute `XDG_CONFIG_HOME` replaces
`~/.config`. Changes in the Rust and Python apps are independent.

The previous controller is available via `./run-python.sh` with its existing Python virtual
environment until hardware validation is complete. Never run both controllers at once.

On macOS, allow Bluetooth access when prompted. If scanning fails, check **System Settings →
Privacy & Security → Bluetooth** for the app you launched the controller from.

On the first run, open **Settings**, press **Scan** with the treadmill awake, and pick it from the
list. The choice is remembered. Close the treadmill's phone app first: the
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

- Speeds are limited to 1.0–6.0 km/h. The calibration constant `SCALE` in
  `src/fitshow.rs` defaults to 1.0 for devices using km/h.
- The Rust migration still needs a WSLg runtime check and supervised physical belt tests
  on both platforms. Keep the hardware stop available. Closing the app does not stop the belt.

## Tests

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The default tests use fixtures without Bluetooth or T3 Code. Before removing the Python fallback,
verify both platforms with the demo, then check device discovery, connection loss, countdown,
manual Stop, speed changes, session totals and reconnect with a supervised treadmill.

## Credits

The FitShow protocol follows [qdomyos-zwift](https://github.com/cagnulein/qdomyos-zwift)
(`fitshowtreadmill.cpp`), with the session-total units from
[milltender](https://github.com/sstjohn/milltender).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
