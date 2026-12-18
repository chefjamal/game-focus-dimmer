namespace GameFocusDimmer;

internal sealed class FullscreenDetectionResult
{
    public bool IsFullscreenOnPrimary { get; init; }
    public bool ShouldDim { get; init; }
    public string ProcessName { get; init; } = string.Empty;
    public string WindowTitle { get; init; } = string.Empty;
    public IntPtr Hwnd { get; init; }
    public int CoveragePercent { get; init; }
    public string Reason { get; init; } = string.Empty;
    public AppRuleAction MatchedRuleAction { get; init; } = AppRuleAction.Default;
}

internal sealed class FullscreenDetector
{
    private static readonly HashSet<string> DesktopClasses = new(StringComparer.OrdinalIgnoreCase)
    {
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "XamlExplorerHostIslandWindow",
        "Windows.UI.Core.CoreWindow",
        "Xaml_WindowedPopupClass"
    };

    public FullscreenDetectionResult EvaluateForeground(AppSettings settings)
    {
        var hwnd = NativeMethods.GetForegroundWindow();
        if (hwnd == IntPtr.Zero) return new FullscreenDetectionResult { Reason = "No foreground window" };
        if (hwnd == NativeMethods.GetDesktopWindow() || hwnd == NativeMethods.GetShellWindow())
            return new FullscreenDetectionResult { Reason = "Desktop window" };

        var className = NativeMethods.GetClassName(hwnd);
        if (DesktopClasses.Contains(className))
            return new FullscreenDetectionResult { Reason = "Desktop/shell window class" };

        _ = NativeMethods.GetWindowThreadProcessId(hwnd, out var pid);
        if (pid == 0) return new FullscreenDetectionResult { Reason = "No PID" };
        if (pid == (uint)Environment.ProcessId)
            return new FullscreenDetectionResult { Reason = "Self" };

        string processName = string.Empty;
        string title = string.Empty;
        try
        {
            using var proc = System.Diagnostics.Process.GetProcessById((int)pid);
            processName = AppSettings.NormalizeProcessName(proc.ProcessName ?? string.Empty);
            try { title = proc.MainWindowTitle ?? string.Empty; } catch { title = string.Empty; }
        }
        catch
        {
            return new FullscreenDetectionResult { Reason = "Process unavailable" };
        }

        if (string.IsNullOrWhiteSpace(processName))
            return new FullscreenDetectionResult { Reason = "No process name" };

        var monitor = NativeMethods.MonitorFromWindow(hwnd, NativeMethods.MONITOR_DEFAULTTONULL);
        if (monitor == IntPtr.Zero)
            return Result(processName, title, hwnd, 0, false, false, AppRuleAction.Default, "No monitor");

        var mi = new NativeMethods.MONITORINFOEX();
        mi.cbSize = System.Runtime.InteropServices.Marshal.SizeOf<NativeMethods.MONITORINFOEX>();
        if (!NativeMethods.GetMonitorInfo(monitor, ref mi))
            return Result(processName, title, hwnd, 0, false, false, AppRuleAction.Default, "No monitor info");
        if ((mi.dwFlags & NativeMethods.MONITORINFOF_PRIMARY) == 0)
            return Result(processName, title, hwnd, 0, false, false, AppRuleAction.Default, "Not on primary monitor");

        if (!NativeMethods.GetWindowRect(hwnd, out var rect))
            return Result(processName, title, hwnd, 0, false, false, AppRuleAction.Default, "No window rect");

        var monitorRect = mi.rcMonitor;
        int monitorWidth = Math.Max(1, monitorRect.Right - monitorRect.Left);
        int monitorHeight = Math.Max(1, monitorRect.Bottom - monitorRect.Top);

        // Intersection area handles borderless windows that are slightly offset.
        int intersectLeft = Math.Max(rect.Left, monitorRect.Left);
        int intersectTop = Math.Max(rect.Top, monitorRect.Top);
        int intersectRight = Math.Min(rect.Right, monitorRect.Right);
        int intersectBottom = Math.Min(rect.Bottom, monitorRect.Bottom);
        int intersectWidth = Math.Max(0, intersectRight - intersectLeft);
        int intersectHeight = Math.Max(0, intersectBottom - intersectTop);
        long intersectArea = (long)intersectWidth * intersectHeight;
        long monitorArea = (long)monitorWidth * monitorHeight;
        int coveragePercent = (int)Math.Clamp((intersectArea * 100) / monitorArea, 0, 100);

        bool isFullscreen = coveragePercent >= Math.Clamp(settings.FullscreenCoveragePercent, 85, 100);
        var ruleAction = settings.FindRule(processName)?.Action ?? AppRuleAction.Default;
        bool shouldDim = isFullscreen && ShouldDimForProcess(processName, settings, ruleAction);

        string reason = !isFullscreen
            ? $"Coverage {coveragePercent}% < {settings.FullscreenCoveragePercent}%"
            : shouldDim ? "Fullscreen match" : "Fullscreen but excluded";

        return Result(processName, title, hwnd, coveragePercent, isFullscreen, shouldDim, ruleAction, reason);
    }

    private static FullscreenDetectionResult Result(string processName, string title, IntPtr hwnd, int coverage, bool isFullscreen, bool shouldDim, AppRuleAction action, string reason)
        => new()
        {
            ProcessName = processName,
            WindowTitle = title,
            Hwnd = hwnd,
            CoveragePercent = coverage,
            IsFullscreenOnPrimary = isFullscreen,
            ShouldDim = shouldDim,
            MatchedRuleAction = action,
            Reason = reason
        };

    private static bool ShouldDimForProcess(string processName, AppSettings settings, AppRuleAction ruleAction)
    {
        if (string.IsNullOrWhiteSpace(processName)) return false;

        if (ruleAction == AppRuleAction.AlwaysDim) return true;
        if (ruleAction == AppRuleAction.NeverDim) return false;

        if (string.Equals(settings.Mode, "allowlist", StringComparison.OrdinalIgnoreCase))
        {
            // Allowlist mode: only dim for explicitly listed games/apps.
            return settings.Allowlist.Contains(processName, StringComparer.OrdinalIgnoreCase);
        }

        // Blocklist mode (default): dim fullscreen apps unless explicitly excluded (browsers/media/etc).
        return !settings.Blocklist.Contains(processName, StringComparer.OrdinalIgnoreCase);
    }
}
