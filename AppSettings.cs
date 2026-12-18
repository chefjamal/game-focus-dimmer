using System.Text.Json;
using System.Text.Json.Serialization;

namespace GameFocusDimmer;

internal sealed class AppSettings
{
    public bool Enabled { get; set; } = true;
    public int DimPercent { get; set; } = 70;

    // "blocklist" = dim fullscreen apps except listed process names.
    // "allowlist" = dim fullscreen apps only when process name is listed.
    public string Mode { get; set; } = "blocklist";

    public List<string> Blocklist { get; set; } = new(DefaultBlocklist);
    public List<string> Allowlist { get; set; } = new();

    public static readonly string[] DefaultBlocklist =
    [
        "chrome",
        "msedge",
        "firefox",
        "brave",
        "opera",
        "opera_gx",
        "vivaldi",
        "iexplore",
        "chromium",
        "msedgewebview2",
        "vlc",
        "mpv",
        "mpc-hc64",
        "mpc-hc",
        "wmplayer",
        "spotify",
        "telegram",
        "discord",
        "slack",
        "teams",
        "Zoom",
        "explorer"
    ];

    public static string ConfigDir =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "GameFocusDimmer");

    public static string ConfigPath => Path.Combine(ConfigDir, "settings.json");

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

    public void Normalize()
    {
        DimPercent = Math.Clamp(DimPercent, 10, 95);
        Mode = string.Equals(Mode, "allowlist", StringComparison.OrdinalIgnoreCase) ? "allowlist" : "blocklist";
        Blocklist = NormalizeList(Blocklist);
        Allowlist = NormalizeList(Allowlist);

        // If blocklist is empty in blocklist mode, seed defaults so the user's reported issue stays fixed.
        if (Mode == "blocklist" && Blocklist.Count == 0)
            Blocklist = new List<string>(DefaultBlocklist);
    }

    private static List<string> NormalizeList(List<string>? items)
    {
        return (items ?? [])
            .Where(s => !string.IsNullOrWhiteSpace(s))
            .Select(s => s.Trim())
            .Select(s => s.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) ? s[..^4] : s)
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .OrderBy(s => s, StringComparer.OrdinalIgnoreCase)
            .ToList();
    }

    private static JsonSerializerOptions JsonOptions() => new()
    {
        WriteIndented = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.Never
    };
}
