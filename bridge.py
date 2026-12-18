"""macOS FitShow bridge. Same stdin/stdout protocol as bridge.cs."""
import asyncio
import sys

from bleak import BleakClient, BleakScanner

SERVICES = (("fff0", "fff2", "fff1"), ("ffe0", "ffe1", "ffe4"))


async def scan(name):
    seen = set()
    found = asyncio.get_running_loop().create_future()

    def advertised(device, data):
        local = data.local_name
        if not local or not local.isprintable():
            return  # never let a broadcast name inject a protocol line
        if local not in seen:
            seen.add(local)
            print(f"seen {local} ({data.rssi} dBm, BLE)")
        if local == name and not found.done():
            found.set_result(device)

    print("state scanning")
    async with BleakScanner(advertised):
        try:
            return await asyncio.wait_for(found, 20 if name else 8)
        except asyncio.TimeoutError:
            if name:
                print("state not found")


def characteristics(services):
    for service_id, write_id, notify_id in SERVICES:
        service = services.get_service(service_id)
        if service:
            write = service.get_characteristic(write_id)
            notify = service.get_characteristic(notify_id)
            if write and notify:
                return write, notify
    raise RuntimeError("No FitShow service")


async def relay(client, reader):
    write, notify = characteristics(client.services)
    response = "write-without-response" not in write.properties
    await client.start_notify(notify, lambda _, data: print("rx", data.hex()))
    print("state connected")
    async for line in reader:
        if line.startswith(b"tx "):
            data = bytes.fromhex(line[3:].decode("ascii"))
            await asyncio.wait_for(client.write_gatt_char(write, data, response=response), 20)


async def main(name):
    # CoreBluetooth can wait indefinitely for the first permission prompt.
    try:
        device = await asyncio.wait_for(scan(name), 45)
    except asyncio.TimeoutError:
        raise RuntimeError("Scan timed out. Check Bluetooth permissions in System Settings.") from None
    if device is None:
        return
    print("state connecting")
    reader = asyncio.StreamReader()
    transport, _ = await asyncio.get_running_loop().connect_read_pipe(
        lambda: asyncio.StreamReaderProtocol(reader), sys.stdin)
    try:
        # A dropped link must also wake an idle stdin reader.
        async with BleakClient(device, disconnected_callback=lambda _: reader.feed_eof(),
                               timeout=20) as client:
            await relay(client, reader)
        print("state disconnected")
    finally:
        transport.close()


if __name__ == "__main__":
    try:
        asyncio.run(main(sys.argv[1]))
    except Exception as error:
        print("state error", " ".join(str(error).splitlines()) or type(error).__name__)
        sys.exit(1)
