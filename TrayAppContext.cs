using Microsoft.Win32;
using System.ComponentModel;
using System.Diagnostics;

namespace GameFocusDimmer;

internal sealed class TrayAppContext : ApplicationContext
{
    private readonly NotifyIcon _notifyIcon;
    private readonly System.Windows.Forms.Timer _timer;
    private readonly FullscreenDetector _detector = new();
    private readonly List<DimOverlayForm> _overlays = [];
    private readonly UpdateChecker _updateChecker = new();

    private readonly ToolStripMenuItem _enabledItem;
    private readonly ToolStripMenuItem _startupItem;
    private readonly ToolStripMenuItem _statusItem;
    private readonly ToolStripMenuItem _modeBlocklistItem;
    private readonly ToolStripMenuItem _modeAllowlistItem;
    private readonly ToolStripMenuItem _addCurrentAppItem;
    private readonly ToolStripMenuItem _openConfigItem;
    private readonly ToolStripMenuItem _promptItem;
    private readonly ToolStripMenuItem _notifyItem;
    private readonly ToolStripMenuItem _pauseRecordingItem;
    private readonly ToolStripMenuItem _hotkeyItem;
    private readonly Dictionary<int, ToolStripMenuItem> _dimLevelItems = [];

    private readonly Icon _iconWatching;
    private readonly Icon _iconDimming;
    private readonly Icon _iconPaused;

    private AppSettings _settings;
    private HotkeyWindow? _hotkeyWindow;
    private HotkeySetting _activeHotkey = HotkeySetting.Default();
    private bool _isDimmed;
    private string _activeDimProcess = string.Empty;
    private string _lastScreenSignature = string.Empty;
    private FullscreenDetectionResult _lastDetection = new();
    private DateTime? _candidateSinceUtc;
    private string _candidateProcess = string.Empty;
    private DateTime? _lostSinceUtc;
    private string _lostProcess = string.Empty;
    private readonly HashSet<string> _promptedProcesses = new(StringComparer.OrdinalIgnoreCase);
    private bool _autoPausedByRecordingApps;

    public TrayAppContext()
    {
        _settings = AppSettings.Load();
        _iconWatching = LoadIconFile("tray-watching.ico");
        _iconDimming = LoadIconFile("tray-dimming.ico");
        _iconPaused = LoadIconFile("tray-paused.ico");

        StartupManager.UpdatePathIfEnabled();

        _statusItem = new ToolStripMenuItem("Status: Watching") { Enabled = false };
        _enabledItem = new ToolStripMenuItem("Enabled", null, ToggleEnabled) { Checked = _settings.Enabled };
        _startupItem = new ToolStripMenuItem("Start with Windows", null, ToggleStartup) { Checked = StartupManager.IsEnabled() };
        _promptItem = new ToolStripMenuItem("Prompt for unknown fullscreen apps", null, (_, _) => TogglePrompt()) { Checked = _settings.PromptForUnknownApps };
        _notifyItem = new ToolStripMenuItem("Show notifications", null, (_, _) => ToggleNotifications()) { Checked = _settings.ShowNotifications };
        _pauseRecordingItem = new ToolStripMenuItem("Pause while recording/streaming", null, (_, _) => TogglePauseRecording()) { Checked = _settings.PauseWhenAutoPauseAppsRunning };
        _hotkeyItem = new ToolStripMenuItem("Hotkey: Ctrl+Alt+D (toggle)", null, (_, _) => OpenSettings());

        var dimMenu = new ToolStripMenuItem("Dim level");
        foreach (var level in new[] { 50, 60, 70, 80, 90 })
        {
            var item = new ToolStripMenuItem($"{level}%", null, (_, _) => SetDimLevel(level)) { Checked = level == _settings.DimPercent };
            _dimLevelItems[level] = item;
            dimMenu.DropDownItems.Add(item);
        }

        _modeBlocklistItem = new ToolStripMenuItem("Blocklist mode (ignore browsers/media)", null, (_, _) => SetMode("blocklist")) { Checked = _settings.Mode == "blocklist" };
        _modeAllowlistItem = new ToolStripMenuItem("Allowlist mode (only listed apps)", null, (_, _) => SetMode("allowlist")) { Checked = _settings.Mode == "allowlist" };
        var modeMenu = new ToolStripMenuItem("Detection mode");
        modeMenu.DropDownItems.Add(_modeBlocklistItem);
        modeMenu.DropDownItems.Add(_modeAllowlistItem);

        var advancedMenu = new ToolStripMenuItem("Advanced");
        advancedMenu.DropDownItems.Add(_promptItem);
        advancedMenu.DropDownItems.Add(_notifyItem);
        advancedMenu.DropDownItems.Add(_pauseRecordingItem);

        _addCurrentAppItem = new ToolStripMenuItem("Set rule for last detected fullscreen app", null, AddCurrentAppRule);
        _openConfigItem = new ToolStripMenuItem("Open config folder", null, (_, _) => OpenConfigFolder());

        var menu = new ContextMenuStrip();
        menu.Items.Add(_statusItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Settings...", null, (_, _) => OpenSettings());
        menu.Items.Add(_enabledItem);
        menu.Items.Add(_startupItem);
        menu.Items.Add(_hotkeyItem);
        menu.Items.Add(dimMenu);
        menu.Items.Add(modeMenu);
        menu.Items.Add(advancedMenu);
        menu.Items.Add(_addCurrentAppItem);
        menu.Items.Add(_openConfigItem);
        menu.Items.Add("Import settings...", null, (_, _) => ImportSettings());
        menu.Items.Add("Export settings...", null, (_, _) => ExportSettings());
        menu.Items.Add("Check for updates", null, (_, _) => _ = CheckForUpdatesAsync(force: true));
        menu.Items.Add("Reload settings", null, (_, _) => ReloadSettings());
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("About", null, ShowAbout);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Exit", null, Exit);
        menu.Opening += MenuOpening;

        _notifyIcon = new NotifyIcon
        {
            Icon = _iconWatching,
            Visible = true,
            Text = "Game Focus Dimmer",
            ContextMenuStrip = menu
        };
        _notifyIcon.DoubleClick += (_, _) => ToggleEnabled(_notifyIcon, EventArgs.Empty);
        _notifyIcon.BalloonTipClicked += (_, _) => OpenSettings();

        SystemEvents.DisplaySettingsChanged += OnDisplaySettingsChanged;

        _timer = new System.Windows.Forms.Timer { Interval = Math.Clamp(_settings.PollIntervalMs, 200, 2000) };
        _timer.Tick += (_, _) => Tick();
        _timer.Start();

        RegisterHotkey();
        _settings.Save();
        if (!_settings.FirstRunCompleted)
            ShowFirstRun();
        _ = CheckForUpdatesAsync(force: false);
        Tick();
    }

    private void ShowFirstRun()
    {
        var result = MessageBox.Show(
            "Welcome to Game Focus Dimmer.\n\n" +
            "Choose how fullscreen apps are detected:\n\n" +
            "YES = Strict games-only mode (allowlist). Only apps you explicitly allow will dim other monitors.\n\n" +
            "NO = Auto mode (blocklist). Browsers/media are ignored, most other fullscreen apps dim.\n\n" +
            "You can change this later in Settings.",
            "First-run setup",
            MessageBoxButtons.YesNoCancel,
            MessageBoxIcon.Question);

        if (result == DialogResult.Cancel) return;
        _settings.Mode = result == DialogResult.Yes ? "allowlist" : "blocklist";
        _settings.FirstRunCompleted = true;
        _settings.Save();
        RefreshMenuChecks();
    }

    private void RegisterHotkey()
    {
        _hotkeyWindow?.Dispose();
        _hotkeyWindow = null;

        if (!_settings.HotkeyEnabled) return;
        if (!HotkeySetting.TryParse(_settings.Hotkey, out var hk, out _)) return;
        _activeHotkey = hk!;

        try
        {
            var window = new HotkeyWindow(ToggleEnabledFromHotkey);
            if (window.Register(_activeHotkey, out _))
            {
                _hotkeyWindow = window;
            }
            else
            {
                window.Dispose();
            }
        }
        catch { }
    }

    private void ToggleEnabledFromHotkey()
    {
        if (_notifyIcon.ContextMenuStrip?.InvokeRequired == true)
        {
            _notifyIcon.ContextMenuStrip.Invoke(ToggleEnabledFromHotkey);
            return;
        }
        ToggleEnabled(this, EventArgs.Empty);
        ShowBalloon(_settings.Enabled ? "Game Focus Dimmer enabled" : "Game Focus Dimmer paused");
    }

    private static Icon LoadIconFile(string fileName)
    {
        try
        {
            var resourceName = $"GameFocusDimmer.{fileName}";
            using var stream = typeof(TrayAppContext).Assembly.GetManifestResourceStream(resourceName);
            if (stream != null)
                return new Icon(stream);
        }
        catch { }

        try
        {
            var path = Path.Combine(AppContext.BaseDirectory, fileName);
            if (File.Exists(path))
                return new Icon(path);
        }
        catch { }

        return SystemIcons.Application;
    }

    private void OnDisplaySettingsChanged(object? sender, EventArgs e)
    {
        _lastScreenSignature = string.Empty;
        EnsureOverlaysMatchScreens(force: true);
    }

    private void Tick()
    {
        bool autoPaused = IsAutoPauseAppRunning();
        if (autoPaused != _autoPausedByRecordingApps)
        {
            _autoPausedByRecordingApps = autoPaused;
            ShowBalloon(autoPaused ? "Paused because a recording/streaming app is running" : "Resumed after recording/streaming app exited");
        }

        if (!_settings.Enabled || autoPaused)
        {
            SetStatus(autoPaused ? "Status: Paused (recording/streaming)" : "Status: Paused", _iconPaused);
            if (_isDimmed) HideOverlays();
            _candidateSinceUtc = null;
            _candidateProcess = string.Empty;
            _lostSinceUtc = null;
            _lostProcess = string.Empty;
            return;
        }

        FullscreenDetectionResult detection;
        try { detection = _detector.EvaluateForeground(_settings); }
        catch { detection = new FullscreenDetectionResult { Reason = "Detection error" }; }
        _lastDetection = detection;

        if (detection.ShouldDim)
        {
            // Once dimming is active for this same app, keep it active. Re-running the
            // trigger delay every tick caused a dim/undim pulse.
            bool alreadyDimmingForThisApp =
                !string.IsNullOrWhiteSpace(_activeDimProcess) &&
                string.Equals(_activeDimProcess, detection.ProcessName, StringComparison.OrdinalIgnoreCase);

            if (!alreadyDimmingForThisApp)
            {
                bool stable = IsCandidateStable(detection.ProcessName);
                if (!stable)
                {
                    SetStatus($"Status: Detected {detection.ProcessName} - waiting...", _iconWatching);
                    if (_isDimmed) HideOverlays();
                    return;
                }
            }

            _candidateSinceUtc = null;
            _candidateProcess = string.Empty;
            _lostSinceUtc = null;
            _lostProcess = string.Empty;

            MaybePromptForApp(detection);

            var name = string.IsNullOrWhiteSpace(detection.ProcessName) ? "app" : detection.ProcessName;
            SetStatus($"Status: Game detected ({name}) - dimming other screens", _iconDimming);
            ShowOverlays(detection.ProcessName);
            EnsureOverlaysMatchScreens();
        }
        else
        {
            // Debounce brief fullscreen loss (alt-tab, game transition, overlay flicker).
            if (!string.IsNullOrWhiteSpace(_activeDimProcess) && _settings.TriggerDelayMs > 0)
            {
                if (!string.Equals(_lostProcess, _activeDimProcess, StringComparison.OrdinalIgnoreCase))
                {
                    _lostProcess = _activeDimProcess;
                    _lostSinceUtc = DateTime.UtcNow;
                }

                if (_lostSinceUtc.HasValue &&
                    DateTime.UtcNow - _lostSinceUtc.Value < TimeSpan.FromMilliseconds(_settings.TriggerDelayMs))
                {
                    SetStatus($"Status: Fullscreen lost - holding dim ({_activeDimProcess})", _iconDimming);
                    return;
                }
            }

            _lostSinceUtc = null;
            _lostProcess = string.Empty;
            _candidateSinceUtc = null;
            _candidateProcess = string.Empty;
            var name = string.IsNullOrWhiteSpace(detection.ProcessName) ? "" : $" ({detection.ProcessName})";

            if (detection.IsFullscreenOnPrimary)
            {
                if (detection.MatchedRuleAction == AppRuleAction.NeverDim)
                    SetStatus($"Status: Watching (app set to never dim{name})", _iconWatching);
                else
                    SetStatus($"Status: Watching (fullscreen ignored{name})", _iconWatching);
            }
            else
            {
                SetStatus("Status: Watching", _iconWatching);
            }

            if (_isDimmed) HideOverlays();
        }
    }

    private bool IsCandidateStable(string processName)
    {
        if (_settings.TriggerDelayMs <= 0) return true;
        if (!string.Equals(_candidateProcess, processName, StringComparison.OrdinalIgnoreCase))
        {
            _candidateProcess = processName ?? string.Empty;
            _candidateSinceUtc = DateTime.UtcNow;
            return false;
        }
        return _candidateSinceUtc.HasValue && DateTime.UtcNow - _candidateSinceUtc.Value >= TimeSpan.FromMilliseconds(_settings.TriggerDelayMs);
    }

    private void MaybePromptForApp(FullscreenDetectionResult detection)
    {
        if (!_settings.PromptForUnknownApps) return;
        if (string.IsNullOrWhiteSpace(detection.ProcessName)) return;
        if (_promptedProcesses.Contains(detection.ProcessName)) return;
        if (_settings.FindRule(detection.ProcessName) != null) return;
        if (_settings.Mode == "allowlist" && _settings.Allowlist.Contains(detection.ProcessName, StringComparer.OrdinalIgnoreCase)) return;
        if (_settings.Mode == "blocklist" && !_settings.Blocklist.Contains(detection.ProcessName, StringComparer.OrdinalIgnoreCase)) return;

        _promptedProcesses.Add(detection.ProcessName);
        var dialog = new AppRuleDialog(
            detection.ProcessName,
            detection.WindowTitle,
            _settings.GetOrCreateRule(detection.ProcessName),
            EffectiveGlobalDimPercent(),
            _settings.Mode);
        if (dialog.ShowDialog() == DialogResult.OK)
        {
            _settings.SetRule(detection.ProcessName, dialog.SelectedAction, dialog.SelectedDimPercent);
            var rule = _settings.FindRule(detection.ProcessName);
            if (rule != null) rule.Notes = dialog.Notes;
            _settings.Save();
            ShowBalloon($"Saved rule for {detection.ProcessName}");
            RefreshMenuChecks();
        }
    }

    private int EffectiveGlobalDimPercent() => _settings.DimPercent;

    private bool IsAutoPauseAppRunning()
    {
        if (!_settings.PauseWhenAutoPauseAppsRunning) return false;
        foreach (var name in _settings.AutoPauseProcesses)
        {
            try
            {
                if (Process.GetProcessesByName(name).Length > 0) return true;
            }
            catch { }
        }
        return false;
    }

    private static string ScreenSignature()
    {
        var screens = Screen.AllScreens
            .OrderBy(s => s.DeviceName, StringComparer.OrdinalIgnoreCase)
            .Select(s => $"{s.DeviceName}|{s.Bounds.X},{s.Bounds.Y},{s.Bounds.Width},{s.Bounds.Height}|{s.Primary}");
        return string.Join(";", screens);
    }

    private void EnsureOverlaysMatchScreens(bool force = false)
    {
        var sig = ScreenSignature();
        if (!force && sig == _lastScreenSignature) return;
        HideOverlays();
        if (_lastDetection.ShouldDim && _settings.Enabled && !_autoPausedByRecordingApps)
            ShowOverlays(_lastDetection.ProcessName);
    }

    private void ShowOverlays(string processName)
    {
        _activeDimProcess = processName ?? string.Empty;
        _lastScreenSignature = ScreenSignature();

        var eligible = Screen.AllScreens
            .Where(s => !s.Primary)
            .Where(s => _settings.IsMonitorEnabled(s.DeviceName))
            .ToArray();

        if (_overlays.Count == 0)
        {
            foreach (var screen in eligible)
            {
                var dim = _settings.GetDimPercentForMonitor(screen.DeviceName, processName);
                var overlay = new DimOverlayForm(screen, dim);
                _overlays.Add(overlay);
                overlay.Show();
                overlay.FadeTo(dim, _settings.FadeDurationMs);
            }
        }
        else
        {
            foreach (var overlay in _overlays)
            {
                var dim = _settings.GetDimPercentForMonitor(overlay.TargetScreen.DeviceName, processName);
                overlay.FadeTo(dim, _settings.FadeDurationMs);
            }
        }

        _isDimmed = _overlays.Count > 0;
        if (!_isDimmed) SetStatus("Status: Game detected (no eligible secondary screens)", _iconDimming);
    }

    private void HideOverlays()
    {
        if (_overlays.Count == 0)
        {
            _isDimmed = false;
            _activeDimProcess = string.Empty;
            _lostSinceUtc = null;
            _lostProcess = string.Empty;
            return;
        }

        var overlays = _overlays.ToList();
        _overlays.Clear();
        _isDimmed = false;
        _activeDimProcess = string.Empty;
        _lostSinceUtc = null;
        _lostProcess = string.Empty;

        int remaining = overlays.Count;
        if (remaining == 0) return;

        foreach (var overlay in overlays)
        {
            overlay.FadeOut(_settings.FadeDurationMs, () =>
            {
                try
                {
                    if (!_overlays.Contains(overlay))
                    {
                        overlay.Close();
                        overlay.Dispose();
                    }
                }
                catch { }

                remaining--;
            });
        }
    }

    private void SetDimLevel(int level)
    {
        _settings.DimPercent = Math.Clamp(level, 10, 95);
        foreach (var (value, item) in _dimLevelItems) item.Checked = value == _settings.DimPercent;
        foreach (var overlay in _overlays)
            overlay.FadeTo(_settings.GetDimPercentForMonitor(overlay.TargetScreen.DeviceName, _lastDetection.ProcessName), _settings.FadeDurationMs);
        _settings.Save();
    }

    private void ToggleEnabled(object? sender, EventArgs e)
    {
        _settings.Enabled = !_settings.Enabled;
        _enabledItem.Checked = _settings.Enabled;
        _settings.Save();
        if (!_settings.Enabled && _isDimmed) HideOverlays();
        RefreshMenuChecks();
        Tick();
    }

    private void ToggleStartup(object? sender, EventArgs e)
    {
        try
        {
            StartupManager.SetEnabled(!StartupManager.IsEnabled());
            _startupItem.Checked = StartupManager.IsEnabled();
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Could not update Windows startup setting.\n\n{ex.Message}", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Error);
            _startupItem.Checked = StartupManager.IsEnabled();
        }
    }

    private void TogglePrompt()
    {
        _settings.PromptForUnknownApps = !_settings.PromptForUnknownApps;
        _promptItem.Checked = _settings.PromptForUnknownApps;
        _settings.Save();
    }

    private void ToggleNotifications()
    {
        _settings.ShowNotifications = !_settings.ShowNotifications;
        _notifyItem.Checked = _settings.ShowNotifications;
        _settings.Save();
    }

    private void TogglePauseRecording()
    {
        _settings.PauseWhenAutoPauseAppsRunning = !_settings.PauseWhenAutoPauseAppsRunning;
        _pauseRecordingItem.Checked = _settings.PauseWhenAutoPauseAppsRunning;
        _settings.Save();
        Tick();
    }

    private void SetMode(string mode)
    {
        _settings.Mode = mode;
        _settings.Normalize();
        _settings.Save();
        RefreshMenuChecks();
        Tick();
    }

    private void AddCurrentAppRule(object? sender, EventArgs e)
    {
        var proc = _lastDetection.ProcessName;
        if (string.IsNullOrWhiteSpace(proc))
        {
            MessageBox.Show("No fullscreen app detected yet. Focus a game, wait for detection, then try again.", "Game Focus Dimmer",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }

        var existing = _settings.GetOrCreateRule(proc);
        var dialog = new AppRuleDialog(proc, _lastDetection.WindowTitle, existing, EffectiveGlobalDimPercent(), _settings.Mode);
        if (dialog.ShowDialog() == DialogResult.OK)
        {
            _settings.SetRule(proc, dialog.SelectedAction, dialog.SelectedDimPercent);
            var rule = _settings.FindRule(proc);
            if (rule != null) rule.Notes = dialog.Notes;
            _settings.Save();
            RefreshMenuChecks();
            Tick();
        }
    }

    private void ImportSettings()
    {
        using var dialog = new OpenFileDialog { Filter = AppSettings.ExportFilter, Title = "Import Game Focus Dimmer settings" };
        if (dialog.ShowDialog() != DialogResult.OK) return;
        var loaded = AppSettings.TryLoadFromFile(dialog.FileName);
        if (loaded == null)
        {
            MessageBox.Show("Could not import that settings file.", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return;
        }
        if (MessageBox.Show("Import settings and overwrite current settings?", "Game Focus Dimmer", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
        ApplySettings(loaded);
        _settings.Save();
        ApplyRuntimeSettings();
        Tick();
    }

    private void ExportSettings()
    {
        using var dialog = new SaveFileDialog { Filter = AppSettings.ExportFilter, FileName = "game-focus-dimmer-settings.json", Title = "Export Game Focus Dimmer settings" };
        if (dialog.ShowDialog() != DialogResult.OK) return;
        if (!_settings.ExportToFile(dialog.FileName))
            MessageBox.Show("Could not export settings.", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Error);
    }

    private void ApplySettings(AppSettings loaded)
    {
        _settings.Enabled = loaded.Enabled;
        _settings.Mode = loaded.Mode;
        _settings.DimPercent = loaded.DimPercent;
        _settings.Blocklist = loaded.Blocklist;
        _settings.Allowlist = loaded.Allowlist;
        _settings.AppRules = loaded.AppRules;
        _settings.MonitorRules = loaded.MonitorRules;
        _settings.FullscreenCoveragePercent = loaded.FullscreenCoveragePercent;
        _settings.TriggerDelayMs = loaded.TriggerDelayMs;
        _settings.FadeDurationMs = loaded.FadeDurationMs;
        _settings.PollIntervalMs = loaded.PollIntervalMs;
        _settings.HotkeyEnabled = loaded.HotkeyEnabled;
        _settings.Hotkey = loaded.Hotkey;
        _settings.PromptForUnknownApps = loaded.PromptForUnknownApps;
        _settings.ShowNotifications = loaded.ShowNotifications;
        _settings.FirstRunCompleted = loaded.FirstRunCompleted;
        _settings.PauseWhenAutoPauseAppsRunning = loaded.PauseWhenAutoPauseAppsRunning;
        _settings.AutoPauseProcesses = loaded.AutoPauseProcesses;
        _settings.Normalize();
    }

    private void ReloadSettings()
    {
        var fresh = AppSettings.Load();
        ApplySettings(fresh);
        ApplyRuntimeSettings();
        Tick();
    }

    private void ApplyRuntimeSettings()
    {
        _timer.Interval = Math.Clamp(_settings.PollIntervalMs, 200, 2000);
        RegisterHotkey();
        RefreshMenuChecks();
    }

    private void RefreshMenuChecks()
    {
        _enabledItem.Checked = _settings.Enabled;
        _startupItem.Checked = StartupManager.IsEnabled();
        _modeBlocklistItem.Checked = _settings.Mode == "blocklist";
        _modeAllowlistItem.Checked = _settings.Mode == "allowlist";
        _promptItem.Checked = _settings.PromptForUnknownApps;
        _notifyItem.Checked = _settings.ShowNotifications;
        _pauseRecordingItem.Checked = _settings.PauseWhenAutoPauseAppsRunning;
        _hotkeyItem.Text = $"Hotkey: {(_settings.HotkeyEnabled ? _settings.Hotkey : "disabled")} (toggle)";
        foreach (var (value, item) in _dimLevelItems) item.Checked = value == _settings.DimPercent;
    }

    private void MenuOpening(object? sender, CancelEventArgs e)
    {
        RefreshMenuChecks();
        _addCurrentAppItem.Enabled = !string.IsNullOrWhiteSpace(_lastDetection.ProcessName);
    }

    private void OpenSettings()
    {
        using var form = new SettingsForm(_settings, () =>
        {
            ApplyRuntimeSettings();
            EnsureOverlaysMatchScreens(force: true);
            Tick();
        });
        form.ShowDialog();
    }

    private void OpenConfigFolder()
    {
        try
        {
            Directory.CreateDirectory(AppSettings.ConfigDir);
            _settings.Save();
            Process.Start(new ProcessStartInfo { FileName = AppSettings.ConfigDir, UseShellExecute = true });
        }
        catch (Exception ex)
        {
            MessageBox.Show($"Could not open config folder:\n{ex.Message}", "Game Focus Dimmer", MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
    }

    private async Task CheckForUpdatesAsync(bool force)
    {
        await _updateChecker.CheckAsync(_settings, force, text => SetStatus(text, _iconWatching));
    }

    private void ShowBalloon(string text)
    {
        if (!_settings.ShowNotifications) return;
        try
        {
            _notifyIcon.ShowBalloonTip(3000, "Game Focus Dimmer", text, ToolTipIcon.Info);
        }
        catch { }
    }

    private void SetStatus(string text, Icon icon)
    {
        if (_statusItem.Text != text) _statusItem.Text = text;
        _notifyIcon.Icon = icon;
        var tip = text.Replace("Status: ", "", StringComparison.Ordinal);
        if (tip.Length > 63) tip = tip[..63];
        _notifyIcon.Text = tip;
    }

    private void ShowAbout(object? sender, EventArgs e)
    {
        MessageBox.Show(
            "Game Focus Dimmer\n\n" +
            "Dims secondary monitors when a fullscreen app is detected on the primary monitor.\n\n" +
            "Features:\n" +
            "- Per-app rules and per-monitor dim levels\n" +
            "- Borderless-fullscreen coverage threshold\n" +
            "- Trigger delay and fade transitions\n" +
            "- Toggle hotkey, tray status icons, first-run setup\n" +
            "- Auto-pause while recording/streaming apps run\n" +
            "- Settings UI, import/export, update checks\n" +
            "- Start with Windows toggle\n\n" +
            $"Config file:\n{AppSettings.ConfigPath}",
            "Game Focus Dimmer",
            MessageBoxButtons.OK,
            MessageBoxIcon.Information);
    }

    private void Exit(object? sender, EventArgs e)
    {
        _timer.Stop();
        SystemEvents.DisplaySettingsChanged -= OnDisplaySettingsChanged;
        _hotkeyWindow?.Dispose();
        foreach (var overlay in _overlays) { try { overlay.Close(); overlay.Dispose(); } catch { } }
        _overlays.Clear();
        _notifyIcon.Visible = false;
        _notifyIcon.Dispose();
        Application.Exit();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _timer.Dispose();
            _hotkeyWindow?.Dispose();
            _notifyIcon.Dispose();
            _iconWatching.Dispose();
            _iconDimming.Dispose();
            _iconPaused.Dispose();
        }
        base.Dispose(disposing);
    }
}
