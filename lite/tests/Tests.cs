using System;
using System.IO;
using AioTemp;

class Tests
{
    static int checks;
    static void Check(bool success)
    {
        if (!success) throw new Exception("Failed check " + (checks + 1));
        checks++;
    }

    static void Reject(Action action)
    {
        try { action(); }
        catch (InvalidDataException) { checks++; return; }
        throw new Exception("Invalid data accepted");
    }

    sealed class Fake : ITemperature
    {
        public int Calls;
        public string Source { get { return "Test"; } }
        public bool Closed;
        public int Sample()
        {
            if (Closed) throw new ObjectDisposedException("sensor");
            if (++Calls == 3) throw new IOException("read");
            return 45 + Calls;
        }
        public void Dispose() { Closed = true; }
    }

    static void Main()
    {
        int target = IntelTemperature.DecodeTarget(0x08640000);
        Check(target == 100);
        Check(IntelTemperature.DecodePackage(target, 0x80370001) == 45);
        Check(IntelTemperature.DecodePackage(93, 0x80000000) == 93);
        Reject(() => IntelTemperature.DecodeTarget(0));
        Reject(() => IntelTemperature.DecodeTarget(0xFFFFFFFF));
        Reject(() => IntelTemperature.DecodePackage(100, 0x00100000));
        Reject(() => IntelTemperature.DecodePackage(90, 0x807F0000));
        using (var blob = typeof(IntelTemperature).Assembly.GetManifestResourceStream("IntelMSR.bin"))
            Check(blob != null && blob.Length == 5452);

        var packet = new byte[65];
        var time = new DateTime(2026, 12, 8, 15, 47, 22);
        Display.Fill(packet, 68, time);
        Check(packet[0] == 1 && packet[2] == 1 && packet[3] == 2 && packet[4] == 68);
        Check(packet[5] == 0 && packet[14] == 0 && packet[38] == 5 && packet[40] == 1);
        Check(packet[26] == 20 && packet[27] == 26 && packet[28] == 12 && packet[29] == 8);
        Display.Fill(packet, 54, time.AddSeconds(1));
        Check(packet[4] == 54 && packet[30] == 15 && packet[31] == 47 && packet[32] == 23 && packet[33] == 2);

        var first = new Fake();
        var second = new Fake();
        int opens = 0;
        using (var sampling = new Sampling(delegate {
            if (++opens == 1) return first;
            if (opens == 2) throw new IOException("open");
            return second;
        }))
        {
            for (int ms = 0; ms < 10000; ms += Display.WriteIntervalMs) sampling.Poll(ms);
            Check(first.Calls == 2 && sampling.Current == 47 && opens == 1);
            Check(sampling.Poll(10000) && sampling.Current == -1 && first.Closed && sampling.Error == "read");
            Check(!sampling.Poll(14999) && opens == 1);
            Check(sampling.Poll(15000) && sampling.Error == "open" && sampling.Current == -1);
            Check(!sampling.Poll(24999) && opens == 2);
            Check(sampling.Poll(25000) && sampling.Current == 46 && sampling.Error == null);
        }
        Check(second.Closed);
        Console.WriteLine("OK: " + checks + " checks");
    }
}
