use anyhow::{anyhow, Result};
use std::process::Command;
use std::time::Duration;

///Get the current latitude and longitude (**only**through the Windows system location API, if it fails, an error will be returned directly).
///
///It used to be "WinRT location + IP address"; now only the system location is used according to user requirements, because:
///1. WinRT location calculation is accurate enough for sunrise and sunset (GPS + Wi-Fi triangle)
///2. After turning off the IP, the program will not "quietly" read the approximate geographical location of your home/company from the public IP database.
///
///Reason for failure (used for upper-layer determination):
///-Turn off the "Position" main switch in the system settings → return to E_DISABLED within 1 second
///-User denies permission → GetGeopositionAsync throws UnauthorizedAccessException
///-The device has no position sensor → throw E_NO_DATA
///-PowerShell is not installed /not in PATH → spawn failed
///-The whole process takes more than 30 seconds → the main process kills the child process
pub fn fetch_location() -> Result<(f64, f64)> {
    log("Retrieving location: Using the Windows Location API…");
    let coords = fetch_location_system()?;
    log(&format!(
        "Location Retrieved Successfully (Windows Location API)：{:.4}, {:.4}",
        coords.0, coords.1
    ));
    Ok(coords)
}

//--------------------------------------------------------------------------------
//Path 1 (the only one left): Windows system location API (WinRT, Win10 1607+)
//--------------------------------------------------------------------------------

///Call WinRT `Windows.Devices.Geolocation.Geolocator.GetGeopositionAsync` through the PowerShell subprocess.
///
///When called for the first time, the system's "Do you allow this application to access location" dialog box will pop up. Users can then
///Change authorization in "Settings → Privacy → Location".
///
///Reason for failure (used for rollback determination):
///-User denies permission → GetGeopositionAsync throws UnauthorizedAccessException
///-Device has no GPS/Wi-Fi → API throws E_NO_SUCH_DATA
///-PowerShell is not installed /not in PATH → spawn failed
///-The entire process exceeds `_SYSTEM_TIMEOUT` seconds → actively terminate
fn fetch_location_system() -> Result<(f64, f64)> {
    let script = r#"
try {
    $ErrorActionPreference = 'Stop'
    Write-Output "STAGE:loading_runtime"
    Add-Type -AssemblyName System.Runtime.WindowsRuntime

    Write-Output "STAGE:loading_geolocator"
    [void][Windows.Devices.Geolocation.Geolocator,Windows.Devices.Geolocation,ContentType=WindowsRuntime]

    Write-Output "STAGE:locating_as_task"
    $asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
    if (-not $asTaskGeneric) { throw "AS_TASK_NOT_FOUND" }

    Write-Output "STAGE:creating_geolocator"
    $loc = New-Object Windows.Devices.Geolocation.Geolocator
    $loc.DesiredAccuracy = [Windows.Devices.Geolocation.PositionAccuracy]::Default

# Important: Call GetGeopositionAsync directly. **Don’t**call RequestAccessAsync first——
    # PowerShell 5.1 -STA thread has no message loop, RequestAccessAsync triggered system
    # Consent UI cannot pop up and will deadlock.
    # If desktop applications want to get location, they need to rely on "Settings -> Privacy and Security -> Location -> Let desktop applications access location"
    # This global switch. The UI provides an "Open System Location Settings" button to guide the user.
    Write-Output "STAGE:calling_async"
    $op = $loc.GetGeopositionAsync()
    $task = $asTaskGeneric.MakeGenericMethod([Windows.Devices.Geolocation.Geoposition]).Invoke($null, @($op))

    Write-Output "STAGE:awaiting"
    $pos = $task.GetAwaiter().GetResult()
    $coord = $pos.Coordinate.Point.Position
    Write-Output ("RESULT:{0},{1}" -f $coord.Latitude, $coord.Longitude)
} catch {
    [Console]::Error.WriteLine(("CAUGHT:{0}" -f $_.Exception.Message))
    if ($_.Exception.InnerException) {
        [Console]::Error.WriteLine(("INNER:{0}" -f $_.Exception.InnerException.Message))
    }
    exit 1
}
"#;

//PowerShell + GetGeopositionAsync The entire process will take up to 30 seconds (the system permissions dialog will make it stuck).
    //A total timeout is performed here for the child process to avoid unlimited waiting.
    //
    //CREATE_NO_WINDOW (0x08000000): powershell.exe itself is the console subsystem,
    //If this flag is not added, a cmd window will temporarily pop up in our (GUI subsystem) and flash.
    //Set via std::os::windows::process::CommandExt::creation_flags.
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new("powershell")
        .args([
//Key: -STA(Single-Threaded Apartment). WinRT must be called on the STA thread,
            //PowerShell's default MTA mode causes GetGeopositionAsync to become unresponsive.
            "-STA",
            "-NoProfile",
            "-ExecutionPolicy", "Bypass",
            "-Command", script,
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| anyhow!("Unable to start PowerShell: {e} (make sure PowerShell 5+ is in PATH)"))?;

//Main thread time limit: If you don't exit by the time, it will be killed (permission pop-up windows will be tolerated and the process will be stuck).
    let start = std::time::Instant::now();
    let timeout = Duration::from_secs(30);
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(anyhow!("PowerShell wait timeout ({} seconds) -usually the user is not responding to the location permissions dialog", timeout.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => break Err(anyhow!("wait Child process failed: {e}")),
        }
    }?;

    use std::io::Read as _;
    let mut out = String::new();
    let mut err = String::new();
    if let Some(mut s) = child.stdout.take() {
        let _ = s.read_to_string(&mut out);
    }
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_string(&mut err);
    }

    if !exit_status.success() {
        let stderr = err.trim();
        let stdout = out.trim();
        //Prioritize the "CAUGHT:..." thrown by the script to make it easier for the upper layer to determine whether it is a permissions issue.
        let detail = if stderr.contains("CAUGHT") || stderr.contains("INNER") {
            stderr.to_string()
        } else if !stderr.is_empty() {
            stderr.to_string()
        } else if !stdout.is_empty() {
            stdout.to_string()
        } else {
            format!("exit status: {:?}", exit_status.code())
        };
        log(&format!("System location stderr: {}", detail));
        return Err(anyhow!("System location API call failed: {detail}"));
    }

    let result_line = out
        .lines()
        .map(|l| l.trim())
        .find(|l| l.starts_with("RESULT:"))
        .map(|l| l.trim_start_matches("RESULT:").to_string());

    match result_line.as_deref() {
        Some(rest) if rest.starts_with("DISABLED:") => {
            // LocationStatus Not Ready (system position main switch is off /device has no sensor /has not been initialized yet)
            let status = rest.trim_start_matches("DISABLED:").to_string();
            Err(anyhow!("location_disabled:{}", status))
        }
        Some(rest) if rest.starts_with("DENIED:") => {
            // RequestAccessAsync returns non-Allowed (the user refuses or does not respond)
            let status = rest.trim_start_matches("DENIED:").to_string();
            Err(anyhow!("location_denied:{}", status))
        }
        Some(coords) if coords.contains(',') => {
            let (lat, lon) = parse_lat_lon(coords)?;
            Ok((lat, lon))
        }
        _ => Err(anyhow!("System Location API returns exception: {:?}", out.trim())),
    }
}

// ---------------------------------------------------------------------------
// Path 2: Approximate positioning based on public IP (fallback)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Parsing and logging gadgets
// ---------------------------------------------------------------------------

///Parse the "lat,lon" string into (f64, f64)。
fn parse_lat_lon(s: &str) -> Result<(f64, f64)> {
    let mut parts = s.split(',');
    let lat = parts
        .next()
        .ok_or_else(|| anyhow!("Parse failed: \"{s}\""))?
        .trim()
        .parse::<f64>()
        .map_err(|_| anyhow!("lat not a number: \"{s}\""))?;
    let lon = parts
        .next()
        .ok_or_else(|| anyhow!("Parsing failed: \"{s}\""))?
        .trim()
        .parse::<f64>()
        .map_err(|_| anyhow!("lon not a number: \"{s}\""))?;
    Ok((lat, lon))
}

///Shared log entry (consistent with the log behavior of main.rs; when this module is called separately by main.rs
///will be invisible to each other through Rc<...>, so an independent logger is written here, and the target is also written to
///`<exe directory>\wintheme-auto\wintheme-auto.log`).
fn log(msg: &str) {
    use std::io::Write;
    let dir = crate::config::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("wintheme-auto.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "[{ts}] {msg}");
    }
}
