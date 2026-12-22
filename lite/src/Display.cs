using System;

namespace AioTemp
{
    static class Display
    {
        public const int SampleIntervalMs = 5000;
        public const int WriteIntervalMs = 200;

        // Original 65-byte LOVINGCOOL report. Other telemetry is left at zero.
        public static void Fill(byte[] report, int cpu, DateTime now)
        {
            if (cpu <= 0 || cpu > 125) throw new ArgumentOutOfRangeException("cpu");
            report[0] = 1;
            report[2] = 1;
            report[3] = 2;
            report[4] = (byte)cpu;
            report[26] = (byte)(now.Year / 100);
            report[27] = (byte)(now.Year % 100);
            report[28] = (byte)now.Month;
            report[29] = (byte)now.Day;
            report[30] = (byte)now.Hour;
            report[31] = (byte)now.Minute;
            report[32] = (byte)now.Second;
            report[33] = (byte)now.DayOfWeek;
            report[38] = 5;
            report[40] = 1;
        }
    }
}
