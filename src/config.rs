use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

/// Program configuration (TOML). All fields have default values, and default items are automatically filled in with the default values.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Language selected in the main window (for example "en" or "zh").
    pub language: String,
    /// Switch mode: "sun" (follow the sunrise and sunset) /"schedule" (timing) /"off" (pause, only manual control of the tray)
    pub mode: String,
///Latitude (-90~90). Automatically obtained via the system location API/IP when this key is omitted.
    pub latitude: Option<f64>,
    /// Longitude (-180~180). Automatically obtained via the system location API/IP when this key is omitted.
    pub longitude: Option<f64>,
    /// Schedule mode: Light time (24-hour format "HH:MM")
    pub light_time: String,
    /// Schedule mode: Dark time (24-hour format "HH:MM")
    pub dark_time: String,
    /// Check interval (seconds), whether to switch theme after the time comes
    pub check_interval_secs: u64,
    /// Whether to write to startup registry
    pub auto_start: bool,
    /// Whether to start minimized when booting (not pop up main window, only reside in tray).
    /// User double-clicking the exe is not affected by this field, always showing the main window.
    pub start_minimized: bool,
    /// Whether to display system tray icon and menu
    pub tray: bool,
    /// When switching to dark theme, also enable system night mode (Night Light), and disable when switching to light theme
    pub night_light: bool,
    /// Whether to show Windows native notifications when switching themes
    pub notifications: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "en".into(),
            mode: "sun".into(),
            latitude: None,
            longitude: None,
            light_time: "07:00".into(),
            dark_time: "19:00".into(),
            check_interval_secs: 60,
            auto_start: true,
            // By default, the system will enter the tray when it boots up (to avoid disturbing pop-ups every time you log in).
            // If the user needs to see the main window when the computer is turned on, he can turn it off under "Auto-start at startup" in the main window.
            start_minimized: true,
            tray: true,
            night_light: false,
            notifications: true,
        }
    }
}

///Configuration directory: `<exe directory>\wintheme-auto\`
///
///Put it next to exe instead of `%APPDATA%` to make the program "green" -copy the entire directory to
///Can be run directly anywhere (USB disk, D:\portable\, test vm, etc.), and the logs/configurations will follow.
///It will not pollute the system directory, nor will it overwrite each other with other users in a multi-user system.
pub fn config_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("wintheme-auto");
        }
    }
    PathBuf::from(".").join("wintheme-auto")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// Read the configuration; if it does not exist, write a default configuration.
pub fn load() -> Result<Config> {
    let p = config_path();
    if p.exists() {
        let s = std::fs::read_to_string(&p)?;
        let cfg: Config = toml::from_str(&s)?;
        Ok(cfg)
    } else {
        let cfg = Config::default();
        save(&cfg)?;
        Ok(cfg)
    }
}

pub fn save(cfg: &Config) -> Result<()> {
    let p = config_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&p, toml::to_string_pretty(cfg)?)?;
    Ok(())
}

///Write to boot (run when the current user logs in). Use HKCU\...\Run, no administrator privileges required.
///
///When `silent = true`, add the `--silent` parameter to the registry key, and the program will skip the main window after recognition.
///Created, only resident in the system tray (suitable for "I just want it to run in the background and don't want to see the window every time I log in").
///When `silent = false`, the main window will pop up on startup (consistent with the user's manual double-click behavior).
pub fn install_startup(exe_path: &str, silent: bool) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_WRITE,
    )?;
    //The path must be enclosed in quotation marks, and the compatible path must contain spaces. The value as a whole must be parsed correctly: the registry Run key is in command line format.
    let value = if silent {
        format!("\"{}\" --silent", exe_path)
    } else {
        format!("\"{}\"", exe_path)
    };
    run.set_value("WinThemeAuto", &value)?;
    Ok(())
}

/// Remove the startup registry key.
pub fn uninstall_startup() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(run) = hkcu.open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_WRITE,
    ) {
        let _ = run.delete_value("WinThemeAuto");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrip() {
        let cfg = Config::default();
        let toml_str = toml::to_string_pretty(&cfg).unwrap();
        let parsed: Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.mode, "sun");
        assert_eq!(parsed.latitude, None);
        assert_eq!(parsed.longitude, None);
        assert_eq!(parsed.check_interval_secs, 60);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let parsed: Config = toml::from_str("mode = \"schedule\"\nlight_time = \"08:00\"\n").unwrap();
        assert_eq!(parsed.language, "en");
        assert_eq!(parsed.mode, "schedule");
        assert_eq!(parsed.light_time, "08:00");
        assert_eq!(parsed.dark_time, "19:00");
        assert!(parsed.auto_start);
    }
}
