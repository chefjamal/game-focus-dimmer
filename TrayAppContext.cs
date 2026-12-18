using Microsoft.Win32;
using System.Diagnostics;

namespace GameFocusDimmer;

internal sealed class TrayAppContext : ApplicationContext
{
    private readonly NotifyIcon _notifyIcon;
    private readonly System.Windows.Forms.Timer _timer;
    private readonly FullscreenDetector _detector = new();
    private readonly List<DimOverlayForm> _overlays = [];
    private readonly ToolStripMenuItem _enabledItem;
    private readonly ToolStripMenuItem _startupItem;
    private readonly ToolStripMenuItem _statusItem;
    private readonly ToolStripMenuItem _modeBlocklistItem;
    private readonly ToolStripMenuItem _modeAllowlistItem;
    private readonly ToolStripMenuItem _addCurrentAppItem;
    private readonly ToolStripMenuItem _openConfigItem;
    private readonly Dictionary<int, ToolStripMenuItem> _dimLevelItems = [];
    private readonly Icon _appIcon;

    private readonly AppSettings _settings;
    private bool _isDimmed;
    private string _lastScreenSignature = string.Empty;
    private string _lastForegroundProcess = string.Empty;
    private bool _lastForegroundFullscreen;

    public TrayAppContext()
    {
        _settings = AppSettings.Load();
        _appIcon = LoadAppIcon();

        // Ensure startup registration points to the current exe location when enabled.
        StartupManager.UpdatePathIfEnabled();

        _statusItem = new ToolStripMenuItem("Status: Watching") { Enabled = false };
        _enabledItem = new ToolStripMenuItem("Enabled", null, ToggleEnabled) { Checked = _settings.Enabled };
        _startupItem = new ToolStripMenuItem("Start with Windows", null, ToggleStartup) { Checked = StartupManager.IsEnabled() };

        var dimMenu = new ToolStripMenuItem("Dim level");
        foreach (var level in new[] { 50, 60, 70, 80, 90 })
        {
            var item = new ToolStripMenuItem($"{level}%", null, (_, _) => SetDimLevel(level))
            {
                Checked = level == _settings.DimPercent
            };
            _dimLevelItems[level] = item;
            dimMenu.DropDownItems.Add(item);
        }

        _modeBlocklistItem = new ToolStripMenuItem("Blocklist mode (ignore browsers/media)", null, (_, _) => SetMode("blocklist"))
        {
            Checked = _settings.Mode == "blocklist"
        };
        _modeAllowlistItem = new ToolStripMenuItem("Allowlist mode (only listed apps)", null, (_, _) => SetMode("allowlist"))
        {
            Checked = _settings.Mode == "allowlist"
        };

        var modeMenu = new ToolStripMenuItem("Detection mode");
        modeMenu.DropDownItems.Add(_modeBlocklistItem);
        modeMenu.DropDownItems.Add(_modeAllowlistItem);

        _addCurrentAppItem = new ToolStripMenuItem("Add current fullscreen app to list", null, AddCurrentAppToList);
        _openConfigItem = new ToolStripMenuItem("Open config folder", null, (_, _) => OpenConfigFolder());

        var menu = new ContextMenuStrip();
        menu.Items.Add(_statusItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(_enabledItem);
        menu.Items.Add(_startupItem);
        menu.Items.Add(dimMenu);
        menu.Items.Add(modeMenu);
        menu.Items.Add(_addCurrentAppItem);
        menu.Items.Add(_openConfigItem);
        menu.Items.Add(new ToolStripMenuItem("Reload settings", null, (_, _) => ReloadSettings()));
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(new ToolStripMenuItem("About", null, ShowAbout));
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(new ToolStripMenuItem("Exit", null, Exit));

        _notifyIcon = new NotifyIcon
        {
            Icon = _appIcon,
            Visible = true,
            Text = "Game Focus Dimmer",
            ContextMenuStrip = menu
        };
        _notifyIcon.DoubleClick += (_, _) => ToggleEnabled(_notifyIcon, EventArgs.Empty);

        SystemEvents.DisplaySettingsChanged += OnDisplaySettingsChanged;

        _timer = new System.Windows.Forms.Timer { Interval = 750 };
        _timer.Tick += (_, _) => Tick();
        _timer.Start();

        // Save once on startup so the config file exists with defaults.
        _settings.Save();
        Tick();
    }

    private static Icon LoadAppIcon()
    {
        try
        {
            var exePath = Environment.ProcessPath;
            if (!string.IsNullOrWhiteSpace(exePath))
            {
                var extracted = Icon.ExtractAssociatedIcon(exePath);
                if (extracted != null)
                    return extracted;
            }
        }
        catch
        {
            // Fall back to default system icon.
        }

        return SystemIcons.Application;
    }

    private void OnDisplaySettingsChanged(object? sender, EventArgs e)
    {
        _lastScreenSignature = string.Empty;
        if (_isDimmed)
        {
            HideOverlays();
            ShowOverlays();
        }
    }

    private void Tick()
    {
        if (!_settings.Enabled)
        {
            SetStatus("Status: Paused");
            if (_isDimmed) HideOverlays();
            return;
        }

        bool shouldDim = false;
        string processName = string.Empty;
        try
        {
            shouldDim = _detector.IsForegroundAppFullscreenOnPrimary(_settings, out processName);
        }
        catch
        {
            shouldDim = false;
        }

        _lastForegroundProcess = processName;
        _lastForegroundFullscreen = IsForegroundFullscreenOnPrimaryRaw();

        if (shouldDim)
        {
            var name = string.IsNullOrWhiteSpace(processName) ? "app" : processName;
            SetStatus($"Status: Game detected ({name}) - dimming other screens");
            if (!_isDimmed) ShowOverlays();
            else EnsureOverlaysMatchScreens();
        }
        else
        {
            if (_lastForegroundFullscreen && !string.IsNullOrWhiteSpace(processName))
                SetStatus($"Status: Watching (fullscreen ignored: {processName})");
            else
                SetStatus("Status: Watching");
            if (_isDimmed) HideOverlays();
        }
    }

    private bool IsForegroundFullscreenOnPrimaryRaw()
    {
        // Raw fullscreen check (ignores block/allow lists) for better status/menu behavior.
        try
        {
            var hwnd = NativeMethods.GetForegroundWindow();
            if (hwnd == IntPtr.Zero) return false;
            if (hwnd == NativeMethods.GetDesktopWindow() || hwnd == NativeMethods.GetShellWindow()) return false;
            var className = NativeMethods.GetClassName(hwnd);
            if (string.IsNullOrWhiteSpace(className)) return false;
            var monitor = NativeMethods.MonitorFromWindow(hwnd, NativeMethods.MONITOR_DEFAULTTONULL);
            if (monitor == IntPtr.Zero) return false;
            var mi = new NativeMethods.MONITORINFOEX();
            mi.cbSize = System.Runtime.InteropServices.Marshal.SizeOf<NativeMethods.MONITORINFOEX>();
            if (!NativeMethods.GetMonitorInfo(monitor, ref mi)) return false;
            if ((mi.dwFlags & NativeMethods.MONITORINFOF_PRIMARY) == 0) return false;
            if (!NativeMethods.GetWindowRect(hwnd, out var rect)) return false;
            var mr = mi.rcMonitor;
            const int tolerance = 2;
            return rect.Left <= mr.Left + tolerance &&
                   rect.Top <= mr.Top + tolerance &&
                   rect.Right >= mr.Right - tolerance &&
                   rect.Bottom >= mr.Bottom - tolerance;
        }
        catch
        {
            return false;
        }
    }

    private static string ScreenSignature()
    {
        var screens = Screen.AllScreens
            .OrderBy(s => s.DeviceName, StringComparer.OrdinalIgnoreCase)
            .Select(s => $"{s.DeviceName}|{s.Bounds.X},{s.Bounds.Y},{s.Bounds.Width},{s.Bounds.Height}|{s.Primary}");
        return string.Join(";", screens);
    }

    private void EnsureOverlaysMatchScreens()
    {
        var sig = ScreenSignature();
        if (sig == _lastScreenSignature) return;
        HideOverlays();
        ShowOverlays();
    }

    private void ShowOverlays()
    {
        HideOverlays();

        var screens = Screen.AllScreens.Where(s => !s.Primary).ToArray();
        _lastScreenSignature = ScreenSignature();

        foreach (var screen in screens)
        {
            var overlay = new DimOverlayForm(screen, _settings.DimPercent);
            _overlays.Add(overlay);
            overlay.Show();
        }

        _isDimmed = _overlays.Count > 0;

        if (_overlays.Count == 0)
        {
            _isDimmed = false;
            SetStatus("Status: Game detected (no other screens to dim)");
        }
    }

    private void HideOverlays()
    {
        foreach (var overlay in _overlays)
        {
            try
            {
                overlay.Close();
                overlay.Dispose();
            }
            catch { }
        }
        _overlays.Clear();
        _isDimmed = false;
    }

    private void SetDimLevel(int level)
    {
        _settings.DimPercent = Math.Clamp(level, 10, 95);
        foreach (var (value, item) in _dimLevelItems)
            item.Checked = value == _settings.DimPercent;

        foreach (var overlay in _overlays)
            overlay.SetDimPercent(_settings.DimPercent);

        _settings.Save();
    }

    private void ToggleEnabled(object? sender, EventArgs e)
    {
        _settings.Enabled = !_settings.Enabled;
        _enabledItem.Checked = _settings.Enabled;
        _settings.Save();
        if (!_settings.Enabled && _isDimmed) HideOverlays();
        Tick();
    }

    private void ToggleStartup(object? sender, EventArgs e)
    {
        try
        {
            var enable = !StartupManager.IsEnabled();
            StartupManager.SetEnabled(enable);
            _startupItem.Checked = StartupManager.IsEnabled();
        }
        catch (Exception ex)
        {
            MessageBox.Show(
                "Could not update Windows startup setting.\n\n" + ex.Message,
                "Game Focus Dimmer",
                MessageBoxButtons.OK,
                MessageBoxIcon.Error);
            _startupItem.Checked = StartupManager.IsEnabled();
        }
    }

    private void SetMode(string mode)
    {
        _settings.Mode = mode;
        _settings.Normalize();
        _modeBlocklistItem.Checked = _settings.Mode == "blocklist";
        _modeAllowlistItem.Checked = _settings.Mode == "allowlist";
        _settings.Save();
        Tick();
    }

    private void AddCurrentAppToList(object? sender, EventArgs e)
    {
        var name = _lastForegroundProcess;
        if (string.IsNullOrWhiteSpace(name))
        {
            MessageBox.Show("No foreground app process was detected yet. Focus the app first, then try again.", "Game Focus Dimmer",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }

        if (_settings.Mode == "allowlist")
        {
            if (!_settings.Allowlist.Contains(name, StringComparer.OrdinalIgnoreCase))
                _settings.Allowlist.Add(name);
            _settings.Normalize();
            _settings.Save();
            MessageBox.Show($"Added '{name}' to the allowlist.\n\nThe app will dim other screens only for fullscreen apps on the allowlist.", "Game Focus Dimmer",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
        else
        {
            // In blocklist mode, this action is most useful for excluding the current fullscreen app.
            if (!_settings.Blocklist.Contains(name, StringComparer.OrdinalIgnoreCase))
                _settings.Blocklist.Add(name);
            _settings.Normalize();
            _settings.Save();
            MessageBox.Show($"Added '{name}' to the blocklist (excluded).\n\nThis fullscreen app will no longer trigger dimming.", "Game Focus Dimmer",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
        }

        Tick();
    }

    private void ReloadSettings()
    {
        try
        {
            var fresh = AppSettings.Load();
            _settings.Enabled = fresh.Enabled;
            _settings.DimPercent = fresh.DimPercent;
            _settings.Mode = fresh.Mode;
            _settings.Blocklist = fresh.Blocklist;
            _settings.Allowlist = fresh.Allowlist;
            _settings.Normalize();

            _enabledItem.Checked = _settings.Enabled;
            _modeBlocklistItem.Checked = _settings.Mode == "blocklist";
            _modeAllowlistItem.Checked = _settings.Mode == "allowlist";
            foreach (var (value, item) in _dimLevelItems)
                item.Checked = value == _settings.DimPercent;
            foreach (var overlay in _overlays)
                overlay.SetDimPercent(_settings.DimPercent);

            SetStatus("Status: Settings reloaded");
        }
        catch
        {
            // Ignore reload errors; keep current in-memory settings.
        }

        Tick();
    }

    private void OpenConfigFolder()
    {
        try
        {
            Directory.CreateDirectory(AppSettings.ConfigDir);
            _settings.Save();
            Process.Start(new ProcessStartInfo
            {
                FileName = AppSettings.ConfigDir,
                UseShellExecute = true
            });
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Could not open config folder:\n{ex.Message}\n\nPath:\n{AppSettings.ConfigDir}", "Game Focus Dimmer",
                MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
    }

    private void SetStatus(string text)
    {
        if (_statusItem.Text != text)
            _statusItem.Text = text;

        // Tray icon tooltip has a short length limit; keep it compact.
        var tip = text.Replace("Status: ", "", StringComparison.Ordinal);
        if (tip.Length > 63) tip = tip[..63];
        _notifyIcon.Text = tip;
    }

    private void ShowAbout(object? sender, EventArgs e)
    {
        MessageBox.Show(
            "Game Focus Dimmer\n\n" +
            "Dims secondary monitors when a fullscreen app is detected on the primary monitor.\n\n" +
            "To avoid browsers/fullscreen videos triggering it, the app uses a process-name filter:\n" +
            "- Blocklist mode (default): dim fullscreen apps EXCEPT common browsers/media apps.\n" +
            "- Allowlist mode: dim fullscreen apps ONLY if you add them to the allowlist.\n\n" +
            "Tray menu actions:\n" +
            "- 'Add current fullscreen app to list' adds the last detected foreground app to the active list.\n" +
            "- 'Start with Windows' toggles automatic startup.\n" +
            "- 'Open config folder' opens settings.json for manual editing.\n\n" +
            $"Config file:\n{AppSettings.ConfigPath}",
            "Game Focus Dimmer",
            MessageBoxButtons.OK,
            MessageBoxIcon.Information);
    }

    private void Exit(object? sender, EventArgs e)
    {
        _timer.Stop();
        SystemEvents.DisplaySettingsChanged -= OnDisplaySettingsChanged;
        HideOverlays();
        _notifyIcon.Visible = false;
        _notifyIcon.Dispose();
        Application.Exit();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _timer.Dispose();
            _notifyIcon.Dispose();
            _appIcon.Dispose();
        }
        base.Dispose(disposing);
    }
}
