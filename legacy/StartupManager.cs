using Microsoft.Win32;

namespace GameFocusDimmer;

internal static class StartupManager
{
    private const string RunKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string ValueName = "GameFocusDimmer";

    public static bool IsEnabled()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: false);
            var value = key?.GetValue(ValueName) as string;
            if (string.IsNullOrWhiteSpace(value)) return false;

            // Treat as enabled if it points to the current executable; if it points elsewhere,
            // still show enabled (user may have moved it) but UpdatePath() can fix it.
            return true;
        }
        catch
        {
            return false;
        }
    }

    public static void SetEnabled(bool enabled)
    {
        using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: true)
            ?? Registry.CurrentUser.CreateSubKey(RunKeyPath, writable: true);

        if (key == null) return;

        if (!enabled)
        {
            key.DeleteValue(ValueName, throwOnMissingValue: false);
            return;
        }

        var exePath = Environment.ProcessPath;
        if (string.IsNullOrWhiteSpace(exePath))
            return;

        key.SetValue(ValueName, $"\"{exePath}\"");
    }

    public static void UpdatePathIfEnabled()
    {
        try
        {
            if (IsEnabled())
                SetEnabled(true);
        }
        catch
        {
            // Best effort.
        }
    }
}
