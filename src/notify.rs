///Toast notification when switching themes (borrowed from Explorer AUMID + custom icon overlay)

pub use win32_notif::ToastsNotifier;
use win32_notif::NotificationBuilder;
use win32_notif::notification::visual::{Image, Placement, Text};
use win32_notif::notification::visual::image::ImageCrop;
use win32_notif::notification::visual::text::HintStyle;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const TOAST_GROUP: &str = "wintheme-auto";
static SEQ: AtomicU32 = AtomicU32::new(1);

///The brand icon used by appLogoOverride (normal PNG, and used by HICON in icon.rs
///icon.ico are two different files -the Toast image must be a real file path on disk).
///Please make sure assets/icon.png exists and has sufficient resolution (recommended to be at least 256x256,
///Export directly from the original design draft, do not enlarge from the small size frame in .ico).
static LOGO_PNG: &[u8] = include_bytes!("../assets/icon.png");

///Write a copy of the embedded PNG to disk and return the file://path; the file is only actually written the first time it is called.
fn logo_file_uri() -> &'static str {
    static URI: OnceLock<String> = OnceLock::new();
    URI.get_or_init(|| {
        let dir = std::env::var("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let dir = dir.join("WinThemeAuto");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("toast-logo.png");
        if std::fs::write(&path, LOGO_PNG).is_err() {
            crate::log("Failed to write notification icon file, appLogoOverride will not be available");
        }
        // Windows Path Redirection file:// URI：C:\path → file:///C:/path
        let path_str = path.display().to_string().replace('\\', "/");
        format!("file:///{}", path_str)
    })
}

///Generate a unique tag for each notification: to avoid reusing the same tag, Windows will treat the new notification as
///"Replace" old notification handling -this is exactly why notifications are "delayed" or swallowed when switching themes in rapid succession.
fn unique_tag() -> String {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("theme-{}-{}", ts, n)
}

pub fn init() -> Option<ToastsNotifier> {
    match ToastsNotifier::new(Some("Microsoft.Windows.Explorer")) {
        Ok(n) => {
            crate::log("Notifier initialization successful");
            Some(n)
        }
        Err(e) => {
            crate::log(&format!("Notifier initialization failed: {:?}", e));
            None
        }
    }
}

fn build_and_show(n: &ToastsNotifier, title: &str, msg: &str) {
    let tag = unique_tag();
    match NotificationBuilder::new()
        .visual(
            Image::create(0, logo_file_uri())
                .with_placement(Placement::AppLogoOverride)
                .with_crop(ImageCrop::Circle),
        )
//Note: The title and text each have a separate Text, hang them directly on the top level, do not nest them
        //Group/SubGroup. Group+SubGroup is a side-by-side column layout, not "title + text"
        //Stacked layout, putting it in will cause the title to be squeezed into a very narrow column and truncated.
        .visual(Text::create(0, title).with_style(HintStyle::Title))
        .visual(Text::create(1, msg))
        .build(1, n, &tag, TOAST_GROUP)
    {
        Ok(toast) => {
            let _ = toast.show();
            crate::log("Notification sent");
        }
        Err(e) => {
            crate::log(&format!("Notification failed: {:?}", e));
        }
    }
}

pub fn show_raw(n: &ToastsNotifier, title: &str, msg: &str) {
    build_and_show(n, title, msg);
}

pub fn show(notifier: &Option<ToastsNotifier>, title: &str, msg: &str) {
    let Some(n) = notifier else { return };
    build_and_show(n, title, msg);
}
