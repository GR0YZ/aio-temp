using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace AioTemp
{
    // Public PawnIO device interface (pawnio_um.h), signed IntelMSR module.
    // The only operation requested from the module is ioctl_read_msr.
    sealed class IntelTemperature : ITemperature
    {
        const uint LoadModule = (41394u << 16) | (0x821u << 2);
        const uint Execute = (41394u << 16) | (0x841u << 2);
        const ushort TemperatureTarget = 0x1A2, PackageStatus = 0x1B1, CoreStatus = 0x19C;
        const string Device = @"\\?\GLOBALROOT\Device\PawnIO";

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern SafeFileHandle CreateFile(string path, uint access, uint share, IntPtr security,
            uint creation, uint flags, IntPtr template);
        [DllImport("kernel32.dll", SetLastError = true)]
        static extern bool DeviceIoControl(SafeFileHandle h, uint code, byte[] input, uint inputBytes,
            [Out] byte[] output, uint outputBytes, out uint written, IntPtr overlapped);
        [DllImport("kernel32.dll", SetLastError = true)]
        static extern bool GetLogicalProcessorInformationEx(int relationship, [Out] byte[] buffer, ref uint length);
        [DllImport("kernel32.dll")]
        static extern IntPtr GetCurrentThread();
        [DllImport("kernel32.dll", SetLastError = true)]
        static extern UIntPtr SetThreadAffinityMask(IntPtr thread, UIntPtr mask);

        readonly SafeFileHandle device;
        readonly byte[] request = new byte[40]; // 32-byte name + one 64-bit argument
        readonly byte[] reply = new byte[8];
        readonly int target;
        public string Source { get; private set; }

        static IOException Failure(string name)
        {
            int code = Marshal.GetLastWin32Error();
            return new IOException(name + " (" + code + "): " + new Win32Exception(code).Message);
        }

        static void CheckPackageCount()
        {
            const int package = 3;
            uint size = 0;
            GetLogicalProcessorInformationEx(package, null, ref size);
            if (size < 8) throw Failure("GetLogicalProcessorInformationEx");
            var info = new byte[size];
            if (!GetLogicalProcessorInformationEx(package, info, ref size))
                throw Failure("GetLogicalProcessorInformationEx");
            if (BitConverter.ToUInt32(info, 4) != size)
                throw new NotSupportedException("Нужна система с одним процессором Intel.");
        }

        static byte[] Module()
        {
            using (var stream = typeof(IntelTemperature).Assembly.GetManifestResourceStream("IntelMSR.bin"))
            {
                if (stream == null) throw new FileNotFoundException("IntelMSR.bin");
                using (var reader = new BinaryReader(stream))
                    return reader.ReadBytes(checked((int)stream.Length));
            }
        }

        public IntelTemperature()
        {
            CheckPackageCount();
            device = CreateFile(Device, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
            if (device.IsInvalid)
            {
                var error = Failure("Нет доступа к драйверу PawnIO");
                device.Dispose();
                throw error;
            }
            try
            {
                uint written;
                byte[] blob = Module();
                if (!DeviceIoControl(device, LoadModule, blob, (uint)blob.Length, null, 0, out written, IntPtr.Zero))
                    throw Failure("Загрузка модуля IntelMSR");
                Encoding.ASCII.GetBytes("ioctl_read_msr").CopyTo(request, 0);
                target = DecodeTarget(Read(TemperatureTarget));
            }
            catch { Dispose(); throw; }
        }

        ulong Read(ushort register)
        {
            request[32] = (byte)(register & 255);
            request[33] = (byte)(register >> 8);
            uint count;
            if (!DeviceIoControl(device, Execute, request, 40, reply, 8, out count, IntPtr.Zero))
                throw Failure("MSR 0x" + register.ToString("X"));
            if (count != 8) throw new InvalidDataException("Неполный ответ PawnIO.");
            return BitConverter.ToUInt64(reply, 0);
        }

        internal static int DecodeTarget(ulong raw)
        {
            int value = (int)((raw >> 16) & 0xFF);
            if (value < 50 || value > 125) throw new InvalidDataException("Нет достоверного TjMax.");
            return value;
        }

        static int Temperature(int tjMax, ulong status)
        {
            if ((status & 0x80000000UL) == 0) return -1;
            return tjMax - (int)((status >> 16) & 0x7F);
        }

        internal static int DecodePackage(int tjMax, ulong status)
        {
            int value = Temperature(tjMax, status);
            if (value <= 0) throw new InvalidDataException("Нет достоверного показания CPU Package.");
            return value;
        }

        int ReadCores()
        {
            // X99: at most one Windows processor group. Restore the original
            // thread affinity even after a short reply or a failed read.
            ulong available;
            using (var process = Process.GetCurrentProcess())
                available = unchecked((ulong)process.ProcessorAffinity.ToInt64());
            IntPtr thread = GetCurrentThread();
            UIntPtr original = UIntPtr.Zero;
            int maximum = -1;
            try
            {
                for (int i = 0; i < 64; ++i)
                {
                    ulong bit = 1UL << i;
                    if ((available & bit) == 0) continue;
                    UIntPtr previous = SetThreadAffinityMask(thread, (UIntPtr)bit);
                    if (previous == UIntPtr.Zero) continue;
                    if (original == UIntPtr.Zero) original = previous;
                    maximum = Math.Max(maximum, Temperature(target, Read(CoreStatus)));
                }
            }
            finally
            {
                if (original != UIntPtr.Zero && SetThreadAffinityMask(thread, original) == UIntPtr.Zero)
                    throw Failure("Восстановление привязки потока");
            }
            if (maximum < 1) throw new InvalidDataException("Нет достоверных показаний ядер.");
            return maximum;
        }

        public int Sample()
        {
            if (device.IsClosed) throw new ObjectDisposedException("PawnIO");
            try
            {
                int value = DecodePackage(target, Read(PackageStatus));
                Source = "CPU Package";
                return value;
            }
            catch (Exception ex)
            {
                if (!(ex is InvalidDataException) && !(ex is IOException)) throw;
                try
                {
                    int value = ReadCores();
                    Source = "Максимум по ядрам";
                    return value;
                }
                catch (Exception fallback)
                {
                    throw new IOException(ex.Message + " " + fallback.Message, fallback);
                }
            }
        }

        public void Dispose() { device.Dispose(); }
    }
}
