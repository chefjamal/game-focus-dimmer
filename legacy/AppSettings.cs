using System.Text.Json;
using System.Text.Json.Serialization;

namespace GameFocusDimmer;

internal enum AppRuleAction
{
    Default = 0,
    AlwaysDim = 1,
    NeverDim = 2
}

internal sealed class AppRule
{
    public string ProcessName { get; set; } = string.Empty;
    public AppRuleAction Action { get; set; } = AppRuleAction.Default;
    public int? DimPercent { get; set; } // null = use global/per-monitor default
    public string? Notes { get; set; }
}

internal sealed class MonitorRule
{
    public string DeviceName { get; set; } = string.Empty; // e.g. \\.\DISPLAY2
    public bool Enabled { get; set; } = true;
    public int? DimPercent { get; set; } // null = use global
}

internal sealed class AppSettings
{
    public int ConfigVersion { get; set; } = 2;
    public bool Enabled { get; set; } = true;
    public int DimPercent { get; set; } = 70;

    // "blocklist" = dim fullscreen apps except listed process names.
    // "allowlist" = dim fullscreen apps only when process name is listed.
    public string Mode { get; set; } = "blocklist";

    public List<string> Blocklist { get; set; } = new(DefaultBlocklist);
    public List<string> Allowlist { get; set; } = new();

    // New features
    public List<AppRule> AppRules { get; set; } = new();
    public List<MonitorRule> MonitorRules { get; set; } = new();

    public int FullscreenCoveragePercent { get; set; } = 98; // borderless/fullscreen coverage threshold
    public int TriggerDelayMs { get; set; } = 1200;           // anti-flicker delay before dimming
    public int FadeDurationMs { get; set; } = 250;             // fade in/out duration
    public int PollIntervalMs { get; set; } = 500;

    public bool HotkeyEnabled { get; set; } = true;
    public string Hotkey { get; set; } = "Ctrl+Alt+D";

    public bool PromptForUnknownApps { get; set; } = true;
    public bool ShowNotifications { get; set; } = true;
    public bool FirstRunCompleted { get; set; } = false;
    public bool PauseWhenAutoPauseAppsRunning { get; set; } = true;
    public List<string> AutoPauseProcesses { get; set; } = new(DefaultAutoPauseProcesses);

    public DateTime? LastUpdateCheckUtc { get; set; }
    public string? LatestReleaseTagSeen { get; set; }

    public static readonly string[] DefaultBlocklist =
    [
        "chrome", "msedge", "firefox", "brave", "opera", "opera_gx", "vivaldi",
        "iexplore", "chromium", "msedgewebview2",
        "vlc", "mpv", "mpc-hc64", "mpc-hc", "wmplayer", "spotify",
        "telegram", "discord", "slack", "teams", "Zoom", "explorer",
        "Photos", "Microsoft.Photos", "Movies & TV", "ApplicationFrameHost"
    ];

    public static readonly string[] DefaultAutoPauseProcesses =
    [
        "obs64", "obs32", "obs"
    ];

    public static string ConfigDir =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "GameFocusDimmer");

    public static string ConfigPath => Path.Combine(ConfigDir, "settings.json");
    public static string ExportFilter => "JSON files (*.json)|*.json|All files (*.*)|*.*";

    public static AppSettings Load()
    {
        try
        {
            if (File.Exists(ConfigPath))
            {
                var json = File.ReadAllText(ConfigPath);
                var settings = JsonSerializer.Deserialize<AppSettings>(json, JsonOptions());
                if (settings != null)
                {
                    settings.Normalize();
                    return settings;
                }
            }
        }
        catch
        {
            // Fall back to defaults if config is corrupt.
        }

        var defaults = new AppSettings();
        defaults.Normalize();
        defaults.Save(); // create default config for discoverability
        return defaults;
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(ConfigDir);
            File.WriteAllText(ConfigPath, JsonSerializer.Serialize(this, JsonOptions()));
        }
        catch
        {
            // Best-effort persistence.
        }
    }

    public static AppSettings? TryLoadFromFile(string path)
    {
        try
        {
            var json = File.ReadAllText(path);
            var settings = JsonSerializer.Deserialize<AppSettings>(json, JsonOptions());
            if (settings == null) return null;
            settings.Normalize();
            return settings;
        }
        catch
        {
            return null;
        }
    }

    public bool ExportToFile(string path)
    {
        try
        {
            var clone = JsonSerializer.Deserialize<AppSettings>(JsonSerializer.Serialize(this, JsonOptions()), JsonOptions()) ?? new AppSettings();
            clone.Normalize();
            File.WriteAllText(path, JsonSerializer.Serialize(clone, JsonOptions()));
            return true;
        }
        catch
        {
            return false;
        }
    }

    public void Normalize()
    {
        ConfigVersion = Math.Max(2, ConfigVersion);
        DimPercent = Math.Clamp(DimPercent, 10, 95);
        Mode = string.Equals(Mode, "allowlist", StringComparison.OrdinalIgnoreCase) ? "allowlist" : "blocklist";
        FullscreenCoveragePercent = Math.Clamp(FullscreenCoveragePercent, 85, 100);
        TriggerDelayMs = Math.Clamp(TriggerDelayMs, 0, 10000);
        FadeDurationMs = Math.Clamp(FadeDurationMs, 0, 3000);
        PollIntervalMs = Math.Clamp(PollIntervalMs, 200, 2000);
        Hotkey = string.IsNullOrWhiteSpace(Hotkey) ? "Ctrl+Alt+D" : Hotkey.Trim();

        Blocklist = NormalizeNameList(Blocklist);
        Allowlist = NormalizeNameList(Allowlist);
        AutoPauseProcesses = NormalizeNameList(AutoPauseProcesses);
        if (PauseWhenAutoPauseAppsRunning && AutoPauseProcesses.Count == 0)
            AutoPauseProcesses = new List<string>(DefaultAutoPauseProcesses);

        // If blocklist is empty in blocklist mode, seed defaults so the user's reported issue stays fixed.
        if (Mode == "blocklist" && Blocklist.Count == 0)
            Blocklist = new List<string>(DefaultBlocklist);

        AppRules ??= new List<AppRule>();
        var normalizedRules = new List<AppRule>();
        foreach (var rule in AppRules)
        {
            if (rule == null || string.IsNullOrWhiteSpace(rule.ProcessName)) continue;
            rule.ProcessName = NormalizeProcessName(rule.ProcessName);
            if (string.IsNullOrWhiteSpace(rule.ProcessName)) continue;
            if (rule.DimPercent.HasValue) rule.DimPercent = Math.Clamp(rule.DimPercent.Value, 10, 95);
            rule.Notes = string.IsNullOrWhiteSpace(rule.Notes) ? null : rule.Notes.Trim();
            normalizedRules.Add(rule);
        }
        // Deduplicate by process name (last wins)
        AppRules = normalizedRules
            .GroupBy(r => r.ProcessName, StringComparer.OrdinalIgnoreCase)
            .Select(g => g.Last())
            .OrderBy(r => r.ProcessName, StringComparer.OrdinalIgnoreCase)
            .ToList();

        MonitorRules ??= new List<MonitorRule>();
        var normalizedMonitors = new List<MonitorRule>();
        foreach (var m in MonitorRules)
        {
            if (m == null || string.IsNullOrWhiteSpace(m.DeviceName)) continue;
            m.DeviceName = m.DeviceName.Trim();
            if (m.DimPercent.HasValue) m.DimPercent = Math.Clamp(m.DimPercent.Value, 10, 95);
            normalizedMonitors.Add(m);
        }
        MonitorRules = normalizedMonitors
            .GroupBy(m => m.DeviceName, StringComparer.OrdinalIgnoreCase)
            .Select(g => g.Last())
            .OrderBy(m => m.DeviceName, StringComparer.OrdinalIgnoreCase)
            .ToList();
    }

    public static string NormalizeProcessName(string name)
    {
        name = (name ?? string.Empty).Trim();
        if (name.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
            name = name[..^4];
        return name.Trim();
    }

    public AppRule GetOrCreateRule(string processName)
    {
        processName = NormalizeProcessName(processName);
        var existing = AppRules.FirstOrDefault(r => r.ProcessName.Equals(processName, StringComparison.OrdinalIgnoreCase));
        if (existing != null) return existing;
        existing = new AppRule { ProcessName = processName, Action = AppRuleAction.Default };
        AppRules.Add(existing);
        Normalize();
        return AppRules.First(r => r.ProcessName.Equals(processName, StringComparison.OrdinalIgnoreCase));
    }

    public AppRule? FindRule(string processName)
    {
        processName = NormalizeProcessName(processName);
        return AppRules.FirstOrDefault(r => r.ProcessName.Equals(processName, StringComparison.OrdinalIgnoreCase));
    }

    public void SetRule(string processName, AppRuleAction action, int? dimPercent = null)
    {
        processName = NormalizeProcessName(processName);
        if (string.IsNullOrWhiteSpace(processName)) return;
        var rule = FindRule(processName);
        if (rule == null)
        {
            rule = new AppRule { ProcessName = processName };
            AppRules.Add(rule);
        }
        rule.Action = action;
        if (dimPercent.HasValue) rule.DimPercent = Math.Clamp(dimPercent.Value, 10, 95);
        Normalize();
    }

    public void RemoveRule(string processName)
    {
        processName = NormalizeProcessName(processName);
        AppRules.RemoveAll(r => r.ProcessName.Equals(processName, StringComparison.OrdinalIgnoreCase));
    }

    public MonitorRule GetOrCreateMonitorRule(string deviceName)
    {
        deviceName = (deviceName ?? string.Empty).Trim();
        var existing = MonitorRules.FirstOrDefault(m => m.DeviceName.Equals(deviceName, StringComparison.OrdinalIgnoreCase));
        if (existing != null) return existing;
        existing = new MonitorRule { DeviceName = deviceName, Enabled = true, DimPercent = null };
        MonitorRules.Add(existing);
        Normalize();
        return MonitorRules.First(m => m.DeviceName.Equals(deviceName, StringComparison.OrdinalIgnoreCase));
    }

    public MonitorRule? FindMonitorRule(string deviceName)
    {
        deviceName = (deviceName ?? string.Empty).Trim();
        return MonitorRules.FirstOrDefault(m => m.DeviceName.Equals(deviceName, StringComparison.OrdinalIgnoreCase));
    }

    public int GetDimPercentForMonitor(string deviceName, string? processName = null)
    {
        if (!string.IsNullOrWhiteSpace(processName))
        {
            var rule = FindRule(processName);
            if (rule?.DimPercent.HasValue == true)
                return Math.Clamp(rule.DimPercent.Value, 10, 95);
        }

        var monitor = FindMonitorRule(deviceName);
        if (monitor?.DimPercent.HasValue == true)
            return Math.Clamp(monitor.DimPercent.Value, 10, 95);

        return Math.Clamp(DimPercent, 10, 95);
    }

    public bool IsMonitorEnabled(string deviceName)
    {
        var monitor = FindMonitorRule(deviceName);
        return monitor?.Enabled ?? true;
    }

    private static List<string> NormalizeNameList(List<string>? items)
    {
        return (items ?? [])
            .Where(s => !string.IsNullOrWhiteSpace(s))
            .Select(NormalizeProcessName)
            .Where(s => !string.IsNullOrWhiteSpace(s))
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .OrderBy(s => s, StringComparer.OrdinalIgnoreCase)
            .ToList();
    }

    private static JsonSerializerOptions JsonOptions() => new()
    {
        WriteIndented = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.Never,
        Converters = { new JsonStringEnumConverter() }
    };
}
