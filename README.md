# Game Focus Dimmer (Windows)

Small Windows tray app that dims your **other monitors** when a fullscreen app is running on the **primary monitor** (typical for games). When you exit fullscreen, the overlays are removed and brightness returns to normal.

## What it does

- Watches the foreground window on the primary display.
- If that window is fullscreen (covers the primary monitor bounds), it shows black, click-through overlay windows on all non-primary screens.
- Uses a process-name filter so **maximized/fullscreen browsers and common media apps do not trigger dimming** by default.
- Runs in the system tray with a custom icon and controls.

## Tray controls

- **Enabled**: pause/resume detection (double-click tray icon also toggles this)
- **Start with Windows**: toggles automatic startup for the current user
- **Dim level**: 50% / 60% / 70% / 80% / 90%
- **Detection mode**:
  - **Blocklist mode (default)**: dim fullscreen apps except common browsers/media apps
  - **Allowlist mode**: dim fullscreen apps only if their process name is listed
- **Add current fullscreen app to list**:
  - In blocklist mode: adds the current app to the blocklist (excludes it)
  - In allowlist mode: adds the current app to the allowlist (dims only listed apps)
- **Open config folder**: opens the settings folder
- **Reload settings**: reloads `settings.json` without restarting

## Startup with Windows

Use the tray menu toggle **Start with Windows**.

Implementation detail:
- Stores/removes a value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` pointing to the current `GameFocusDimmer.exe`.
- No admin rights required.

## Config

Settings are saved to:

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
- If a browser is still triggering dimming, use **Add current fullscreen app to list** while that browser is fullscreen (in blocklist mode).
- If you want only specific games to trigger dimming, switch to **Allowlist mode** and add your game process names.

## Run

### Option A: Run the built exe
- `.\bin\Release\net9.0-windows\GameFocusDimmer.exe`

### Option B: Run from source
```powershell
cd .
dotnet run -c Release
```

## Notes / limitations

- **"Game" detection is heuristic**: fullscreen-on-primary + process-name filtering. This avoids the common "maximized browser" case, but browser F11 fullscreen can look like a game window; the default blocklist covers common browsers.
- **Dimming is visual, not hardware**: it uses a topmost transparent black overlay on secondary monitors (no DDC/backlight control).
- The overlay is click-through and non-activating, so it shouldn't steal focus.
- If you only have one monitor, there is nothing to dim.

## Build

```powershell
cd .
dotnet build -c Release
```
