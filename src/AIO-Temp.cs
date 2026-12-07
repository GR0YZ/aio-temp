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
[assembly: AssemblyVersion("1.0.1.0")]
[assembly: AssemblyFileVersion("1.0.1.0")]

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
                // Фоновая утилита не должна мешать играм и работе: пониженный приоритет.
                // (Задача планировщика и так запускает с таким приоритетом — здесь это же для ручного запуска.)
                try { Process.GetCurrentProcess().PriorityClass = ProcessPriorityClass.BelowNormal; } catch { }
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
                    if (need < 8) continue; // защита: запись cbSize в пустой буфер портит память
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
        DateTime helperStarted = DateTime.MinValue;
        int helperBackoffSec = 5;           // пауза перед повторным запуском helper (растёт при неудачах)
        int readFailures;
        byte[] lastPacket;
        int lastCpu = -1, lastGpu = -1;
        int shownCpu = int.MinValue, shownGpu = int.MinValue; // что сейчас показано в трее
        bool warnedNoData;
        Icon lastIcon;

        DateTime lastDataTime = DateTime.MinValue;   // время последних свежих данных (из JSON helper)
        DateTime nextPoll = DateTime.MinValue;       // когда в следующий раз заглядывать в файл helper
        DateTime nextOpenAttempt = DateTime.MinValue; // когда в следующий раз искать/открывать экран
        int openFailures;                             // подряд неудачных открытий/записей
        int currentInterval = WriteIntervalMs;
        DateTime lastErrLog = DateTime.MinValue;

        // Буферы переиспользуются: никаких аллокаций на каждом тике
        readonly byte[] binBuf = new byte[65536];
        readonly byte[] binPrev = new byte[65536];
        int binPrevLen = -1;
        byte[] sendBuf;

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

        // Иконка трея: скруглённая плитка с градиентом (цвет по температуре) и крупная цифра.
        // Рисуется в реальном размере значка трея (16/20/24/32 px в зависимости от DPI), а не масштабируется —
        // поэтому цифра остаётся чёткой. Вызывается только когда температура изменилась.
        Icon MakeIcon(int cpu)
        {
            int sz = SystemInformation.SmallIconSize.Width;
            if (sz < 16) sz = 16;
            float k = sz / 32f;

            Color top, bot;
            if (cpu < 0) { top = Color.FromArgb(88, 92, 104); bot = Color.FromArgb(54, 57, 66); }
            else if (cpu >= 80) { top = Color.FromArgb(240, 78, 78); bot = Color.FromArgb(172, 30, 38); }
            else if (cpu >= 65) { top = Color.FromArgb(226, 142, 24); bot = Color.FromArgb(176, 92, 8); }
            else { top = Color.FromArgb(44, 172, 102); bot = Color.FromArgb(22, 118, 68); }

            var bmp = new Bitmap(sz, sz);
            using (var g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
                g.Clear(Color.Transparent);

                var area = new RectangleF(0, 0, sz, sz);
                using (var path = RoundRect(new RectangleF(0.5f * k, 0.5f * k, sz - k, sz - k), 7f * k))
                using (var fill = new LinearGradientBrush(area, top, bot, LinearGradientMode.Vertical))
                {
                    g.FillPath(fill, path);
                }

                string text = cpu >= 0 ? cpu.ToString() : "–";
                float px = (text.Length >= 3 ? 15f : 21f) * k;
                using (var f = new Font("Segoe UI", px, FontStyle.Bold, GraphicsUnit.Pixel))
                using (var br = new SolidBrush(Color.White))
                using (var sf = new StringFormat())
                {
                    sf.Alignment = StringAlignment.Center;
                    sf.LineAlignment = StringAlignment.Center;
                    g.DrawString(text, f, br, new RectangleF(0, 0.5f * k, sz, sz), sf);
                }
            }
            IntPtr h = bmp.GetHicon();
            var icon = Icon.FromHandle(h);
            var clone = (Icon)icon.Clone();
            DestroyIcon(h);
            bmp.Dispose();
            return clone;
        }

        static GraphicsPath RoundRect(RectangleF r, float rad)
        {
            float d = rad * 2;
            var p = new GraphicsPath();
            p.AddArc(r.X, r.Y, d, d, 180, 90);
            p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
            p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
            p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
            p.CloseFigure();
            return p;
        }

        [DllImport("user32.dll")]
        static extern bool DestroyIcon(IntPtr hIcon);

        void ShowTemp()
        {
            string text;
            if (shownCpu < 0) text = "Нет данных от датчиков";
            else
            {
                text = "CPU: " + shownCpu + " °C";
                if (shownGpu >= 0) text += ", GPU: " + shownGpu + " °C";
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
                bool same;
                var d = ReadBin(false, out same);
                binPrevLen = -1; // чтобы первый опрос обязательно разобрал файл, а не счёл его «не менявшимся»
                if (d != null && d["pid"] != null)
                {
                    int pid = d["pid"].Value<int>();
                    if (pid > 0)
                    {
                        var p = Process.GetProcessById(pid);
                        if (!p.HasExited && p.ProcessName == "SystemInfos")
                        {
                            helper = p;
                            helperStarted = DateTime.Now;
                            LowerPriority(p);
                            return;
                        }
                    }
                }
            }
            catch { }

            // Каждый новый запуск откладывает следующий (5 → 10 → 20 → … → 60 с), пока не пойдут свежие данные:
            // так сбойный helper не превращается в цикл перезапусков, который сам грузит ПК.
            helperBackoffSec = Math.Min(helperBackoffSec * 2, 60);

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
                helperStarted = DateTime.Now;
                LowerPriority(helper);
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

        static void LowerPriority(Process p)
        {
            try { p.PriorityClass = ProcessPriorityClass.BelowNormal; } catch { }
        }

        static bool SameBytes(byte[] a, byte[] b, int n)
        {
            for (int i = 0; i < n; i++)
                if (a[i] != b[i]) return false;
            return true;
        }

        // Читает файл helper в переиспользуемый буфер.
        // skipUnchanged: если содержимое побайтно совпало с последним успешно разобранным — JSON заново
        // не разбираем (helper обновляет файл раз в 5 с, а читаем мы раз в секунду), unchanged=true, результат null.
        JObject ReadBin(bool skipUnchanged, out bool unchanged)
        {
            unchanged = false;
            try
            {
                using (var fs = new FileStream(Program.BinPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                {
                    // Read() может вернуть меньше запрошенного — читаем в цикле до конца
                    int n = 0, r;
                    while (n < binBuf.Length && (r = fs.Read(binBuf, n, binBuf.Length - n)) > 0) n += r;
                    if (n < 8) return null;
                    if (skipUnchanged && n == binPrevLen && SameBytes(binBuf, binPrev, n))
                    {
                        unchanged = true;
                        return null;
                    }
                    uint len = BitConverter.ToUInt32(binBuf, 0);
                    if (len == 0 || len > 65532 || (long)len + 4 > n) return null;
                    string json = Encoding.UTF8.GetString(binBuf, 4, (int)len);
                    JObject obj = JObject.Parse(json);
                    Buffer.BlockCopy(binBuf, 0, binPrev, 0, n);
                    binPrevLen = n;
                    return obj;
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

            int cpuTemp = IV(cpuTempV, 255);
            int cpuTempFrac = IV((cpuTempV - cpuTemp) * 100, 99);
            int gpuTemp = IV(gpuTempV, 255);
            int gpuTempFrac = IV((gpuTempV - gpuTemp) * 100, 99);

            int cpuUtil = IV(cpuUtilV, 255);
            int cpuUtilFrac = IV((cpuUtilV - cpuUtil) * 100, 99);
            int gpuUtil = IV(gpuUtilV, 255);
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
            int memUtil = IV(memUtilV, 255);
            int memUtilFrac = IV((memUtilV - memUtil) * 100, 99);
            int memTemp = IV(memTempV, 255);
            int memTempFrac = IV((memTempV - memTemp) * 100, 99);
            int memFreq = IV(memFreqV, 9999);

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
            StampTime(sd, DateTime.Now);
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

            // нет датчика (значение 0) — для трея это «нет данных», а не «0 °C»
            lastCpu = cpuTempV > 0 ? cpuTemp : -1;
            lastGpu = gpuTempV > 0 ? gpuTemp : -1;
            return sd;
        }

        // Дата/время пишутся в пакет при каждой отправке, а не только при чтении датчиков.
        static void StampTime(byte[] sd, DateTime now)
        {
            sd[26] = (byte)(now.Year / 100);
            sd[27] = (byte)(now.Year % 100);
            sd[28] = (byte)now.Month;
            sd[29] = (byte)now.Day;
            sd[30] = (byte)now.Hour;
            sd[31] = (byte)now.Minute;
            sd[32] = (byte)now.Second;
            sd[33] = (byte)now.DayOfWeek;
        }

        // Открывает экран. Если он не найден/не открывается — следующая попытка не сразу, а через 1…5 с:
        // полный перебор всех HID-устройств (SetupAPI + CreateFile на каждое) — самая тяжёлая операция
        // в программе, и гонять её 5 раз в секунду, пока экран отключён, незачем.
        bool OpenDevice(DateTime now)
        {
            if (handle != Hid.Invalid) return true;
            if (now < nextOpenAttempt) return false;

            IntPtr h = Hid.Invalid;
            // Сначала дешёвый путь: прежний адрес устройства (после сна/переподключения он обычно тот же)
            if (devPath != null)
                h = Hid.CreateFile(devPath, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
            if (h == Hid.Invalid)
            {
                string p;
                int l;
                if (Hid.Find(out p, out l))
                {
                    devPath = p;
                    outLen = l;
                    h = Hid.CreateFile(p, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
                    if (h == Hid.Invalid && openFailures == 0)
                        Program.Log("HID open failed: " + Marshal.GetLastWin32Error());
                }
            }
            if (h == Hid.Invalid)
            {
                ScheduleReopen(now);
                return false;
            }
            handle = h;
            Program.Log("HID opened: " + devPath);
            return true;
        }

        void ScheduleReopen(DateTime now)
        {
            if (openFailures < 100) openFailures++;
            nextOpenAttempt = now.AddSeconds(Math.Min(openFailures, 5));
        }

        void CloseDevice()
        {
            if (handle != Hid.Invalid)
            {
                Hid.CloseHandle(handle);
                handle = Hid.Invalid;
            }
        }

        void SetInterval(int ms)
        {
            if (ms == currentInterval) return;
            currentInterval = ms;
            timer.Interval = ms;
        }

        // Раз в секунду: смотрим, не обновил ли helper файл, и только тогда разбираем JSON.
        void PollSensors(DateTime now)
        {
            // helper завершился сам — забываем его, ниже в OnTick он будет перезапущен (с паузой)
            if (helper != null)
            {
                try { if (helper.HasExited) helper = null; } catch { helper = null; }
            }

            bool unchanged;
            JObject d = ReadBin(true, out unchanged);
            if (d != null)
            {
                DateTime st;
                if (d["systemTime"] != null
                    && DateTime.TryParse(d["systemTime"].ToString(), out st)
                    && (now - st).TotalSeconds < 15)
                {
                    lastDataTime = st;
                    lastPacket = BuildPacket(d);
                }
            }

            if ((now - lastDataTime).TotalSeconds < 15)
            {
                readFailures = 0;
                helperBackoffSec = 5;
            }
            else if ((now - helperStarted).TotalSeconds > 30) // даём helper время на старт
            {
                readFailures++;
                if (readFailures > 10)
                {
                    readFailures = 0;
                    try
                    {
                        if (helper != null && !helper.HasExited)
                        {
                            helper.Kill();
                            helper.WaitForExit(1500); // иначе EnsureHelper может «подхватить» ещё умирающий процесс
                        }
                    }
                    catch { }
                    helper = null;
                    EnsureHelper();
                }
            }
        }

        // Иконка и подсказка в трее обновляются только когда показанное значение изменилось.
        void UpdateTray(DateTime now)
        {
            bool stale = (now - lastDataTime).TotalSeconds > 30; // helper замолчал — не показываем старую цифру
            int cpu = stale ? -1 : lastCpu;
            int gpu = stale ? -1 : lastGpu;
            if (cpu == shownCpu && gpu == shownGpu) return;

            if (cpu != shownCpu)
            {
                var old = lastIcon;
                var icon = MakeIcon(cpu);
                tray.Icon = icon;
                lastIcon = icon;
                if (old != null) old.Dispose();
            }
            shownCpu = cpu;
            shownGpu = gpu;
            tray.Text = cpu >= 0
                ? ("AIO-Temp: CPU " + cpu + "°C" + (gpu >= 0 ? " / GPU " + gpu + "°C" : ""))
                : "AIO-Temp: нет данных";
        }

        void OnTick()
        {
            try
            {
                DateTime now = DateTime.Now;

                if (helper == null && (now - lastHelperCheck).TotalSeconds > helperBackoffSec)
                {
                    EnsureHelper();
                }

                if (now >= nextPoll)
                {
                    nextPoll = now.AddMilliseconds(900);
                    PollSensors(now);
                }

                if (lastPacket == null) return;

                UpdateTray(now);

                // Экрана нет — тикаем раз в секунду вместо пяти
                if (!OpenDevice(now))
                {
                    SetInterval(1000);
                    return;
                }
                SetInterval(WriteIntervalMs);

                int len = Math.Max(outLen, 65);
                if (sendBuf == null || sendBuf.Length != len) sendBuf = new byte[len];
                Buffer.BlockCopy(lastPacket, 0, sendBuf, 0, 64);
                StampTime(sendBuf, now);
                uint written;
                if (Hid.WriteFile(handle, sendBuf, (uint)sendBuf.Length, out written, IntPtr.Zero))
                {
                    openFailures = 0;
                }
                else
                {
                    int err = Marshal.GetLastWin32Error();
                    if (openFailures == 0) Program.Log("write failed: " + err);
                    CloseDevice();
                    ScheduleReopen(now);
                }
            }
            catch (Exception ex)
            {
                // не чаще раза в 30 с, чтобы повторяющаяся ошибка не превратилась в запись в лог 5 раз в секунду
                DateTime t = DateTime.Now;
                if ((t - lastErrLog).TotalSeconds > 30)
                {
                    lastErrLog = t;
                    Program.Log("tick error: " + ex.Message);
                }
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
