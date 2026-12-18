# Game Focus Dimmer

A Windows tray utility written in Rust. Keep your game bright and dim the other displays with click-through black overlays. The app leaves hardware brightness, color profiles and game files alone.

## [Download the latest release](https://github.com/chefjamal/game-focus-dimmer/releases/latest)

| Windows x64 edition | Choose it for |
| --- | --- |
| **Lite** | A small tray icon with pause, dim strength, preview and startup controls. No settings window or graphics framework. |
| **Full** | A visual display preview, app and monitor editors, precise timing controls, and import/export. |

Both editions use the same Rust dimming engine, settings file, and global shortcut. Run one edition at a time. To switch, quit the current version from its tray menu, then run the other EXE. Run the new edition’s installer to switch the Start Menu shortcut and Windows startup entry too.

## Lite quick start

Extract the **Lite** ZIP and run **GameFocusDimmer.exe**. Look for its icon in the notification area, including hidden icons. Right-click for controls. Double-click or press **Ctrl+Alt+D** to pause or resume. Choosing a strength saves it immediately. **Preview for 5 seconds** lets you try it without starting a game.

For advanced settings, use **More → Open settings folder**, edit `settings.json`, then choose **More → Reload settings**. Lite honors existing app and display rules. New-app rule suggestions are available in Full.

## Full quick start

1. Extract the Windows x64 ZIP and run **GameFocusDimmer.exe**. The executable works on its own without .NET. Quit any earlier version from its tray menu first.
2. On **Overview**, adjust **Dim strength**. Click the percentage to type an exact value. **Preview for 5s** tries the proposed levels on the secondary screens. Press Esc in settings to stop early.
3. Choose **Automatic** to dim for fullscreen apps except those on the blocklist, which includes common browsers, media players and chat apps. Choose **Allowlist** to trigger only for listed apps or explicit Always dim rules.
4. Click **Save changes** or press **Ctrl+S**. Close the window to keep watching in the tray. Launch the EXE again or right-click the tray icon and choose **Open settings** to return.

**Ctrl+Alt+D** or a double-click on the tray icon pauses and resumes dimming. The tray also offers timed pauses of 15, 30 and 60 minutes. Choose **Quit Game Focus Dimmer** to exit completely. The master switch, tray commands and Windows startup toggle take effect immediately.

## Fine-tuning

| Control | Behavior |
| --- | --- |
| Displays | The primary display is protected by default. Follow fullscreen on any display lets a game on a different screen dim the primary too. |
| Reveal under pointer | Moving the pointer onto a dimmed display temporarily restores it. The timed preview ignores the pointer. |
| App rules | Browse for an EXE, type a process name or select the last fullscreen app. Always dim and Never dim override the lists. All rules still require fullscreen coverage. |
| Dim strength | An app's custom level takes priority over a display's level, then the global level. A disabled display always stays bright. The range is 10–95%. |
| Trigger delay | Require a stable match before dimming. New profiles start at 1,200 ms. |
| Release delay | Hold through short focus changes. New profiles start at 400 ms. Set to zero for immediate release. |
| Fade duration | Smoothly transition between levels. Set to zero for instant changes. |
| Fullscreen coverage | The visible window must cover 85–100% of a display. The default is 98%. Raise this if a maximized window triggers the app. |
| Recheck interval | Windows foreground events trigger immediate checks. The periodic recheck detects resizing and fullscreen changes within the same app. |
| Recording apps | Pause when a listed process is running, including OBS by default. This checks process presence, even when recording is stopped. |

**Preferences** includes a configurable global shortcut, notifications, rule suggestions, import/export, startup and update checks. A failed shortcut registration leaves the previous binding in place. Rule suggestions use notifications so a dialog never interrupts a game.

## Installation and upgrades

Running the EXE directly leaves your startup registration unchanged. For a per-user installation, quit any running version and run `install.cmd` from the extracted ZIP. It copies the app to `%LOCALAPPDATA%\GameFocusDimmer`, creates a Start Menu shortcut and enables quiet startup. Turn off **Start with Windows** in the tray menu to opt out.

To uninstall, quit the app and run `install.cmd -Uninstall` from the extracted ZIP. Your settings are retained. The local build is unsigned.

Settings live at `%APPDATA%\GameFocusDimmer\settings.json`. The original Windows Forms settings load directly. Existing trigger delays initially apply to both entry and exit. Disconnected monitors retain their rules, keyed by Windows device name. If Windows renumbers your screens, review **Displays**. Import lets you review changes before saving. Export includes unsaved changes. An unreadable profile starts paused and is backed up before replacement.

## How it runs

- One tray process handles foreground events, hotkeys and display changes. Only the settings window starts a temporary second process from the same EXE. Closing it releases the graphics resources.
- The tray reuses overlay windows and only runs an animation timer during transitions. Recorder checks use a single process snapshot at most every two seconds during normal detection, only while a match could dim a screen. Pausing manually suspends detection.
- The app works offline. Manual checks and optional automatic checks query the project's [GitHub releases](https://github.com/chefjamal/game-focus-dimmer/releases/latest). Automatic checks default to off. Updates are never installed automatically.
- Detection depends on Windows reporting the window bounds and process name. Protected apps, exclusive fullscreen modes and unusual multi-display layouts may behave differently. Overlays can appear in screen captures.

## Build and test

Use a Windows x64 MSVC Rust toolchain, Visual Studio C++ Build Tools and a Windows SDK with the resource compiler. The settings window uses OpenGL.

```powershell
cargo test --locked
cargo test --locked --no-default-features
cargo build --release --locked
.\target\release\GameFocusDimmer.exe
cargo build --release --locked --no-default-features --target-dir target/lite
.\package.ps1
```

The packaging script writes a versioned folder and ZIP for each edition to `publish`. Use `-Offline` when dependencies are already cached. Launch Full with `--tray` to skip settings or use `--quit` to exit a running Rust instance.

The desktop test briefly opens a borderless fullscreen window. Run it on a two-display desktop with the dimmer closed. It uses a separate settings file under `target` and verifies focus, overlay bounds, opacity, window styles and restoration.

```powershell
cargo test --release --locked --test desktop -- --ignored --nocapture
```

The previous C# project is retained in `legacy/`. It builds separately with `dotnet build .\legacy\GameFocusDimmer.csproj` and shares the same settings location and single-instance guard.

## License

[MIT](LICENSE)
