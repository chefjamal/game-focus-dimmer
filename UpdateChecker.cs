using System.Text.Json;

namespace GameFocusDimmer;

internal sealed class UpdateChecker
{
    private const string Repo = "chefjamal/game-focus-dimmer";
    private const string CurrentTag = "v0.2.1";
    private const string LatestUrl = $"https://api.github.com/repos/{Repo}/releases/latest";
    private const string ReleasesUrl = $"https://github.com/{Repo}/releases/latest";

    public async Task CheckAsync(AppSettings settings, bool force, Action<string> statusCallback)
    {
        try
        {
            if (!force && settings.LastUpdateCheckUtc.HasValue && DateTime.UtcNow - settings.LastUpdateCheckUtc.Value < TimeSpan.FromHours(24))
                return;

            settings.LastUpdateCheckUtc = DateTime.UtcNow;
            statusCallback("Checking for updates...");

            using var http = new System.Net.Http.HttpClient();
            http.DefaultRequestHeaders.UserAgent.ParseAdd("GameFocusDimmer/1.0");
            var json = await http.GetStringAsync(LatestUrl);
            using var doc = JsonDocument.Parse(json);
            var tag = doc.RootElement.TryGetProperty("tag_name", out var tagEl) ? tagEl.GetString() : null;
            if (string.IsNullOrWhiteSpace(tag)) return;

            bool isNew = !string.Equals(settings.LatestReleaseTagSeen, tag, StringComparison.OrdinalIgnoreCase)
                && string.Compare(tag, CurrentTag, StringComparison.OrdinalIgnoreCase) > 0;

            settings.LatestReleaseTagSeen = tag;
            settings.Save();

            if (isNew && settings.ShowNotifications)
            {
                statusCallback($"Update available: {tag}");
                var result = MessageBox.Show(
                    $"A newer release is available ({tag}).\n\nOpen the GitHub releases page?",
                    "Game Focus Dimmer",
                    MessageBoxButtons.YesNo,
                    MessageBoxIcon.Information);
                if (result == DialogResult.Yes)
                {
                    System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo { FileName = ReleasesUrl, UseShellExecute = true });
                }
            }
            else
            {
                statusCallback("Update check complete");
            }
        }
        catch
        {
            statusCallback("Update check failed (offline?)");
        }
    }
}
