namespace GameFocusDimmer;

internal sealed class FullscreenDetector
{
    private static readonly HashSet<string> DesktopClasses = new(StringComparer.OrdinalIgnoreCase)
    {
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "XamlExplorerHostIslandWindow",
        "Windows.UI.Core.CoreWindow"
    };

    public bool IsForegroundAppFullscreenOnPrimary(AppSettings settings, out string processName)
    {
        processName = string.Empty;

        var hwnd = NativeMethods.GetForegroundWindow();
        if (hwnd == IntPtr.Zero) return false;
        if (hwnd == NativeMethods.GetDesktopWindow() || hwnd == NativeMethods.GetShellWindow()) return false;

        var className = NativeMethods.GetClassName(hwnd);
        if (DesktopClasses.Contains(className)) return false;

        _ = NativeMethods.GetWindowThreadProcessId(hwnd, out var pid);
        if (pid == 0) return false;
        if (pid == (uint)Environment.ProcessId) return false;

        try
        {
            using var proc = System.Diagnostics.Process.GetProcessById((int)pid);
            processName = proc.ProcessName ?? string.Empty;
        }
        catch
        {
            // If we can't resolve the process name, be conservative and do not dim.
            return false;
        }

        if (!IsAllowedByMode(processName, settings))
            return false;

        var monitor = NativeMethods.MonitorFromWindow(hwnd, NativeMethods.MONITOR_DEFAULTTONULL);
        if (monitor == IntPtr.Zero) return false;

        var mi = new NativeMethods.MONITORINFOEX();
        mi.cbSize = System.Runtime.InteropServices.Marshal.SizeOf<NativeMethods.MONITORINFOEX>();
        if (!NativeMethods.GetMonitorInfo(monitor, ref mi)) return false;
        if ((mi.dwFlags & NativeMethods.MONITORINFOF_PRIMARY) == 0) return false;

        if (!NativeMethods.GetWindowRect(hwnd, out var rect)) return false;

        var monitorRect = mi.rcMonitor;
        var monitorWidth = monitorRect.Right - monitorRect.Left;
        var monitorHeight = monitorRect.Bottom - monitorRect.Top;
        var windowWidth = rect.Right - rect.Left;
        var windowHeight = rect.Bottom - rect.Top;

        // Treat as fullscreen if it covers (or nearly covers) the primary monitor.
        const int tolerance = 2;
        bool covers =
            rect.Left <= monitorRect.Left + tolerance &&
            rect.Top <= monitorRect.Top + tolerance &&
            rect.Right >= monitorRect.Right - tolerance &&
            rect.Bottom >= monitorRect.Bottom - tolerance &&
            windowWidth >= monitorWidth - tolerance &&
            windowHeight >= monitorHeight - tolerance;

        return covers;
    }

    private static bool IsAllowedByMode(string processName, AppSettings settings)
    {
        if (string.IsNullOrWhiteSpace(processName)) return false;

        if (string.Equals(settings.Mode, "allowlist", StringComparison.OrdinalIgnoreCase))
        {
            // Allowlist mode: only dim for explicitly listed games/apps.
            return settings.Allowlist.Contains(processName, StringComparer.OrdinalIgnoreCase);
        }

        // Blocklist mode (default): dim fullscreen apps unless explicitly excluded (browsers/media/etc).
        return !settings.Blocklist.Contains(processName, StringComparer.OrdinalIgnoreCase);
    }
}
