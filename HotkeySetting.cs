namespace GameFocusDimmer;

internal sealed class HotkeySetting
{
    public uint Modifiers { get; init; }
    public uint Key { get; init; }
    public string Display { get; init; } = "Ctrl+Alt+D";

    public static bool TryParse(string? text, out HotkeySetting? setting, out string error)
    {
        setting = null;
        error = string.Empty;
        var raw = (text ?? string.Empty).Trim();
        if (string.IsNullOrWhiteSpace(raw))
        {
            error = "Hotkey is empty.";
            return false;
        }

        uint modifiers = 0;
        Keys key = Keys.None;
        var parts = raw.Split('+', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        if (parts.Length == 0)
        {
            error = "Hotkey is empty.";
            return false;
        }

        foreach (var part in parts)
        {
            var p = part.Trim().ToUpperInvariant();
            switch (p)
            {
                case "CTRL":
                case "CONTROL":
                    modifiers |= NativeMethods.MOD_CONTROL;
                    break;
                case "ALT":
                    modifiers |= NativeMethods.MOD_ALT;
                    break;
                case "SHIFT":
                    modifiers |= NativeMethods.MOD_SHIFT;
                    break;
                case "WIN":
                case "WINDOWS":
                case "LWIN":
                case "RWIN":
                    modifiers |= NativeMethods.MOD_WIN;
                    break;
                default:
                    if (key != Keys.None)
                    {
                        error = "Only one non-modifier key is allowed.";
                        return false;
                    }
                    if (!TryParseKey(p, out key))
                    {
                        error = $"Unsupported key '{part}'.";
                        return false;
                    }
                    break;
            }
        }

        if (key == Keys.None)
        {
            error = "Hotkey must include a key (for example D or F8).";
            return false;
        }
        if (modifiers == 0)
        {
            error = "Use at least one modifier (Ctrl/Alt/Shift/Win).";
            return false;
        }

        setting = new HotkeySetting
        {
            Modifiers = modifiers,
            Key = (uint)key,
            Display = BuildDisplay(modifiers, key)
        };
        return true;
    }

    public static HotkeySetting Default() => TryParse("Ctrl+Alt+D", out var s, out _) ? s! : new HotkeySetting { Modifiers = NativeMethods.MOD_CONTROL | NativeMethods.MOD_ALT, Key = (uint)Keys.D, Display = "Ctrl+Alt+D" };

    private static string BuildDisplay(uint modifiers, Keys key)
    {
        var parts = new List<string>();
        if ((modifiers & NativeMethods.MOD_CONTROL) != 0) parts.Add("Ctrl");
        if ((modifiers & NativeMethods.MOD_ALT) != 0) parts.Add("Alt");
        if ((modifiers & NativeMethods.MOD_SHIFT) != 0) parts.Add("Shift");
        if ((modifiers & NativeMethods.MOD_WIN) != 0) parts.Add("Win");
        parts.Add(NormalizeKeyName(key));
        return string.Join("+", parts);
    }

    private static string NormalizeKeyName(Keys key)
    {
        if (key >= Keys.D0 && key <= Keys.D9) return ((int)key - (int)Keys.D0).ToString();
        if (key >= Keys.F1 && key <= Keys.F24) return key.ToString().ToUpperInvariant();
        return key.ToString().Length == 1 ? key.ToString().ToUpperInvariant() : key.ToString();
    }

    private static bool TryParseKey(string token, out Keys key)
    {
        key = Keys.None;
        if (token.Length == 1)
        {
            char c = token[0];
            if (c >= 'A' && c <= 'Z') { key = (Keys)Enum.Parse(typeof(Keys), c.ToString()); return true; }
            if (c >= '0' && c <= '9') { key = (Keys)Enum.Parse(typeof(Keys), "D" + c); return true; }
        }

        if (token.StartsWith("F", StringComparison.OrdinalIgnoreCase) && int.TryParse(token[1..], out var fn) && fn >= 1 && fn <= 24)
        {
            key = (Keys)Enum.Parse(typeof(Keys), "F" + fn);
            return true;
        }

        key = token switch
        {
            "ESC" or "ESCAPE" => Keys.Escape,
            "TAB" => Keys.Tab,
            "SPACE" => Keys.Space,
            "ENTER" or "RETURN" => Keys.Enter,
            "BACKSPACE" => Keys.Back,
            "DELETE" or "DEL" => Keys.Delete,
            "INSERT" or "INS" => Keys.Insert,
            "HOME" => Keys.Home,
            "END" => Keys.End,
            "PAGEUP" or "PGUP" => Keys.PageUp,
            "PAGEDOWN" or "PGDN" => Keys.PageDown,
            "UP" => Keys.Up,
            "DOWN" => Keys.Down,
            "LEFT" => Keys.Left,
            "RIGHT" => Keys.Right,
            "PAUSE" => Keys.Pause,
            "PRINTSCREEN" or "PRTSC" => Keys.PrintScreen,
            _ => Keys.None
        };

        if (key != Keys.None) return true;

        // Try enum name as-is (e.g. OemTilde not expected, but harmless)
        return Enum.TryParse(token, true, out key) && key != Keys.None;
    }
}
