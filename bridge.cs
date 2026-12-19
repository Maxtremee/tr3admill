// Bluetooth bridge. WSL has no Bluetooth, so the controller runs this through the
// PowerShell that ships with Windows (compiled on the fly, nothing installed).
// stdout: "state <text>", "seen <name>", "rx <hex>"    stdin: "tx <hex>"
// Exits when the link drops or stdin closes; the controller starts it again.
// With an empty name it only scans: prints what it sees for a few seconds, then exits.
// Kept to C# 5: that is all Windows PowerShell's compiler understands.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using Windows.Devices.Bluetooth;
using Windows.Devices.Bluetooth.Advertisement;
using Windows.Devices.Bluetooth.GenericAttributeProfile;
using Windows.Foundation;
using Windows.Storage.Streams;

public static class Bridge
{
    // FitShow serial service -> write characteristic, notify characteristic
    static readonly int[][] Known = { new[] { 0xfff0, 0xfff2, 0xfff1 }, new[] { 0xffe0, 0xffe1, 0xffe4 } };

    // No AsTask()/AsBuffer(): those need the SDK's Windows.winmd, which a plain Windows lacks.
    static T Wait<T>(IAsyncOperation<T> op, string step)
    {
        for (var waited = 0; op.Status == AsyncStatus.Started; waited += 5)
        {
            if (waited > 20000) { Console.WriteLine("state timed out: " + step); Environment.Exit(1); }
            Thread.Sleep(5);
        }
        if (op.Status != AsyncStatus.Completed) { Console.WriteLine("state failed: " + step + " (" + op.ErrorCode.Message + ")"); Environment.Exit(1); }
        return op.GetResults();
    }
    static Guid Short(int id) { return new Guid(string.Format("0000{0:x4}-0000-1000-8000-00805f9b34fb", id)); }

    public static int Run(string name)
    {
        Console.WriteLine("state scanning");
        ulong address = 0;
        var addressType = BluetoothAddressType.Public;
        var found = new ManualResetEventSlim();
        var seen = new HashSet<string>();
        var watcher = new BluetoothLEAdvertisementWatcher { ScanningMode = BluetoothLEScanningMode.Active };
        watcher.Received += (w, e) =>
        {
            var local = e.Advertisement.LocalName;
            if (string.IsNullOrEmpty(local) || local.Any(char.IsControl)) return;
            lock (seen) { if (seen.Add(local)) Console.WriteLine("seen " + local + " (" + e.RawSignalStrengthInDBm + " dBm, " + e.AdvertisementType + ")"); }
            if (local == name) { address = e.BluetoothAddress; addressType = e.BluetoothAddressType; found.Set(); }
        };
        watcher.Start();
        var ok = found.Wait(name == "" ? 8000 : 20000);
        watcher.Stop();
        if (name == "") return 0;
        if (!ok) { Console.WriteLine("state not found"); return 1; }

        Console.WriteLine("state connecting (" + addressType.ToString().ToLower() + " address)");
        var device = Wait(BluetoothLEDevice.FromBluetoothAddressAsync(address, addressType), "open device");
        var services = Wait(device.GetGattServicesAsync(BluetoothCacheMode.Uncached), "list services");
        if (services.Status != GattCommunicationStatus.Success)
        {
            Console.WriteLine("state " + services.Status.ToString().ToLower());
            return 1;
        }
        foreach (var k in Known)
        {
            var service = services.Services.FirstOrDefault(s => s.Uuid == Short(k[0]));
            if (service == null) continue;
            var chars = Wait(service.GetCharacteristicsAsync(BluetoothCacheMode.Uncached), "list characteristics").Characteristics;
            var write = chars.FirstOrDefault(c => c.Uuid == Short(k[1]));
            var notify = chars.FirstOrDefault(c => c.Uuid == Short(k[2]));
            if (write == null || notify == null) continue;

            notify.ValueChanged += (c, e) =>
            {
                var data = new byte[e.CharacteristicValue.Length];
                DataReader.FromBuffer(e.CharacteristicValue).ReadBytes(data);
                Console.WriteLine("rx " + BitConverter.ToString(data).Replace("-", ""));
            };
            var subscribed = Wait(notify.WriteClientCharacteristicConfigurationDescriptorAsync(
                GattClientCharacteristicConfigurationDescriptorValue.Notify), "subscribe");
            if (subscribed != GattCommunicationStatus.Success)
            {
                Console.WriteLine("state cannot subscribe: " + subscribed);
                return 1;
            }
            device.ConnectionStatusChanged += (d, o) =>
            {
                if (d.ConnectionStatus != BluetoothConnectionStatus.Disconnected) return;
                Console.WriteLine("state disconnected");
                Environment.Exit(1);
            };
            var option = write.CharacteristicProperties.HasFlag(GattCharacteristicProperties.WriteWithoutResponse)
                ? GattWriteOption.WriteWithoutResponse : GattWriteOption.WriteWithResponse;
            Console.WriteLine("state connected");

            string line;
            while ((line = Console.ReadLine()) != null)
            {
                if (!line.StartsWith("tx ")) continue;
                var hex = line.Substring(3).Trim();
                var bytes = Enumerable.Range(0, hex.Length / 2).Select(i => Convert.ToByte(hex.Substring(i * 2, 2), 16)).ToArray();
                var writer = new DataWriter();
                writer.WriteBytes(bytes);
                Wait(write.WriteValueAsync(writer.DetachBuffer(), option), "write");
            }
            GC.KeepAlive(device);
            GC.KeepAlive(notify);
            return 0;
        }
        Console.WriteLine("state no FitShow service, device offers: " + string.Join(" ", services.Services.Select(s => s.Uuid)));
        return 1;
    }
}
