using System;

namespace AioTemp
{
    interface ITemperature : IDisposable
    {
        int Sample();
        string Source { get; }
    }

    // Owned by the WinForms thread. The 200 ms display timer only looks at
    // Current between samples. A failed sample immediately invalidates it.
    sealed class Sampling : IDisposable
    {
        readonly Func<ITemperature> open;
        ITemperature sensor;
        long nextSample;
        int retryMs = 5000;
        public int Current { get; private set; }
        public string Source { get { return sensor == null ? "CPU" : sensor.Source; } }
        public string Error { get; private set; }

        public Sampling(Func<ITemperature> factory)
        {
            open = factory;
            Current = -1;
        }

        public bool Poll(long elapsedMs)
        {
            if (elapsedMs < nextSample) return false;
            try
            {
                if (sensor == null) sensor = open();
                Current = sensor.Sample();
                Error = null;
                nextSample = elapsedMs + Display.SampleIntervalMs;
                retryMs = 5000;
            }
            catch (Exception ex)
            {
                Current = -1;
                Error = ex.Message;
                nextSample = elapsedMs + retryMs;
                retryMs = Math.Min(60000, retryMs * 2);
                Disconnect();
            }
            return true;
        }

        void Disconnect()
        {
            if (sensor == null) return;
            sensor.Dispose();
            sensor = null;
        }

        public void Dispose() { Disconnect(); }
    }
}
