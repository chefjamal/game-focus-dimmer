# Game Focus Dimmer (Windows)

Dims secondary monitors when a fullscreen game/app runs on the primary monitor; restores them when fullscreen exits.

## Download

**Latest release:** https://github.com/chefjamal/game-focus-dimmer/releases/latest

Download one of the ZIPs and extract it:

- `GameFocusDimmer-win-x64-selfcontained.zip` — recommended; includes .NET runtime, no install required
- `GameFocusDimmer-win-x64.zip` — smaller; requires .NET 9 runtime

Run `GameFocusDimmer.exe`. To install to `%LOCALAPPDATA%\GameFocusDimmer` with a Start Menu entry and startup registration, run `install.cmd` as a normal user (no admin). To remove it, run `install.cmd -Uninstall`.

> Windows SmartScreen may warn because the app is not code-signed. If you trust this build: **More info -> Run anyway**.

## Features

### Detection and dimming
- Fullscreen/borderless-fullscreen detection on the primary monitor
- Adjustable coverage threshold (85–100%, default 98%) for slightly inset borderless games
- Trigger delay (anti-alt-tab flicker) and fade in/out transitions
- Dims selected secondary monitors only
- Per-app rules (Always dim / Never dim / custom dim %)
- Global blocklist/allowlist modes
- Auto-pause while recording/streaming apps (OBS by default) are running

### Controls and UX
- Custom tray icons: watching / dimming / paused
- Global toggle hotkey (default `Ctrl+Alt+D`, configurable)
- "Prompt for unknown fullscreen apps" first-time rule setup
- Full Settings window (general, app rules, monitors, advanced lists)
- Import/export settings
- Check for GitHub Releases updates
- Start with Windows toggle
- Single-instance guard
- Balloon notifications (can be disabled)

## Tray menu

- **Settings...** — open the full settings window
- **Enabled** — pause/resume (double-click tray icon toggles this)
- **Start with Windows** — per-user startup entry
- **Hotkey** — shows current toggle hotkey; edit in Settings
- **Dim level** — 50/60/70/80/90%
- **Detection mode** — Blocklist / Allowlist
- **Advanced** — prompt on unknown apps, notifications, auto-pause while recording/streaming
- **Set rule for last detected fullscreen app**
- **Open config folder**, **Import/export settings**
- **Check for updates**, **Reload settings**
- **Exit**

## Config

Settings are stored at `%APPDATA%\GameFocusDimmer\settings.json`.

Key options include:

```json
{
  "DimPercent": 70,
  "Mode": "blocklist",
  "FullscreenCoveragePercent": 98,
  "TriggerDelayMs": 1200,
  "FadeDurationMs": 250,
  "HotkeyEnabled": true,
  "Hotkey": "Ctrl+Alt+D",
  "PromptForUnknownApps": true,
  "PauseWhenAutoPauseAppsRunning": true,
  "AutoPauseProcesses": ["obs64", "obs"],
  "AppRules": [],
  "MonitorRules": []
}
```

App rules override global mode. Monitor rules control which secondary displays dim and their dim percentage.

## Build from source

Requires Windows + .NET 9 SDK.

```powershell
dotnet build -c Release
dotnet run -c Release
```

Self-contained release build:

```powershell
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:DebugType=none -p:DebugSymbols=false -o .\publish\selfcontained
```

Framework-dependent release build:

```powershell
dotnet publish -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:DebugType=none -p:DebugSymbols=false -o .\publish\framework
```

## Notes

- Detection is heuristic: fullscreen-on-primary + process-name/rule filtering.
- Windowed games that don't cover most of the primary monitor may not trigger.
- Dimming is a transparent black overlay, not hardware brightness/DDC control.
- Startup entry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no admin needed).

## License

MIT (see `LICENSE`).
