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
        t.QSettings.setPath(t.QSettings.Format.NativeFormat, t.QSettings.Scope.UserScope, saved.name)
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
