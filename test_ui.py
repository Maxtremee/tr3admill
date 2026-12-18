"""Run with .venv/bin/python -m unittest test_ui. No Bluetooth or T3 access."""
import json
import os
import tempfile
import unittest
from unittest.mock import Mock, patch

os.environ["QT_QPA_PLATFORM"] = "offscreen"
import treadmill as t


class DashboardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = t.QApplication.instance() or t.QApplication([])

    def setUp(self):
        saved = tempfile.TemporaryDirectory()  # keep the real saved speeds out of the tests
        self.addCleanup(saved.cleanup)
        settings = t.QSettings(os.path.join(saved.name, "test.ini"), t.QSettings.Format.IniFormat)
        store = patch.object(t, "QSettings", return_value=settings)
        store.start()
        self.addCleanup(store.stop)
        with patch.object(t.Window, "connect_services"):
            self.window = t.Window()
        self.window.show()
        self.addCleanup(self.window.close)

    def status(self, *data):
        self.window.received(t.frame(bytes([t.STATUS, *data])))

    def threads(self, **result):
        self.window.t3_proc = Mock()
        self.window.t3_proc.readAllStandardOutput().data.return_value = json.dumps(result).encode()
        self.window.t3_done()

    def test_controls(self):
        w = self.window
        self.assertFalse(w.button.isEnabled())
        self.threads(target="slow", attention=["Review changes"], running=1)
        self.status(0)
        w.button.click()
        self.assertEqual(w.queue, [[t.START, 0]])
        w.received(t.frame(t.START))
        self.status(t.COUNTDOWN)
        self.assertEqual(w.button.text(), "Stop")
        self.status(t.RUNNING, 30, 0)
        self.assertEqual(w.stats.text(), "")  # short packet carries no totals
        self.status(t.RUNNING, 30, 0, 0, 0, 0xE2, 0x04, 0x2C, 0x01, 0, 0, 0)
        self.assertEqual(w.stats.text(), "1.25 km  ·  30.0 kcal")
        self.threads(target="fast", attention=[], running=2)
        self.assertEqual((w.dial.speed, w.dial.target), (3.0, 4.2))
        self.assertEqual(w.queue[-1][0], t.speed_command(4.2, 0))
        w.button.click()
        self.assertEqual(w.queue, [[t.STOP, 0]])
        for state in (5, 6):
            self.status(state)
            self.assertFalse(w.button.isEnabled())

    def test_thread_list_is_bounded(self):
        w = self.window
        self.status(t.RUNNING, 30, 0)
        self.app.processEvents()
        before = w.button.geometry()
        self.threads(target="slow", attention=["Long title " * 50] * 20, running=1)
        self.app.processEvents()
        self.assertEqual(w.button.geometry(), before)
        self.assertGreater(w.details.verticalScrollBar().maximum(), 0)
        self.assertFalse(w.grab().isNull())
        self.threads(error="Unavailable")
        self.assertEqual(w.dial.target, 3.0)
        self.threads(target="fast", attention=[], running=0)  # nothing at all still means fast
        self.assertEqual(w.dial.target, 4.2)
        self.assertEqual(w.t3.text(), "Nothing needs you")

    def test_settings(self):
        w = self.window
        self.assertEqual((w.slow, w.fast), (3.0, 4.2))
        self.threads(target="fast", attention=[], running=1)
        self.status(t.RUNNING, 42, 0)
        w.queue.clear()
        w.settings.click()
        dialog = w.dialog
        dialog.slow.setValue(9)  # cannot pass the fast speed
        self.assertEqual(dialog.slow.value(), 4.2)
        dialog.fast.setValue(9)  # cannot pass what the treadmill accepts
        self.assertEqual(dialog.fast.value(), 6.0)
        dialog.slow.setValue(2.5)
        dialog.fast.setValue(5.0)
        dialog.accept()
        self.assertEqual(w.queue, [[t.speed_command(5.0, 0), 0]])  # moving belt gets the new speed
        self.assertEqual(w.dial.target, 5.0)
        self.assertIsNone(w.dialog)
        with patch.object(t.Window, "connect_services"):
            again = t.Window()
        self.assertEqual((again.slow, again.fast), (2.5, 5.0))  # remembered

        w.settings.click()
        w.dialog.slow.setValue(1.0)
        w.dialog.reject()
        self.assertEqual(w.slow, 2.5)  # cancel changes nothing

    def test_device(self):
        w = self.window
        self.assertEqual(w.device, "")  # nothing chosen on a first run
        w.bridge = Mock()
        w.bridge.state.return_value = t.QProcess.ProcessState.NotRunning
        w.start_bridge()
        w.bridge.start.assert_not_called()  # so nothing to connect to
        self.assertEqual(w.belt.text(), "Choose your treadmill in Settings")
        w.settings.click()
        w.dialog.name.setEditText("FS-TYPED")
        w.saw("FS-OTHER (-60 dBm, ConnectableUndirected)")  # first name into an empty list
        self.assertEqual(w.dialog.name.currentText(), "FS-TYPED")  # does not replace what was typed
        w.dialog.reject()
        w.settings.click()
        names = [w.dialog.name.itemText(i) for i in range(w.dialog.name.count())]
        self.assertEqual(names, ["FS-OTHER"])
        w.scanner, w.bridge_cs = Mock(), "bridge.cs"
        w.scanner.canReadLine.side_effect = [True, True, False]
        w.scanner.readLine().data.return_value = b"seen FS-THIRD (-70 dBm, ScanResponse)\n"
        w.dialog.scan.click()
        w.scanner.start.assert_called_once()
        self.assertEqual((w.dialog.scan.isEnabled(), w.dialog.scan.text()), (False, "Scanning…"))
        w.scan_output()  # found names join the open list, once each
        self.assertEqual(w.dialog.name.itemText(1), "FS-THIRD")
        self.assertEqual(w.dialog.name.count(), 2)
        self.assertEqual(w.dialog.name.currentText(), "")  # the choice is left alone
        w.dialog.scan_done()
        self.assertTrue(w.dialog.scan.isEnabled())
        w.dialog.name.setCurrentText("FS-OTHER")
        w.dialog.accept()
        self.assertEqual(w.device, "FS-OTHER")
        self.assertEqual(w.device_label.text(), "FS-OTHER")
        w.bridge.kill.assert_called_once()  # reconnects under the new name
        w.bridge.start.assert_called_once()
        with patch.object(t.Window, "connect_services"):
            self.assertEqual(t.Window().device, "FS-OTHER")  # remembered

        self.status(t.RUNNING, 30, 0)
        w.settings.click()
        self.assertFalse(w.dialog.name.isEnabled())  # not under a moving belt
        w.dialog.reject()
        w.set_device("FS-THIRD")  # nor if it started while the dialog was open
        self.assertEqual(w.device, "FS-OTHER")
        w.bridge_cs = "bridge.cs"
        w.device = "a'); calc; ('b"
        with patch.object(t.sys, "platform", "darwin"):
            w.start_bridge()
            w.bridge.start.assert_called_with(t.sys.executable, ["-u", str(t.HERE / "bridge.py"), w.device])
        with patch.object(t.sys, "platform", "linux"):
            w.start_bridge()
        script = t.base64.b64decode(w.bridge.start.call_args[0][1][-1]).decode("utf-16-le")
        self.assertIn("@('a''); calc; (''b')", script)  # quotes in a name stay inside the string
