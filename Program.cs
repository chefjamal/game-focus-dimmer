namespace GameFocusDimmer;

internal static class Program
{
    private static Mutex? _singleInstanceMutex;

    [STAThread]
    private static void Main()
    {
        bool createdNew = false;
        _singleInstanceMutex = new Mutex(initiallyOwned: true, name: @"Local\GameFocusDimmer.Singleton", createdNew: out createdNew);
        if (!createdNew)
        {
            MessageBox.Show(
                "Game Focus Dimmer is already running.\n\nCheck the system tray (notification area) for its icon.",
                "Game Focus Dimmer",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
            return;
        }

        try
        {
            ApplicationConfiguration.Initialize();
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.Run(new TrayAppContext());
        }
        finally
        {
            try
            {
                _singleInstanceMutex.ReleaseMutex();
            }
            catch { }
            _singleInstanceMutex.Dispose();
        }
    }
}
