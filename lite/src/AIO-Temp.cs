using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("AIO-Temp Lite (Intel)")]
[assembly: AssemblyDescription("Экран водяного охлаждения (HID VID_5131 / PID_2007) + температура CPU в трее")]
[assembly: AssemblyProduct("AIO-Temp Lite")]
[assembly: AssemblyCopyright("MIT License")]
[assembly: AssemblyVersion("1.2.0.0")]
[assembly: AssemblyFileVersion("1.2.0.0")]

namespace AioTemp
{
    static class Program
    {
        public static string AppDir;
        public static string LogPath;

        [STAThread]
        static int Main(string[] args)
        {
            AppDir = Path.GetDirectoryName(Application.ExecutablePath);
            LogPath = Path.Combine(AppDir, "aio-temp.log");

            if (args.Length == 1 && (args[0] == "--probe" || args[0] == "--check"))
                return CheckSensor(args[0] == "--check");

            bool created;
            using (var mutex = new Mutex(true, "AIO-Temp-SingleInstance", out created))
            {
                if (!created)
                {
                    MessageBox.Show("Сначала выйдите из AIO-Temp через меню в трее.", "AIO-Temp Lite");
                    return 2;
                }
                // Фоновая утилита не должна мешать играм и работе: пониженный приоритет.
                // (Задача планировщика и так запускает с таким приоритетом — здесь это же для ручного запуска.)
                try { Process.GetCurrentProcess().PriorityClass = ProcessPriorityClass.BelowNormal; } catch { }
                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                using (var app = new TrayApp()) Application.Run(app);
                return 0;
            }
        }

        static int CheckSensor(bool interactive)
        {
            string status;
            int cpu;
            try
            {
                using (var sensor = new IntelTemperature())
                {
                    cpu = sensor.Sample();
                    status = sensor.Source + ": " + cpu + " °C";
                }
            }
            catch (Exception ex)
            {
                if (interactive)
                {
                    Log("Проверка датчика: " + ex.Message);
                    MessageBox.Show("Не удалось прочитать температуру.\n\n" + ex.Message +
                        "\n\nЕсли драйвер только что установлен, перезагрузите Windows и повторите проверку из меню «Пуск».",
                        "AIO-Temp Lite · Датчик", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                }
                return 1;
            }
            if (!interactive) return 0;

            string display;
            try { display = Hid.TestDisplay(cpu); }
            catch (Exception ex) { display = "Ошибка USB: " + ex.Message; }
            Log(status + " / " + display);
            MessageBox.Show(status + "\n\n" + display, "AIO-Temp Lite · Проверка", MessageBoxButtons.OK, MessageBoxIcon.Information);
            return 0;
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

        public static string TestDisplay(int cpu)
        {
            string path;
            int length;
            if (!Find(out path, out length))
                return "Экран 5131:2007 не найден. Проверьте USB. Температура доступна в трее.";
            IntPtr h = CreateFile(path, 0xC0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero);
            if (h == Invalid) return "Не удалось открыть экран. Код Windows " + Marshal.GetLastWin32Error();
            try
            {
                var report = new byte[length];
                Display.Fill(report, cpu, DateTime.Now);
                uint written;
                if (!WriteFile(h, report, (uint)length, out written, IntPtr.Zero))
                    return "Ошибка отправки на экран. Код Windows " + Marshal.GetLastWin32Error();
                return written == length ? "USB-экран найден. Тестовый пакет отправлен." : "Неполная запись в USB.";
            }
            finally { CloseHandle(h); }
        }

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
                                            if (!HidD_GetPreparsedData(h, out pp)) continue;
                                            try
                                            {
                                                var caps = new HIDP_CAPS();
                                                if (HidP_GetCaps(pp, ref caps) != 0x00110000 ||
                                                    caps.OutputReportByteLength != 65) continue;
                                                outLen = caps.OutputReportByteLength;
                                                path = p;
                                                return true;
                                            }
                                            finally { HidD_FreePreparsedData(pp); }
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
        readonly Stopwatch clock = Stopwatch.StartNew();
        readonly Sampling sampling = new Sampling(() => new IntelTemperature());
        bool disposed;
        readonly byte[] report = new byte[65];

        readonly NotifyIcon tray;
        readonly System.Windows.Forms.Timer timer;

        IntPtr handle = Hid.Invalid;
        string devPath;
        Icon lastIcon;
        DateTime nextOpenAttempt = DateTime.MinValue; // когда в следующий раз искать/открывать экран
        int openFailures;                             // подряд неудачных открытий/записей
        DateTime lastErrLog = DateTime.MinValue;

        public TrayApp()
        {
            tray = new NotifyIcon();
            tray.Text = "AIO-Temp Lite: запуск...";
            tray.Icon = MakeIcon(-1);
            lastIcon = tray.Icon;
            tray.Visible = true;
            tray.ContextMenuStrip = BuildMenu();
            tray.DoubleClick += delegate { ShowTemp(); };

            Program.Log("AIO-Temp Lite 1.2: Intel / PawnIO");

            timer = new System.Windows.Forms.Timer();
            timer.Interval = Display.WriteIntervalMs;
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
            string text = sampling.Current > 0 ? sampling.Source + ": " + sampling.Current + " °C" +
                (handle == Hid.Invalid ? "\nUSB-экран не подключён или занят." : "\nUSB-экран подключён.")
                : sampling.Error ?? "Нет данных";
            MessageBox.Show(text, "AIO-Temp Lite", MessageBoxButtons.OK, MessageBoxIcon.Information);
        }

        void PollSensor()
        {
            int oldValue = sampling.Current;
            string oldError = sampling.Error;
            string previousSource = sampling.Source;
            if (!sampling.Poll(clock.ElapsedMilliseconds)) return;
            int cpu = sampling.Current;
            if (cpu < 0)
            {
                CloseDevice();
                if (oldError == sampling.Error) return;
                Program.Log("PawnIO: " + sampling.Error);
                try { tray.ShowBalloonTip(8000, "AIO-Temp Lite", sampling.Error, ToolTipIcon.Warning); } catch { }
            }
            else if (oldValue < 0 || previousSource != sampling.Source) Program.Log(sampling.Source + ": " + cpu + " °C");

            if (oldValue == cpu && oldError == sampling.Error && previousSource == sampling.Source) return;
            tray.Text = cpu > 0 ? "AIO-Temp Lite: " + sampling.Source + " " + cpu + "°C" : "Нет данных CPU. Двойной щелчок для подробностей";
            var old = lastIcon;
            lastIcon = MakeIcon(cpu);
            tray.Icon = lastIcon;
            old.Dispose();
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
                if (Hid.Find(out p, out l) && l == report.Length)
                {
                    devPath = p;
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

        void OnTick()
        {
            try
            {
                PollSensor();
                int cpu = sampling.Current;
                DateTime now = DateTime.Now;
                if (cpu < 0 || !OpenDevice(now))
                {
                    if (timer.Interval != 1000) timer.Interval = 1000;
                    return;
                }
                if (timer.Interval != Display.WriteIntervalMs) timer.Interval = Display.WriteIntervalMs;

                Display.Fill(report, cpu, now);
                uint written;
                if (Hid.WriteFile(handle, report, (uint)report.Length, out written, IntPtr.Zero)
                    && written == report.Length)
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
            Program.Log("exit");
            ExitThread();
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing && !disposed)
            {
                disposed = true;
                timer.Dispose();
                CloseDevice();
                sampling.Dispose();
                tray.Visible = false;
                tray.ContextMenuStrip.Dispose();
                tray.Dispose();
                lastIcon.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
