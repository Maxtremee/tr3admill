"""Tr3admill: treadmill pace follows T3 Code. Launch with ./run.sh

Bluetooth uses CoreBluetooth on macOS and Windows PowerShell under WSL.
FitShow protocol after qdomyos-zwift's fitshowtreadmill.cpp.
"""
import base64
import json
import subprocess
import sys
from pathlib import Path

from PySide6.QtCore import QProcess, QSettings, QTimer
from PySide6.QtWidgets import QApplication

from dashboard import Dashboard, GOLD, MINT, MUTED, SpeedDialog

# Defaults; the Settings dialog overrides them and remembers the choice.
SLOW_KMH = 3.0  # a thread is finished or waiting on you
FAST_KMH = 4.2  # every thread is running
MIN_KMH, MAX_KMH = 1.0, 6.0  # what the treadmill this was built on reports it accepts
# Calibration: some FitShow units take speed in mph whatever the display says.
# If the belt runs ~1.6x too fast, set this to 1 / 1.60934.
SPEED_SCALE = 1.0

HERE = Path(__file__).resolve().parent
POWERSHELL = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe"
# Compiles bridge.cs with the C# compiler built into Windows and runs it.
# Not Add-Type: it tries to load the .winmd references as assemblies and fails.
BRIDGE_PS = r"""
$ProgressPreference = 'SilentlyContinue'
$fw = [Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory(); $md = "$env:windir\System32\WinMetadata\"
$p = New-Object CodeDom.Compiler.CompilerParameters; $p.GenerateInMemory = $true
$p.ReferencedAssemblies.AddRange(@("${fw}System.dll", "${fw}System.Core.dll", "${fw}System.Runtime.dll",
  "${fw}System.Runtime.InteropServices.WindowsRuntime.dll",
  "${md}Windows.Devices.winmd", "${md}Windows.Foundation.winmd", "${md}Windows.Storage.winmd"))
$r = (New-Object Microsoft.CSharp.CSharpCodeProvider).CompileAssemblyFromFile($p, '%s')
if ($r.Errors.Count) { $r.Errors | %% { "state compile error: $_" }; exit 2 }
exit $r.CompiledAssembly.GetType('Bridge').GetMethod('Run').Invoke($null, @('%s'))
"""

STATUS, CONTROL = 0x51, 0x53
START = bytes([CONTROL, 0x01, 0, 0, 0, 0, 0, 0, 0, 0])
STOP = bytes([CONTROL, 0x03])
COUNTDOWN, RUNNING = 2, 3
STATE_NAMES = {0: "idle", 1: "ended", 2: "starting", 3: "running", 4: "stopped", 5: "error",
               6: "safety key removed", 7: "learning", 10: "paused"}


def frame(payload):
    x = 0
    for b in payload:
        x ^= b
    return bytes([2, *payload, x, 3])


def unframe(data):
    """Payload of a valid packet, else None."""
    if len(data) >= 4 and data[0] == 2 and data[-1] == 3 and frame(data[1:-2]) == data:
        return data[1:-2]
    return None


def speed_command(kmh, incline):
    return bytes([CONTROL, 0x02, round(kmh * SPEED_SCALE * 10), incline & 0xFF])


class Window(Dashboard):
    def __init__(self):
        self.store = QSettings("tr3admill", "tr3admill")
        self.device = str(self.store.value("device", ""))  # empty until picked in Settings
        self.seen = set()  # names the bridge heard advertising, offered in Settings
        super().__init__(self.device)
        self.button.clicked.connect(self.clicked)
        self.settings.clicked.connect(self.open_settings)
        # Clamped on load: a hand-edited file must not send the belt an out-of-range speed.
        self.slow, self.fast = sorted(min(max(float(self.store.value(key, default)), MIN_KMH), MAX_KMH)
                                      for key, default in (("slow", SLOW_KMH), ("fast", FAST_KMH)))
        self.dialog = None
        self.scanner = QProcess(self)  # a second bridge that only lists devices, for Settings
        self.scanner.readyReadStandardOutput.connect(self.scan_output)
        self.scanner.finished.connect(lambda: self.dialog and self.dialog.scan_done())
        self.speed = None
        self.state = None  # treadmill status code, None until it answers
        self.incline = 0
        self.target = None  # "slow" | "fast" | None, from T3
        self.queue = []  # [payload, tries]; head is resent until the treadmill echoes it

        self.refresh()
        self.connect_services()

    def connect_services(self):
        self.bridge = QProcess(self)
        if sys.platform != "darwin":
            self.bridge_cs = subprocess.run(["wslpath", "-w", str(HERE / "bridge.cs")],
                                            capture_output=True, text=True, check=True).stdout.strip()
            for process in (self.scanner, self.bridge):
                process.setWorkingDirectory("/mnt/c")
        self.bridge.readyReadStandardOutput.connect(self.bridge_output)
        self.bridge.finished.connect(self.bridge_gone)
        self.poll = QTimer(self, interval=500, timeout=self.tick)
        self.start_bridge()

        self.t3_proc = QProcess(self)
        self.t3_proc.finished.connect(self.t3_done)
        self.t3_timer = QTimer(self, interval=5000, timeout=self.t3_poll)
        self.t3_timer.start()
        self.t3_poll()
        self.refresh()

    # --- Bluetooth -------------------------------------------------------
    def launch_bridge(self, process, name):
        if sys.platform == "darwin":
            process.start(sys.executable, ["-u", str(HERE / "bridge.py"), name])
            return
        # Names come off the air: double the quotes so one cannot end the PowerShell string.
        script = BRIDGE_PS % (self.bridge_cs, name.replace("'", "''"))
        # -MTA: in PowerShell's default single-threaded mode the Bluetooth calls never return.
        encoded = base64.b64encode(script.encode("utf-16-le")).decode()
        process.start(POWERSHELL, ["-NoProfile", "-MTA", "-EncodedCommand", encoded])

    def start_bridge(self):
        if not self.device:
            self.show_status("Choose your treadmill in Settings", GOLD)
            return
        if self.bridge.state() == QProcess.ProcessState.NotRunning:  # else bridge_gone restarts it
            self.launch_bridge(self.bridge, self.device)

    def scan_devices(self):
        self.launch_bridge(self.scanner, "")  # no name: the bridge only lists

    def scan_output(self):
        while self.scanner.canReadLine():
            kind, _, rest = self.scanner.readLine().data().decode(errors="replace").strip().partition(" ")
            if kind == "seen":
                self.saw(rest)
            elif kind == "state" and rest.startswith("error ") and self.dialog:
                self.dialog.scan_error.setText(rest[6:])
                self.dialog.scan_error.show()

    def saw(self, line):  # "<name> (<signal> dBm, <type>)"
        name = line.rpartition(" (")[0]
        self.seen.add(name)
        if self.dialog:
            self.dialog.add_device(name)

    def bridge_output(self):
        while self.bridge.canReadLine():
            kind, _, rest = self.bridge.readLine().data().decode(errors="replace").strip().partition(" ")
            if kind == "rx":
                self.received(bytes.fromhex(rest))
            elif kind == "seen":
                self.saw(rest)
            elif kind == "state":
                message = {
                    "scanning": "Searching for treadmill…",
                    "not found": "Wake the treadmill and close the phone app. Retrying…",
                    "connected": "Connected · Waiting for belt status…",
                    "disconnected": "Disconnected · Reconnecting…",
                }.get(rest, rest.capitalize())
                if rest.startswith("connecting"):
                    message = "Connecting…"
                self.show_status(message)
                if rest == "connected":
                    self.poll.start()

    def bridge_gone(self):
        if self.poll.isActive() or self.state is not None:
            self.show_status("Connection lost · Retrying…", GOLD)
        self.poll.stop()
        self.speed = None
        self.state = None
        self.queue.clear()
        self.refresh()
        QTimer.singleShot(3000, self.start_bridge)

    def tick(self):
        payload = bytes([STATUS])
        if self.queue and self.queue[0][1] >= 3:  # never acknowledged, give up
            self.queue.pop(0)
        if self.queue:
            self.queue[0][1] += 1
            payload = self.queue[0][0]
        self.bridge.write(b"tx " + frame(payload).hex().encode() + b"\n")

    def received(self, data):
        p = unframe(data)
        if not p or len(p) < 2:
            return
        if self.queue and p[:2] == self.queue[0][0][:2]:
            self.queue.pop(0)
        if p[0] != STATUS:
            return
        was, self.state = self.state, p[1]
        self.speed = 0.0 if self.state in (0, 1, 4) else None
        if self.state == RUNNING and len(p) >= 4:
            self.speed = p[2] / 10 / SPEED_SCALE
            self.incline = p[3]
        if self.state in (1, RUNNING, 4, 10) and len(p) >= 10:
            # Session totals, as the treadmill counts them. Kept on screen after the belt stops.
            # Units after sstjohn/milltender: distance in thousandths, calories in tenths.
            km = (p[6] | p[7] << 8) / 1000 / SPEED_SCALE
            self.stats.setText(f"{km:.2f} km  ·  {(p[8] | p[9] << 8) / 10:.1f} kcal")
        if self.state == RUNNING and was != RUNNING:
            # Speed sent during the countdown is acknowledged but ignored, so send it now.
            self.send_speed(self.target or "slow")
        name = STATE_NAMES.get(self.state, f"status {self.state}").capitalize()
        self.show_status("Ready" if self.state == 0 else name,
                         GOLD if self.state in (5, 6) else MINT)
        self.refresh()

    def send_speed(self, target):
        kmh = self.fast if target == "fast" else self.slow
        self.queue.append([speed_command(kmh, self.incline), 0])

    def clicked(self):
        if self.state in (COUNTDOWN, RUNNING):
            self.queue[:] = [[STOP, 0]]  # stop jumps the queue
        else:
            self.queue.append([START, 0])

    # --- Settings --------------------------------------------------------
    def open_settings(self):
        if self.dialog:
            self.dialog.raise_()
            return
        # No switching under a moving belt: it would keep running with nothing able to stop it.
        self.dialog = SpeedDialog(self, self.slow, self.fast, MIN_KMH, MAX_KMH, self.device, self.seen,
                                  self.state not in (COUNTDOWN, RUNNING))
        self.dialog.accepted.connect(lambda: (self.set_speeds(*self.dialog.speeds()),
                                              self.set_device(self.dialog.device())))
        self.dialog.scan.clicked.connect(self.scan_devices)
        self.dialog.finished.connect(self.close_settings)
        self.dialog.show()

    def close_settings(self):
        self.scanner.kill()
        self.dialog.deleteLater()
        self.dialog = None

    def set_speeds(self, slow, fast):
        self.slow, self.fast = slow, fast
        self.store.setValue("slow", slow)
        self.store.setValue("fast", fast)
        if self.target and self.state == RUNNING:
            self.send_speed(self.target)  # apply to the moving belt straight away
        self.refresh()

    def set_device(self, name):
        if name == self.device:
            return
        if self.state in (COUNTDOWN, RUNNING):  # the belt started while the dialog was open
            self.show_status("Stop the belt before switching treadmill", GOLD)
            return
        self.device = name
        self.store.setValue("device", name)
        self.show_device(name)
        self.bridge.kill()  # bridge_gone starts it again, looking for the new name
        self.start_bridge()  # unless it was not running: no treadmill chosen yet, or between retries

    # --- T3 Code ---------------------------------------------------------
    def t3_poll(self):
        if self.t3_proc.state() == QProcess.ProcessState.NotRunning:
            self.t3_proc.start(sys.executable, [str(HERE / "t3status.py")])

    def t3_done(self):
        try:
            r = json.loads(self.t3_proc.readAllStandardOutput().data().decode())
        except ValueError:
            r = {"error": "status helper gave no answer"}
        if "error" in r:
            self.show_threads("Thread status unavailable", [r["error"]])
            return  # keep the last known target
        if r["target"] != self.target:
            self.target = r["target"]
            if self.target and self.state == RUNNING:
                self.send_speed(self.target)
        running = r["running"]
        if self.target == "slow":
            self.show_threads(f"{len(r['attention'])} waiting for you · {running} running",
                              r["attention"])
        elif running:
            self.show_threads("All threads running", [f"{running} active thread" + ("s" if running != 1 else "")])
        else:
            self.show_threads("Nothing needs you", ["No active threads."])
        self.refresh()

    def refresh(self):
        moving = self.state in (COUNTDOWN, RUNNING)
        kmh = self.fast if self.target == "fast" else self.slow
        target = None if moving and not self.target else kmh
        self.dial.display(self.speed, target)
        if target is None:
            self.goal.setText("No target")
        else:
            self.goal.setText(f"{'Target' if moving else 'Start at'} {target:.1f} km/h")
        self.show_action(moving, self.state is not None and self.state not in (5, 6))
        self.button.setAccessibleDescription(self.belt.text() if moving else self.goal.text())


def demo():
    assert frame(b"\x51") == bytes([2, 0x51, 0x51, 3])
    assert frame(STOP) == bytes([2, 0x53, 0x03, 0x50, 3])
    assert unframe(frame(START)) == START
    assert unframe(bytes([2, 0x53, 0x03, 0x51, 3])) is None  # bad checksum
    assert unframe(b"\x02\x03") is None
    assert speed_command(4.2, 0) == bytes([0x53, 0x02, 42, 0])
    assert speed_command(3.0, -1) == bytes([0x53, 0x02, 30, 0xFF])
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        demo()
    else:
        app = QApplication(sys.argv)
        w = Window()
        w.show()
        sys.exit(app.exec())
