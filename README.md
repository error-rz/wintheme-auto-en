#WinTheme Auto — Windows 11 light/dark theme automatic switcher

[![build](https://github.com/stephen-cusi/wintheme-auto/actions/workflows/build.yml/badge.svg)](https://github.com/stephen-cusi/wintheme-auto/actions/workflows/build.yml)

Written in Rust, pure Win32 API, **zero extra runtime dependencies**. Follow the sunrise and sunset or switch light/dark themes regularly on Windows 10/11,
Supports system tray persistence and login auto-start. The interface will **follow the current theme and automatically switch between dark and light colors** (title bar, background, text, input box, check box, self-drawn button).

## System Requirements/Compatibility

- **Windows 11** (recommended, Build 22000+): Use the official `DWMWA_USE_IMMERSIVE_DARK_MODE=20` for the dark title bar, and all features are fully available.
- **Windows 10 1809–22H2**: Available. The title bar dark color uses the old value of the same attribute `=19` (`20` is invalid on Win10, and the code has been rolled back to `20→19`);
  System dark mode, timer/sunrise and sunset, tray, auto-start at boot, PerMonitorV2 high DPI, system location API (WinRT, Win10 1607+) are all supported.
- **Windows 10 1703–1803**: Works (PerMonitorV2 DPI available), but system dark mode is not yet complete and titlebar/theme switching is compromised.
- **Windows 10 < 1703**: Not recommended. `SetProcessDpiAwarenessContext` is obtained dynamically (if it is missing, it will be handed over to the manifest), and it can be started.
  But there is no PerMonitorV2 and no system dark mode.

> Positioning depends on **Windows system location service** (`Windows.Devices.Geolocation`, Win10 1607+), which needs to be used in the system settings for the first time.
> Allow "location" access and turn on positioning; you can also write the longitude and latitude in the configuration to be completely offline.

## Function

- **Follow sunrise and sunset**: Get latitude and longitude through Windows system location API (`Windows.Devices.Geolocation`, WinRT),
  Automatically switch light/dark color according to local sunrise/sunset; you can also write in longitude and latitude in the configuration (completely available offline).
- **Scheduled switching**: Switch between two set times (such as 07:00 light / 19:00 dark), supporting midnight.
- **Pause Mode**: In `off` mode, the theme is not moved and only manual tray control is retained.
- **Start at boot**: Check the "Automatically start at boot" checkbox on the main interface and directly write/remove the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registry key (no administrator required).
- **Silent and permanent at boot**: The sub-option "Only runs in the background of the tray when booting (does not pop up the main window)" will be automatically displayed and hidden when the boot is started.
- **Night Mode Linkage**: If checked, the system Night Light (eye protection mode) will be automatically turned on when switching to dark themes, and will be automatically turned off when switching to light colors. Implemented by directly manipulating CloudStore registry binary data.
- **System Notification**: Windows native Toast notification pops up when switching themes, supports custom icons (via `win32_notif` library + Explorer AUMID). You can check the switch on the main interface.
- **System Tray**: Right-click menu to switch between dark and light colors/modes, refresh location immediately, open configuration, exit (self-drawn large menu, check/hover highlight);
  Left-click to invert the current theme; the taskbar prompt displays the current mode and theme.
- **Dark and light color adaptive interface**: window background/text/input box/check box/button automatically switches with the current theme, and the title bar becomes darker/lighter simultaneously,
  PerMonitorV2 is not blurry at high DPI (e.g. 200% zoom).
- **About Dialog**: Self-drawn themed window, author/repository (clickable) link/agreement, including version information.
- **Portable**: Configuration and logs are written in the `wintheme-auto\` folder in the same directory as **exe, and can be copied and used immediately.

## Use

Double-click `wintheme-auto.exe` to open the main window and stay in the system tray.

- You can directly check "Automatically start at boot" on the main interface without the need for a command line.
- The program is a **single instance**: when there is already one running, a prompt "already running, please do not open it again" will pop up when you start it again.
- When there is no icon in the tray, click `^` in the lower right corner of the taskbar to expand it and you can see it.
- The command line parameter only retains the `--silent` used internally by the self-starter (does not pop up the main window, only runs in the tray), and users do not need to use it.

### Configuration

The configuration and logs are located in the `wintheme-auto\` folder in the same directory as the exe:

```text
D:\path\to\wintheme-auto\wintheme-auto\config.toml
D:\path\to\wintheme-auto\wintheme-auto\wintheme-auto.log
```

### Configuration example

```toml
mode = "sun" # sun=follow the sunrise and sunset/schedule=timing/off=pause
# latitude = 31.23 # When you need to fix the latitude and longitude, uncomment and fill in the value; leave it blank (don't write it) and it will be automatically obtained according to the system location.
# longitude = 114.17
light_time = "07:00" # schedule mode: light time
dark_time = "19:00" # schedule mode: dark time
check_interval_secs = 60
auto_start = true #Whether to write the boot registry
start_minimized = true # Silently enter the tray when booting up, without popping up the main window
tray = true # Whether to display the tray icon
night_light = false # Turn on the system night mode (Night Light) when switching to dark color
notifications = true # Pop up Windows native Toast notification when switching themes
```
> Note: TOML has no `null` value. If you want to "automatically obtain according to the system location", just **omit** the two lines of `latitude`/`longitude` (the program will take the default value and automatically locate it). Do not write `latitude = null` - that will cause the configuration parsing to fail.

Restart the program after modifying the configuration to take effect.

> When running for the first time without manual latitude and longitude, the program will obtain it in the background through the Windows system location service;
> If the system location switch is turned off or the device has no sensor, a prompt will be displayed on the interface and a "Open System Location Settings" button will be given.
> **The program will not be stuck**; you can also fill in the longitude and latitude directly and it will be completely available offline.

### Translations

Choose a language from the **Language** selector in the main window. The selection is saved in `config.toml`.
English and Simplified Chinese are included. To add another language, copy `translations\en.json` to
`translations\<code>.json` beside the executable (for example, `translations\fr.json`), then change
`language_code`, `language_name`, and the values in `strings`. Restart the app to load the new file.
Missing translation keys fall back to English. The language JSON files are also included in the architecture ZIP packages.

## Build

Just rely on a set of MSVC toolchains (both x64 and ARM64 are available, and Windows 10 / 11 can be built):

1. **Install Rust** (select `msvc` toolchain, default `x86_64-pc-windows-msvc`):
   ```powershell
   winget install Rustlang.Rustup
   ```
2. **Install Visual Studio 2022 Build Tools** (Build Tools), check **Desktop development using C++** in "Workload",
   It includes `link.exe` and the Windows SDK (`rc.exe` in the SDK is used by `build.rs` to embed the manifest/icon).
   - Only compile x64 → Check **MSVC v143 - VS 2022 C++ x64/x86 Build Tool**.
   - Want to compile **ARM64 native version** → additionally check **MSVC v143 - VS 2022 C++ ARM64 generation tool**,
     And set the target to `aarch64-pc-windows-msvc` (the x64 version can be compiled without installation and run through system simulation).
3. Compile:
   ```powershell
   cargo build --release
   ```
   Product: `target\release\wintheme-auto.exe`, double-click to run.

> **Common error troubleshooting**:
> - `linker 'link.exe' not found` → Step 2 "Desktop Development with C++" is not installed or incomplete.
> - `rc.exe` not found (Windows SDK not installed) → `build.rs` will degrade gracefully: it can still compile and run, but loses visual styles/icons;
> After installing the SDK, you can embed `app.manifest` (PerMonitorV2 high DPI, ComCtl32 v6) and icons.
> - No need for any runtime dependencies: the product is a single exe, which can be run after being copied to another machine.

## Principle

- Theme switch writes to registry `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
  `AppsUseLightTheme` / `SystemUsesLightTheme` (1=light, 0=dark), and broadcast `WM_SETTINGCHANGE`
  (`ImmersiveColorSet`) allows the system to take effect immediately.
- Sunrise and sunset use the NOAA "Almanac for Computers" algorithm, input the date, latitude and longitude, and time zone offset, and output the local sunrise/sunset time.
- Dark adaptation through uxtheme's `SetPreferredAppMode(AllowDark)` (unpublished API, if failed, the status quo will be maintained silently) +
  `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)` makes the window/title bar follow the theme.
- Night mode directly reads and writes `HKCU\...\CloudStore\...\bluelightreductionstate` registry binary data (community reverse format),
  Modify byte 18 (0x15=on/0x13=off) and insert/delete bytes 23-24, and increment the bytes 10-14 counter to make the system aware of the change.
- System notification calls WinRT Toast API through `win32_notif` library, borrows Explorer AUMID to send, and comes with custom icon override (`appLogoOverride`).

## License

MIT © stephen-cusi