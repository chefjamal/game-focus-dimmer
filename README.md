# Game Focus Dimmer (Windows)

Small Windows tray app that dims your **other monitors** when a fullscreen game/app is running on the **primary monitor**. When you exit fullscreen, the overlays are removed and your secondary screens return to normal.

## Download

- **Latest release (recommended):** https://github.com/chefjamal/game-focus-dimmer/releases/latest
- Download `GameFocusDimmer-win-x64.zip`, extract it, then run `GameFocusDimmer.exe`.
- The release build is a self-contained Windows x64 app (no .NET install required).

> Windows SmartScreen may warn because the app is not code-signed. If that happens, choose **More info** -> **Run anyway** (only if you trust this build).

## Features

- Dims secondary monitors only (primary stays bright)
- Fullscreen-on-primary detection (typical game case)
- Process-name filtering to avoid false triggers from browsers/media apps
- Tray icon + tray menu controls
- **Start with Windows** toggle (current user)
- Single-instance app (prevents duplicate tray icons)
- Config saved to `%APPDATA%\GameFocusDimmer\settings.json`

## How it works

- Watches the foreground window on the primary display.
- If that window covers the primary monitor bounds (fullscreen/borderless-fullscreen style), it shows black, click-through overlay windows on non-primary screens.
- In **Blocklist mode** (default), common browsers/media apps are ignored so they don't trigger dimming.
- In **Allowlist mode**, only process names you list will trigger dimming.

> Dimming is visual (a transparent black overlay), not a hardware brightness/DDC change.

## Tray controls

- **Enabled**: pause/resume detection (double-click the tray icon also toggles this)
- **Start with Windows**: adds/removes a per-user startup entry
- **Dim level**: 50% / 60% / 70% / 80% / 90%
- **Detection mode**
  - **Blocklist mode (default)**: dim fullscreen apps except common browsers/media apps
  - **Allowlist mode**: dim fullscreen apps only if their process name is listed
- **Add current fullscreen app to list**
  - Blocklist mode: excludes the current app
  - Allowlist mode: includes the current app
- **Open config folder** / **Reload settings**
- **Exit**

## Config

Settings file:

- `%APPDATA%\GameFocusDimmer\settings.json`

Example:

```json
{
  "Enabled": true,
  "DimPercent": 70,
  "Mode": "blocklist",
  "Blocklist": ["chrome", "msedge", "firefox", "vlc", "discord"],
  "Allowlist": ["yourgame"]
}
```

Tips:
- If a browser fullscreen still triggers dimming, focus it and use **Add current fullscreen app to list** (Blocklist mode).
- For strict "games only" behavior, switch to **Allowlist mode** and add your game executables/process names.

## Build & run (from source)

Requires the **.NET 9 SDK** on Windows.

```powershell
dotnet build -c Release
```

Run:

```powershell
dotnet run -c Release
```

Or launch the built executable:

```text
bin\Release\net9.0-windows\GameFocusDimmer.exe
```

## Notes / limitations

- Detection is heuristic: fullscreen-on-primary + process-name filtering.
- Some borderless/windowed games may not be detected if they don't fully cover the primary monitor bounds.
- If you only have one monitor, there is nothing to dim.
- Startup entry is stored at `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no admin required).

## License

MIT (see `LICENSE`).
