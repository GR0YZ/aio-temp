using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;
using Newtonsoft.Json.Linq;

[assembly: AssemblyTitle("AIO-Temp")]
[assembly: AssemblyDescription("Экран водяного охлаждения (HID VID_5131 / PID_2007) + температура CPU в трее")]
[assembly: AssemblyProduct("AIO-Temp")]
[assembly: AssemblyCopyright("MIT License")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]

namespace AioTemp
{
    static class Program
    {
        public static string AppDir;
        public static string BinPath;
        public static string LogPath;

        [STAThread]
        static void Main()
        {
            AppDir = Path.GetDirectoryName(Application.ExecutablePath);
            BinPath = Path.Combine(Path.GetTempPath(), "AIO-Temp.bin");
            LogPath = Path.Combine(AppDir, "aio-temp.log");

            bool created;
            using (var mutex = new Mutex(true, "AIO-Temp-SingleInstance", out created))
            {
                if (!created)
                {
                    return;
                }
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                Application.Run(new TrayApp());
            }
        }

        public static void Log(string msg)
        {
            try
            {
                var fi = new FileInfo(LogPath);
                if (fi.Exists && fi.Length > 1024 * 1024)
                {
                    try { fi.Delete(); } catch { }
                }
                File.AppendAllText(LogPath, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss ") + msg + Environment.NewLine, Encoding.UTF8);
            }
            catch { }
        }
    }

    static class Hid
    {
        [StructLayout(LayoutKind.Sequential)]
        public struct SP_DEVICE_INTERFACE_DATA
        {
            public int cbSize;
            public Guid InterfaceClassGuid;
            public int Flags;
            public IntPtr Reserved;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct HIDD_ATTRIBUTES
        {
            public int Size;
            public ushort VendorID;
            public ushort ProductID;
            public ushort VersionNumber;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct HIDP_CAPS
        {
            public ushort Usage;
            public ushort UsagePage;
            public ushort InputReportByteLength;
            public ushort OutputReportByteLength;
            public ushort FeatureReportByteLength;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)]
            public ushort[] Reserved;
            public ushort NumberLinkCollectionNodes;
            public ushort NumberInputButtonCaps;
            public ushort NumberInputValueCaps;
            public ushort NumberInputDataIndices;
            public ushort NumberOutputButtonCaps;
            public ushort NumberOutputValueCaps;
            public ushort NumberOutputDataIndices;
            public ushort NumberFeatureButtonCaps;
            public ushort NumberFeatureValueCaps;
            public ushort NumberFeatureDataIndices;
        }

        [DllImport("hid.dll")]
        public static extern void HidD_GetHidGuid(out Guid guid);
        [DllImport("hid.dll")]
        public static extern bool HidD_GetAttributes(IntPtr h, ref HIDD_ATTRIBUTES attr);
        [DllImport("hid.dll")]
        public static extern bool HidD_GetPreparsedData(IntPtr h, out IntPtr pp);
        [DllImport("hid.dll")]
        public static extern bool HidD_FreePreparsedData(IntPtr pp);
        [DllImport("hid.dll")]
        public static extern int HidP_GetCaps(IntPtr pp, ref HIDP_CAPS caps);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode)]
        public static extern IntPtr SetupDiGetClassDevs(ref Guid guid, IntPtr enumerator, IntPtr hwnd, int flags);
        [DllImport("setupapi.dll")]
        public static extern bool SetupDiEnumDeviceInterfaces(IntPtr set, IntPtr devInfo, ref Guid guid, int index, ref SP_DEVICE_INTERFACE_DATA data);
        [DllImport("setupapi.dll", CharSet = CharSet.Unicode)]
        public static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr set, ref SP_DEVICE_INTERFACE_DATA data, IntPtr detail, int detailSize, out int required, IntPtr devInfo);
        [DllImport("setupapi.dll")]
        public static extern bool SetupDiDestroyDeviceInfoList(IntPtr set);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        public static extern IntPtr CreateFile(string name, uint access, uint share, IntPtr sec, uint disposition, uint flags, IntPtr template);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern bool WriteFile(IntPtr h, byte[] buf, uint len, out uint written, IntPtr overlapped);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern bool CloseHandle(IntPtr h);

        public static readonly IntPtr Invalid = new IntPtr(-1);

        public static bool Find(out string path, out int outLen)
        {
            path = null;
            outLen = 65;
            Guid guid = Guid.Empty;
            HidD_GetHidGuid(out guid);
            IntPtr set = SetupDiGetClassDevs(ref guid, IntPtr.Zero, IntPtr.Zero, 0x12);
            if (set == Invalid) return false;
            try
            {
                var iface = new SP_DEVICE_INTERFACE_DATA();
                iface.cbSize = Marshal.SizeOf(iface);
                for (int i = 0; ; i++)
                {
                    if (!SetupDiEnumDeviceInterfaces(set, IntPtr.Zero, ref guid, i, ref iface)) break;
                    int need = 0;
                    SetupDiGetDeviceInterfaceDetail(set, ref iface, IntPtr.Zero, 0, out need, IntPtr.Zero);
                    IntPtr buf = Marshal.AllocHGlobal(need);
                    try
                    {
                        Marshal.WriteInt32(buf, IntPtr.Size == 8 ? 8 : 6);
                        if (SetupDiGetDeviceInterfaceDetail(set, ref iface, buf, need, out need, IntPtr.Zero))
                        {
                            string p = Marshal.PtrToStringUni(new IntPtr(buf.ToInt64() + 4));
                            IntPtr h = CreateFile(p, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
                            if (h != Invalid)
                            {
                                try
                                {
                                    var attr = new HIDD_ATTRIBUTES();
                                    attr.Size = Marshal.SizeOf(attr);
                                    if (HidD_GetAttributes(h, ref attr))
                                    {
                                        if (attr.VendorID == 0x5131 && attr.ProductID == 0x2007)
                                        {
                                            IntPtr pp;
                                            if (HidD_GetPreparsedData(h, out pp))
                                            {
                                                var caps = new HIDP_CAPS();
                                                HidP_GetCaps(pp, ref caps);
                                                HidD_FreePreparsedData(pp);
                                                outLen = caps.OutputReportByteLength;
                                            }
                                            path = p;
                                            return true;
                                        }
                                    }
                                }
                                finally { CloseHandle(h); }
                            }
                        }
                    }
                    finally { Marshal.FreeHGlobal(buf); }
                }
            }
            finally { SetupDiDestroyDeviceInfoList(set); }
            return false;
        }
    }

    class TrayApp : ApplicationContext
    {
        // Период опроса датчиков помощником (мс). 5000 — раз в 5 с; 2000/500 — свежее, но выше нагрузка.
        const int HelperRefreshMs = 5000;
        // Период отправки пакета на экран. Прошивке нужен поток ~5 раз в секунду.
        const int WriteIntervalMs = 200;

        readonly NotifyIcon tray;
        readonly System.Windows.Forms.Timer timer;

        IntPtr handle = Hid.Invalid;
        string devPath;
        int outLen = 65;

        Process helper;
        DateTime lastHelperCheck = DateTime.MinValue;
        int readFailures;
        byte[] lastPacket;
        int lastCpu = -1, lastGpu = -1;
        int lastCpuSeen = int.MinValue;
        bool warnedNoData;
        Icon lastIcon;

        public TrayApp()
        {
            tray = new NotifyIcon();
            tray.Text = "AIO-Temp: запуск...";
            tray.Icon = MakeIcon(-1);
            lastIcon = tray.Icon;
            tray.Visible = true;
            tray.ContextMenuStrip = BuildMenu();
            tray.DoubleClick += delegate { ShowTemp(); };

            Program.Log("start");
            EnsureHelper();

            timer = new System.Windows.Forms.Timer();
            timer.Interval = WriteIntervalMs;
            timer.Tick += delegate { OnTick(); };
            timer.Start();
        }

        ContextMenuStrip BuildMenu()
        {
            var menu = new ContextMenuStrip();
            var show = new ToolStripMenuItem("Показать температуру");
            show.Click += delegate { ShowTemp(); };
            var folder = new ToolStripMenuItem("Открыть папку");
            folder.Click += delegate
            {
                try { Process.Start("explorer.exe", Program.AppDir); } catch { }
            };
            var exit = new ToolStripMenuItem("Выход");
            exit.Click += delegate { ExitApp(); };
            menu.Items.Add(show);
            menu.Items.Add(folder);
            menu.Items.Add(new ToolStripSeparator());
            menu.Items.Add(exit);
            return menu;
        }

        Icon MakeIcon(int cpu)
        {
            var bmp = new Bitmap(32, 32);
            using (var g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(Color.Transparent);
                Color bg = Color.FromArgb(32, 32, 36);
                if (cpu >= 0)
                {
                    if (cpu >= 80) bg = Color.FromArgb(150, 30, 30);
                    else if (cpu >= 65) bg = Color.FromArgb(150, 90, 20);
                    else bg = Color.FromArgb(30, 110, 60);
                }
                using (var br = new SolidBrush(bg))
                {
                    g.FillRectangle(br, 0, 0, 32, 32);
                }
                if (cpu >= 0)
                {
                    using (var f = new Font("Segoe UI", cpu >= 100 ? 12f : 16f, FontStyle.Bold, GraphicsUnit.Pixel))
                    using (var br = new SolidBrush(Color.White))
                    {
                        var sf = new StringFormat();
                        sf.Alignment = StringAlignment.Center;
                        sf.LineAlignment = StringAlignment.Center;
                        g.DrawString(cpu.ToString(), f, br, new RectangleF(0, 0, 32, 32), sf);
                    }
                }
            }
            IntPtr h = bmp.GetHicon();
            var icon = Icon.FromHandle(h);
            var clone = (Icon)icon.Clone();
            DestroyIcon(h);
            bmp.Dispose();
            return clone;
        }

        [DllImport("user32.dll")]
        static extern bool DestroyIcon(IntPtr hIcon);

        void ShowTemp()
        {
            string text;
            if (lastCpu < 0) text = "Нет данных от датчиков";
            else
            {
                text = "CPU: " + lastCpu + " °C";
                if (lastGpu >= 0) text += ", GPU: " + lastGpu + " °C";
            }
            try { tray.ShowBalloonTip(3000, "AIO-Temp", text, ToolTipIcon.Info); } catch { }
        }

        void EnsureHelper()
        {
            lastHelperCheck = DateTime.Now;
            if (helper != null)
            {
                try { if (!helper.HasExited) return; } catch { }
                helper = null;
            }
            try
            {
                var d = ReadBin();
                if (d != null && d["pid"] != null)
                {
                    int pid = d["pid"].Value<int>();
                    if (pid > 0)
                    {
                        var p = Process.GetProcessById(pid);
                        if (!p.HasExited && p.ProcessName == "SystemInfos")
                        {
                            helper = p;
                            return;
                        }
                    }
                }
            }
            catch { }

            string exe = Path.Combine(Program.AppDir, @"SDK\VC#\SystemInfos\vs2008\bin\x64\Release\SystemInfos.exe");
            if (!File.Exists(exe))
            {
                Program.Log("helper not found: " + exe);
                return;
            }
            try
            {
                var psi = new ProcessStartInfo(exe, "AIO-Temp " + HelperRefreshMs + " 1");
                psi.WorkingDirectory = Path.GetDirectoryName(exe);
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                helper = Process.Start(psi);
                Program.Log("helper started: " + helper.Id);
            }
            catch (Exception ex)
            {
                Program.Log("helper start failed: " + ex.Message);
                if (!warnedNoData)
                {
                    warnedNoData = true;
                    try
                    {
                        tray.Text = "AIO-Temp: нет доступа к датчикам";
                        tray.ShowBalloonTip(5000, "AIO-Temp", "Не удалось запустить помощник датчиков. Запустите программу от имени администратора.", ToolTipIcon.Warning);
                    }
                    catch { }
                }
            }
        }

        JObject ReadBin()
        {
            try
            {
                using (var fs = new FileStream(Program.BinPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                {
                    var buf = new byte[65536];
                    int n = fs.Read(buf, 0, buf.Length);
                    if (n < 8) return null;
                    uint len = BitConverter.ToUInt32(buf, 0);
                    if (len == 0 || len > 65532) return null;
                    string json = Encoding.UTF8.GetString(buf, 4, (int)len);
                    return JObject.Parse(json);
                }
            }
            catch
            {
                return null;
            }
        }

        static double Num(JToken t)
        {
            if (t == null) return 0.0;
            try { return t.Value<double>(); } catch { return 0.0; }
        }

        static JToken Sensor(JObject d, string section, string list, string pattern)
        {
            if (d == null) return null;
            var sec = d[section] as JObject;
            if (sec == null) return null;
            var arr = sec[list + "_list"] as JArray;
            if (arr == null || arr.Count == 0) return null;
            foreach (var it in arr)
            {
                var chk = it["checked"];
                if (chk != null && chk.Type == JTokenType.Boolean && chk.Value<bool>()) return it;
            }
            if (!string.IsNullOrEmpty(pattern))
            {
                foreach (var it in arr)
                {
                    string name = it["sensorname"] == null ? "" : it["sensorname"].ToString();
                    if (name.IndexOf(pattern, StringComparison.OrdinalIgnoreCase) >= 0) return it;
                }
            }
            return arr[0];
        }

        static int IV(double v, double cap)
        {
            if (double.IsNaN(v) || double.IsInfinity(v)) v = 0;
            if (v < 0) v = 0;
            if (v > cap) v = cap;
            return (int)Math.Floor(v);
        }

        byte[] BuildPacket(JObject d)
        {
            double cpuTempV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "temperature", "Package") ?? new JObject())["value"]);
            if (cpuTempV <= 0)
            {
                // fallback: максимум по ядрам
                double mx = 0;
                if (d != null)
                {
                    var arr = d["cpuLayout"] != null ? d["cpuLayout"]["temperature_list"] as JArray : null;
                    if (arr != null)
                        foreach (var it in arr)
                        {
                            string nm = it["sensorname"] == null ? "" : it["sensorname"].ToString();
                            if (nm.IndexOf("Distance", StringComparison.OrdinalIgnoreCase) >= 0) continue;
                            double v = Num(it["value"]);
                            if (v > mx && v < 200) mx = v;
                        }
                }
                cpuTempV = mx;
            }

            double gpuTempV = d == null ? 0 : Num((Sensor(d, "graphics", "temperature", "GPU Temperature") ?? new JObject())["value"]);
            double cpuUtilV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "utilization", null) ?? new JObject())["value"]);
            double gpuUtilV = d == null ? 0 : Num((Sensor(d, "graphics", "utilization", null) ?? new JObject())["value"]);
            double cpuPowV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "powerDraw", "Package Power") ?? new JObject())["value"]);
            double gpuPowV = d == null ? 0 : Num((Sensor(d, "graphics", "powerDraw", null) ?? new JObject())["value"]);
            double cpuFreqV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "currentRefreshRate", null) ?? new JObject())["value"]);
            double gpuFreqV = d == null ? 0 : Num((Sensor(d, "graphics", "currentRefreshRate", null) ?? new JObject())["value"]);
            double cpuVidV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "vid", null) ?? new JObject())["value"]);
            double cpuFanV = d == null ? 0 : Num((Sensor(d, "cpuLayout", "fanSpeed", null) ?? new JObject())["value"]);
            double gpuFanV = d == null ? 0 : Num((Sensor(d, "graphics", "fanSpeed", null) ?? new JObject())["value"]);
            double fanV = d == null ? 0 : Num((Sensor(d, "fanLayout", "fanSpeed", null) ?? new JObject())["value"]);
            double memUtilV = d == null ? 0 : Num((Sensor(d, "memLayout", "utilization", null) ?? new JObject())["value"]);
            double memTempV = d == null ? 0 : Num((Sensor(d, "memLayout", "temperature", null) ?? new JObject())["value"]);
            double memFreqV = d == null ? 0 : Num((Sensor(d, "memLayout", "currentRefreshRate", null) ?? new JObject())["value"]);

            int cpuTemp = IV(cpuTempV, 999);
            int cpuTempFrac = IV((cpuTempV - cpuTemp) * 100, 99);
            int gpuTemp = IV(gpuTempV, 999);
            int gpuTempFrac = IV((gpuTempV - gpuTemp) * 100, 99);

            int cpuUtil = IV(cpuUtilV, 999);
            int cpuUtilFrac = IV((cpuUtilV - cpuUtil) * 100, 99);
            int gpuUtil = IV(gpuUtilV, 999);
            int gpuUtilFrac = IV((gpuUtilV - gpuUtil) * 100, 99);

            int cpuPow = IV(cpuPowV, 9999);
            int cpuPowFrac = IV((cpuPowV - cpuPow) * 100, 99);
            int gpuPow = IV(gpuPowV, 9999);
            int gpuPowFrac = IV((gpuPowV - gpuPow) * 100, 99);

            int cpuFreq = IV(cpuFreqV, 9999);
            int gpuFreq = IV(gpuFreqV, 9999);
            int cpuVid = IV(cpuVidV, 99);
            int cpuVidFrac = IV((cpuVidV - cpuVid) * 100, 99);

            int cpuFan = IV(cpuFanV, 9999);
            int fan = IV(fanV, 9999);
            int memUtil = IV(memUtilV, 999);
            int memUtilFrac = IV((memUtilV - memUtil) * 100, 99);
            int memTemp = IV(memTempV, 999);
            int memTempFrac = IV((memTempV - memTemp) * 100, 99);
            int memFreq = IV(memFreqV, 9999);

            DateTime now = DateTime.Now;

            byte[] sd = new byte[64];
            sd[0] = 1;
            sd[1] = 0;
            sd[2] = 1;
            sd[3] = 2;
            sd[4] = (byte)cpuTemp;
            sd[5] = (byte)cpuTempFrac;
            sd[6] = 0;
            sd[7] = (byte)cpuUtil;
            sd[8] = (byte)(cpuPow % 100);
            sd[9] = (byte)cpuPowFrac;
            sd[10] = (byte)(cpuFreq / 100);
            sd[11] = (byte)(cpuFreq % 100);
            sd[12] = (byte)cpuVid;
            sd[13] = (byte)cpuVidFrac;
            sd[14] = (byte)gpuTemp;
            sd[15] = (byte)gpuTempFrac;
            sd[16] = 0;
            sd[17] = (byte)gpuUtil;
            sd[18] = (byte)(gpuPow % 100);
            sd[19] = (byte)gpuPowFrac;
            sd[20] = (byte)(gpuFreq / 100);
            sd[21] = (byte)(gpuFreq % 100);
            sd[22] = (byte)(cpuFan / 100);
            sd[23] = (byte)(cpuFan % 100);
            sd[24] = (byte)(fan / 100);
            sd[25] = (byte)(fan % 100);
            sd[26] = (byte)int.Parse(now.Year.ToString().Substring(0, 2));
            sd[27] = (byte)int.Parse(now.Year.ToString().Substring(2, 2));
            sd[28] = (byte)now.Month;
            sd[29] = (byte)now.Day;
            sd[30] = (byte)now.Hour;
            sd[31] = (byte)now.Minute;
            sd[32] = (byte)now.Second;
            sd[33] = (byte)now.DayOfWeek;
            sd[34] = (byte)memUtil;
            sd[35] = (byte)(cpuPow / 100);
            sd[36] = (byte)(gpuPow / 100);
            sd[37] = 0;
            sd[38] = 5;
            sd[39] = 0;
            sd[40] = 1;
            sd[41] = 0;
            sd[42] = 0;
            sd[43] = (byte)memTemp;
            sd[44] = (byte)memTempFrac;
            sd[45] = 0;
            sd[46] = (byte)(memFreq / 100);
            sd[47] = (byte)(memFreq % 100);
            sd[48] = 0;
            sd[49] = (byte)cpuUtilFrac;
            sd[50] = (byte)gpuUtilFrac;
            sd[51] = (byte)memUtilFrac;
            sd[52] = 0;

            lastCpu = cpuTemp;
            lastGpu = gpuTemp;
            return sd;
        }

        bool OpenDevice()
        {
            if (handle != Hid.Invalid) return true;
            string p;
            int l;
            if (!Hid.Find(out p, out l)) return false;
            devPath = p;
            outLen = l;
            handle = Hid.CreateFile(p, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
            if (handle == Hid.Invalid)
            {
                Program.Log("HID open failed: " + Marshal.GetLastWin32Error());
                return false;
            }
            Program.Log("HID opened: " + p);
            return true;
        }

        void CloseDevice()
        {
            if (handle != Hid.Invalid)
            {
                Hid.CloseHandle(handle);
                handle = Hid.Invalid;
            }
        }

        int tickCount;

        void OnTick()
        {
            try
            {
                tickCount++;
                if (helper == null && (DateTime.Now - lastHelperCheck).TotalSeconds > 5)
                {
                    EnsureHelper();
                }

                if (tickCount % 5 == 1)
                {
                    JObject d = ReadBin();
                    bool fresh = false;
                    if (d != null && d["systemTime"] != null)
                    {
                        DateTime st;
                        if (DateTime.TryParse(d["systemTime"].ToString(), out st))
                        {
                            fresh = (DateTime.Now - st).TotalSeconds < 15;
                        }
                    }

                    if (d != null && fresh)
                    {
                        readFailures = 0;
                        lastPacket = BuildPacket(d);
                    }
                    else
                    {
                        readFailures++;
                        if (readFailures > 10)
                        {
                            readFailures = 0;
                            try { if (helper != null && !helper.HasExited) helper.Kill(); } catch { }
                            helper = null;
                            EnsureHelper();
                        }
                    }
                }

                if (lastPacket == null) return;

                if (lastCpu != lastCpuSeen)
                {
                    lastCpuSeen = lastCpu;
                    var old = lastIcon;
                    var icon = MakeIcon(lastCpu);
                    tray.Icon = icon;
                    lastIcon = icon;
                    if (old != null) old.Dispose();
                    tray.Text = lastCpu >= 0
                        ? ("AIO-Temp: CPU " + lastCpu + "°C" + (lastGpu >= 0 ? " / GPU " + lastGpu + "°C" : ""))
                        : "AIO-Temp";
                }

                if (!OpenDevice()) return;

                int len = Math.Max(outLen, 65);
                var pkt = new byte[len];
                Array.Copy(lastPacket, 0, pkt, 0, 64);
                uint written;
                if (!Hid.WriteFile(handle, pkt, (uint)pkt.Length, out written, IntPtr.Zero))
                {
                    int err = Marshal.GetLastWin32Error();
                    Program.Log("write failed: " + err);
                    CloseDevice();
                }
            }
            catch (Exception ex)
            {
                Program.Log("tick error: " + ex.Message);
            }
        }

        void ExitApp()
        {
            try { timer.Stop(); } catch { }
            try { CloseDevice(); } catch { }
            try
            {
                if (helper != null && !helper.HasExited)
                {
                    helper.Kill();
                }
            }
            catch { }
            try { tray.Visible = false; tray.Dispose(); } catch { }
            Program.Log("exit");
            ExitThread();
        }
    }
}
