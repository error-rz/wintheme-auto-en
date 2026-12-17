/// Get the short SHA of the current git commit (the commit of this build in CI), and roll back if it fails. "dev"。
fn git_sha_short() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "dev".into())
}

fn main() {
    // Inject the current git commit into the compilation environment for display in the "About" dialog box (the CI build is the SHA of this commit).
    println!("cargo:rustc-env=GIT_SHA={}", git_sha_short());

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_manifest_file("app.manifest");
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "WinTheme Auto");
        res.set("ProductName", "WinTheme Auto");
        // If rc.exe is missing, it degrades gracefully: no compilation is affected, only visual style/high DPI declarations are lost.
        if res.compile().is_err() {
            println!("cargo:warning=Failed to embed manifest (rc.exe may be missing), the interface will return to classic style.");
        }
    }
}
