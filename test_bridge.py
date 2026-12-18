"""Exercise the macOS bridge without a Bluetooth adapter."""
import asyncio
import io
import sys
import unittest
from contextlib import redirect_stdout
from unittest.mock import AsyncMock, Mock, patch

if sys.platform == "darwin":
    import bridge


@unittest.skipUnless(sys.platform == "darwin", "Bleak is installed on macOS")
class BridgeTests(unittest.IsolatedAsyncioTestCase):
    async def test_scan_matches_exact_advertisement(self):
        def advertise(callback):
            for name in (None, "FS-X2", "FS-X2", "X\nstate connected", "FS-X"):
                callback(name, Mock(local_name=name, rssi=-50))
            return AsyncMock()

        with patch.object(bridge, "BleakScanner", advertise), redirect_stdout(io.StringIO()) as out:
            self.assertEqual(await bridge.scan("FS-X"), "FS-X")
        self.assertEqual(out.getvalue().splitlines(), [
            "state scanning", "seen FS-X2 (-50 dBm, BLE)", "seen FS-X (-50 dBm, BLE)"])

    async def test_relay(self):
        for service, tx, rx, response in (("fff0", "fff2", "fff1", False),
                                          ("ffe0", "ffe1", "ffe4", True)):
            write = Mock(properties=["write" if response else "write-without-response"])
            serial = Mock()
            serial.get_characteristic.side_effect = {tx: write, rx: rx}.get
            client = Mock(start_notify=AsyncMock(), write_gatt_char=AsyncMock())
            client.services.get_service.side_effect = {service: serial}.get
            reader = asyncio.StreamReader()
            reader.feed_data(b"tx 02515103\n")
            reader.feed_eof()
            with redirect_stdout(io.StringIO()) as out:
                await bridge.relay(client, reader)
                characteristic, callback = client.start_notify.await_args.args
                self.assertEqual(characteristic, rx)
                callback(None, b"\x02\xff")
            self.assertEqual(out.getvalue(), "state connected\nrx 02ff\n")
            client.write_gatt_char.assert_awaited_once_with(write, b"\x02QQ\x03", response=response)
