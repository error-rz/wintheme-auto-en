use chrono::{Local, NaiveTime, Timelike};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, GetClientRect, GetDlgItem, GetWindowTextW, HMENU,
    SendMessageW, SetWindowTextW, ShowWindow, SW_HIDE, SW_SHOWNORMAL, WM_SETFONT,
};

use crate::state::{APP_STATE, CoordsSource};
use crate::sun;
use crate::theme::{self, Theme};
use crate::theme_ui::{
    card_border_color, card_color, draw_rounded_card, title_font, ui_font,
};
use crate::win32::{dpi_scale_for_window, widestring};

pub const BASE_W: i32 = 540;
pub const BASE_H: i32 = 620;

// ---- Controls ID ----
pub const ID_LBL_ICON: u32 = 200;
pub const ID_LBL_THEME: u32 = 201;
pub const ID_LBL_MODE: u32 = 202;
pub const ID_LBL_LOCATION: u32 = 203;
pub const ID_LBL_NEXT: u32 = 204;
pub const ID_LBL_HINT: u32 = 205;
pub const ID_LBL_LIGHT: u32 = 206;
pub const ID_LBL_DARK: u32 = 207;
pub const ID_LBL_LATITUDE: u32 = 208;
pub const ID_LBL_LONGITUDE: u32 = 209;

pub const ID_EDIT_LIGHT: u32 = 210;
pub const ID_EDIT_DARK: u32 = 211;
pub const ID_BTN_SAVE_TIME: u32 = 212;
pub const ID_EDIT_LATITUDE: u32 = 214;
pub const ID_EDIT_LONGITUDE: u32 = 215;

pub const ID_BTN_TOGGLE: u32 = 220;
pub const ID_BTN_MODE_SUN: u32 = 221;
pub const ID_BTN_MODE_SCHED: u32 = 222;
pub const ID_BTN_MODE_OFF: u32 = 223;
pub const ID_BTN_CHECK: u32 = 224;
pub const ID_BTN_OPEN_CFG: u32 = 225;
pub const ID_BTN_ABOUT: u32 = 226;
pub const ID_BTN_HIDE: u32 = 227;
pub const ID_BTN_EXIT: u32 = 228;
pub const ID_BTN_OPEN_LOCATION_SETTINGS: u32 = 229;

pub const ID_CHK_AUTOSTART: u32 = 230;
pub const ID_CHK_START_MINIMIZED: u32 = 231;
pub const ID_CHK_NIGHT_LIGHT: u32 = 232;
pub const ID_CHK_NOTIFICATIONS: u32 = 233;

const WS_CHILD: u32 = 0x40000000;
const WS_VISIBLE: u32 = 0x10000000;
const WS_TABSTOP: u32 = 0x00010000;
const SS_LEFT: u32 = 0x00000000;
const SS_ICON: u32 = 0x00000003;
const SS_CENTERIMAGE: u32 = 0x00000200;
const BS_OWNERDRAW: u32 = 0x0000000B;
const STM_SETICON: u32 = 0x0170;

pub fn is_inside_card(id: u32) -> bool {
    matches!(
        id,
        ID_BTN_TOGGLE
            | ID_BTN_MODE_SUN
            | ID_BTN_MODE_SCHED
            | ID_BTN_MODE_OFF
            | ID_BTN_SAVE_TIME
            | ID_BTN_OPEN_LOCATION_SETTINGS
            | ID_LBL_THEME
            | ID_LBL_MODE
            | ID_LBL_LOCATION
            | ID_LBL_NEXT
            | ID_LBL_LIGHT
            | ID_LBL_DARK
            | ID_LBL_ICON
    )
}

unsafe fn apply_ui_font(parent: HWND, control: HWND) {
    if control.is_null() {
        return;
    }
    let k = dpi_scale_for_window(parent);
    let f = ui_font(k);
    if !f.is_null() {
        unsafe { SendMessageW(control, WM_SETFONT, f as WPARAM, 1) };
    }
}

pub unsafe fn populate_main_window(parent: HWND, hinst: HINSTANCE) {
    let k = dpi_scale_for_window(parent);
    let s = |v: i32| -> i32 { ((v as f64) * k).round() as i32 };
    let configured_coords = APP_STATE
        .get()
        .and_then(|app| {
            app.lock()
                .ok()
                .map(|state| (state.cfg.latitude, state.cfg.longitude))
        })
        .unwrap_or((None, None));

    let card_mx = s(18);
    let card_w = s(BASE_W - 36);
    let inner_mx = card_mx + s(18);
    let inner_w = card_w - s(36);

    // ---- Card 1: Status Summary Card (y: 14 .. 108) ----
    let icon_sz = s(48);
    unsafe {
        make_static(
            parent,
            hinst,
            ID_LBL_ICON,
            SS_ICON | SS_CENTERIMAGE,
            inner_mx,
            s(36),
            icon_sz,
            icon_sz,
            "",
        );
        let text_x = inner_mx + icon_sz + s(16);
        let toggle_w = s(104);
        let toggle_h = s(36);
        make_static(
            parent,
            hinst,
            ID_LBL_THEME,
            SS_LEFT,
            text_x,
            s(30),
            inner_w - icon_sz - toggle_w - s(28),
            s(32),
            "Current:--",
        );
        make_static(
            parent,
            hinst,
            ID_LBL_MODE,
            SS_LEFT,
            text_x,
            s(66),
            inner_w - icon_sz - toggle_w - s(28),
            s(24),
            "Mode:--",
        );
        make_button(
            parent,
            hinst,
            ID_BTN_TOGGLE,
            inner_mx + inner_w - toggle_w,
            s(43),
            toggle_w,
            toggle_h,
            "Switch Now",
        );

        // ---- Card 2: Mode and time cards (y: 120 .. 310) ----
        let pill_gap = s(10);
        let pill_w = (inner_w - pill_gap * 2) / 3;
        let pill_h = s(34);
        let pill_y = s(136);
        make_button(
            parent,
            hinst,
            ID_BTN_MODE_SUN,
            inner_mx,
            pill_y,
            pill_w,
            pill_h,
            "Follow the sunrise and sunset",
        );
        make_button(
            parent,
            hinst,
            ID_BTN_MODE_SCHED,
            inner_mx + pill_w + pill_gap,
            pill_y,
            pill_w,
            pill_h,
            "Scheduled switching",
        );
        make_button(
            parent,
            hinst,
            ID_BTN_MODE_OFF,
            inner_mx + (pill_w + pill_gap) * 2,
            pill_y,
            pill_w,
            pill_h,
            "Pause manual",
        );

        let loc_btn_w = s(112);
        let lat_lbl_w = s(40);
        let lon_lbl_w = s(40);
        let coord_y = s(186);
        let coord_h = s(24);
        let coord_gap = s(10);
        let coord_inner_w = inner_w - loc_btn_w - s(10) - lat_lbl_w - lon_lbl_w - coord_gap;
        let coord_edit_w = coord_inner_w / 2;

        make_static(
            parent,
            hinst,
            ID_LBL_LATITUDE,
            SS_LEFT,
            inner_mx,
            coord_y,
            lat_lbl_w,
            coord_h,
            "Lat:",
        );
        let latitude_edit = make_edit(
            parent,
            hinst,
            ID_EDIT_LATITUDE,
            inner_mx + lat_lbl_w,
            coord_y,
            coord_edit_w,
            coord_h,
        );
        if let Some(latitude) = configured_coords.0 {
            SetWindowTextW(latitude_edit, widestring(&latitude.to_string()).as_ptr());
        }
        make_static(
            parent,
            hinst,
            ID_LBL_LONGITUDE,
            SS_LEFT,
            inner_mx + lat_lbl_w + coord_edit_w + coord_gap,
            coord_y,
            lon_lbl_w,
            coord_h,
            "Lon:",
        );
        let longitude_edit = make_edit(
            parent,
            hinst,
            ID_EDIT_LONGITUDE,
            inner_mx + lat_lbl_w + coord_edit_w + coord_gap + lon_lbl_w,
            coord_y,
            coord_edit_w,
            coord_h,
        );
        if let Some(longitude) = configured_coords.1 {
            SetWindowTextW(longitude_edit, widestring(&longitude.to_string()).as_ptr());
        }

        make_static(
            parent,
            hinst,
            ID_LBL_LOCATION,
            SS_LEFT,
            inner_mx,
            s(210),
            inner_w,
            s(24),
            "Location:--",
        );
        let loc_btn = make_button(
            parent,
            hinst,
            ID_BTN_OPEN_LOCATION_SETTINGS,
            inner_mx + inner_w - loc_btn_w,
            s(182),
            loc_btn_w,
            s(30),
            "Open location settings",
        );
        if !loc_btn.is_null() {
            ShowWindow(loc_btn, SW_HIDE);
        }

        make_static(
            parent,
            hinst,
            ID_LBL_NEXT,
            SS_LEFT,
            inner_mx,
            s(234),
            inner_w,
            s(24),
            "Next action:--",
        );

        let row_y = s(258);
        let edit_w = s(76);
        let edit_h = s(26);
        let edit_y = row_y + s(2);
        let lbl_w = s(44);
        make_static(
            parent,
            hinst,
            ID_LBL_LIGHT,
            SS_LEFT | SS_CENTERIMAGE,
            inner_mx,
            row_y,
            lbl_w,
            s(30),
            "Light color:",
        );
        make_edit(
            parent,
            hinst,
            ID_EDIT_LIGHT,
            inner_mx + lbl_w,
            edit_y,
            edit_w,
            edit_h,
        );
        let dark_x = inner_mx + lbl_w + edit_w + s(20);
        make_static(
            parent,
            hinst,
            ID_LBL_DARK,
            SS_LEFT | SS_CENTERIMAGE,
            dark_x,
            row_y,
            lbl_w,
            s(30),
            "Dark color:",
        );
        make_edit(
            parent,
            hinst,
            ID_EDIT_DARK,
            dark_x + lbl_w,
            edit_y,
            edit_w,
            edit_h,
        );
        let save_w = s(92);
        make_button(
            parent,
            hinst,
            ID_BTN_SAVE_TIME,
            inner_mx + inner_w - save_w,
            row_y,
            save_w,
            s(30),
            "save time",
        );

        // ---- Card 3: Preference Settings Switch Card (y: 322 .. 486) ----
        let sw_h = s(34);
        make_toggle(
            parent,
            hinst,
            ID_CHK_AUTOSTART,
            inner_mx,
            s(336),
            inner_w,
            sw_h,
            "Start automatically at boot",
        );
        let sub_h = make_toggle(
            parent,
            hinst,
            ID_CHK_START_MINIMIZED,
            inner_mx + s(18),
            s(372),
            inner_w - s(18),
            sw_h,
            "Only runs in the tray background when booting",
        );
        if !sub_h.is_null() {
            let auto_on = APP_STATE
                .get()
                .and_then(|st| st.lock().ok())
                .map(|st| st.cfg.auto_start)
                .unwrap_or(false);
            ShowWindow(sub_h, if auto_on { SW_SHOWNORMAL } else { SW_HIDE });
        }
        make_toggle(
            parent,
            hinst,
            ID_CHK_NIGHT_LIGHT,
            inner_mx,
            s(408),
            inner_w,
            sw_h,
            "Turn on night mode simultaneously when dark（Night Light）",
        );
        make_toggle(
            parent,
            hinst,
            ID_CHK_NOTIFICATIONS,
            inner_mx,
            s(444),
            inner_w,
            sw_h,
            "Send system notification when switching themes",
        );

        // ---- Bottom tips and action bar (y: 498 .. 580) ----
        make_static(
            parent,
            hinst,
            ID_LBL_HINT,
            SS_LEFT,
            card_mx,
            s(498),
            card_w,
            s(22),
            "Tip: Right-click the system tray icon to quickly switch",
        );

        let bar_y = s(530);
        let bar_h = s(34);
        let gap = s(8);
        let btn_w = (card_w - gap * 4) / 5;
        let labels = [
            (ID_BTN_CHECK, "refresh"),
            (ID_BTN_OPEN_CFG, "Configuration file"),
            (ID_BTN_ABOUT, "About"),
            (ID_BTN_HIDE, "Hide"),
            (ID_BTN_EXIT, "Exit"),
        ];
        for (idx, (id, text)) in labels.into_iter().enumerate() {
            make_button(
                parent,
                hinst,
                id,
                card_mx + (btn_w + gap) * idx as i32,
                bar_y,
                btn_w,
                bar_h,
                text,
            );
        }

        let theme_lbl = GetDlgItem(parent, ID_LBL_THEME as i32);
        let tf = title_font(k);
        if !theme_lbl.is_null() && !tf.is_null() {
            SendMessageW(theme_lbl, WM_SETFONT, tf as WPARAM, 1);
        }
    }
}

pub unsafe fn paint_cards(hwnd: HWND) {
    unsafe {
        let mut ps = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut client);
        let k = dpi_scale_for_window(hwnd);
        let s = |v: i32| -> i32 { ((v as f64) * k).round() as i32 };
        let mx = s(18);
        let right = (client.right - mx).max(mx + 10);
        let radius = s(14);
        let fill = card_color();
        let border = card_border_color();

        for (top, bottom) in [(14, 108), (120, 310), (322, 488)] {
            let rc = RECT {
                left: mx,
                top: s(top),
                right,
                bottom: s(bottom),
            };
            draw_rounded_card(hdc, rc, radius, fill, border);
        }
        EndPaint(hwnd, &ps);
    }
}

unsafe fn make_static(
    parent: HWND,
    hinst: HINSTANCE,
    id: u32,
    style: u32,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
    text: &str,
) -> HWND {
    let t = widestring(text);
    let s = WS_CHILD | WS_VISIBLE | style;
    unsafe {
        let h = CreateWindowExW(
            0,
            widestring("STATIC").as_ptr(),
            t.as_ptr(),
            s,
            x,
            y,
            cx,
            cy,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        );
        apply_ui_font(parent, h);
        h
    }
}

unsafe fn make_button(
    parent: HWND,
    hinst: HINSTANCE,
    id: u32,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
    text: &str,
) -> HWND {
    let t = widestring(text);
    let s = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW;
    unsafe {
        let h = CreateWindowExW(
            0,
            widestring("BUTTON").as_ptr(),
            t.as_ptr(),
            s,
            x,
            y,
            cx,
            cy,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        );
        apply_ui_font(parent, h);
        h
    }
}

unsafe fn make_toggle(
    parent: HWND,
    hinst: HINSTANCE,
    id: u32,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
    text: &str,
) -> HWND {
    unsafe { make_button(parent, hinst, id, x, y, cx, cy, text) }
}

unsafe fn make_edit(
    parent: HWND,
    hinst: HINSTANCE,
    id: u32,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
) -> HWND {
    let s = WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32;
    unsafe {
        let h = CreateWindowExW(
            0,
            widestring("EDIT").as_ptr(),
            ptr::null(),
            s,
            x,
            y,
            cx,
            cy,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        );
        apply_ui_font(parent, h);
        h
    }
}

pub unsafe fn refresh_main_window(hwnd: HWND) {
    let Some(app) = APP_STATE.get() else {
        return;
    };
    let (cfg, sun_cache, coords, coords_source, location_status, fetching_coords) = {
        let Ok(st) = app.lock() else {
            return;
        };
        (
            st.cfg.clone(),
            st.sun_cache,
            st.coords,
            st.coords_source,
            st.location_status.clone(),
            st.fetching_coords,
        )
    };

    let mode = cfg.mode.clone();

    unsafe {
        let cur_theme = theme::get_theme().unwrap_or(Theme::Light);
        let theme_text = match cur_theme {
            Theme::Light => "Light mode",
            Theme::Dark => "Dark mode",
        };
        if let Some(h) = hwnd_opt(hwnd, ID_LBL_THEME) {
            SetWindowTextW(h, widestring(&format!("Current: {theme_text}")).as_ptr());
        }

        if let Some(icon_h) = hwnd_opt(hwnd, ID_LBL_ICON) {
            let k = dpi_scale_for_window(hwnd);
            let hicon = crate::icon::load_icon((48.0 * k).round() as i32);
            if !hicon.is_null() {
                SendMessageW(icon_h, STM_SETICON, hicon as WPARAM, 0);
            }
        }

        if let Some(h) = hwnd_opt(hwnd, ID_LBL_MODE) {
            let line = match mode.as_str() {
                "sun" => match sun_cache {
                    Some(s) => format!(
                        "Follow sunrise/sunset · Sunrise {} · Sunset {}",
                        fmt_hm(s.sunrise),
                        fmt_hm(s.sunset)
                    ),
                    None => "Follow sunrise/sunset (calculating...)".into(),
                },
                "schedule" => format!("Scheduled switching · Light {} · Dark {}", cfg.light_time, cfg.dark_time),
                "off" => "Paused automatic switching (manual control)".into(),
                other => format!("Mode: {other}"),
            };
            SetWindowTextW(h, widestring(&line).as_ptr());
        }

        if let Some(h) = hwnd_opt(hwnd, ID_LBL_LOCATION) {
            let manual_text_present = edit_has_text(hwnd, ID_EDIT_LATITUDE)
                || edit_has_text(hwnd, ID_EDIT_LONGITUDE);

            let loc_line = match manual_coordinates(hwnd) {
                Some((lat, lon)) => {
                    format!("Location: {lat:.2}°, {lon:.2}°（Manual configuration）")
                }
                None if manual_text_present => {
                    "Location: Enter both coordinates (lat -90..90, lon -180..180)".into()
                }
                None => match coords {
                    Some((lat, lon)) => {
                        let src = match coords_source {
                            CoordsSource::Config => "Manual configuration",
                            CoordsSource::System => "System location",
                            CoordsSource::CachedFile => "Previous cache",
                            CoordsSource::None => "Unknown",
                        };
                        format!("Location: {lat:.2}°, {lon:.2}°（{src}）")
                    }
                    None => match location_status.as_deref() {
                        Some("Disabled") => "Location: System location permissions not enabled".into(),
                        Some("NotAvailable") => "Location: Location service unavailable, can be filled manually in config.toml".into(),
                        Some(_) => "Location: Failed to fetch, please click the refresh button on the right to try again".into(),
                        None if fetching_coords => "Location: Fetching system location...".into(),
                        None => "Location: Not yet fetched".into(),
                    },
                },
            };
            SetWindowTextW(h, widestring(&loc_line).as_ptr());

            if let Some(btn) = hwnd_opt(hwnd, ID_BTN_OPEN_LOCATION_SETTINGS) {
                // Show button only when no manual coordinates are set AND system location is disabled
                let has_manual = manual_text_present;
                let show_btn = !has_manual && location_status.as_deref() == Some("Disabled");
                ShowWindow(btn, if show_btn { SW_SHOWNORMAL } else { SW_HIDE });
            }
        }

        if let Some(h) = hwnd_opt(hwnd, ID_LBL_NEXT) {
            let now = Local::now().naive_local().time();
            let next_line = match mode.as_str() {
                "sun" => match sun_cache {
                    Some(s) => next_action_sun(now, &s),
                    None => "Next action: Waiting for location information".into(),
                },
                "schedule" => next_action_sched(now, &cfg.light_time, &cfg.dark_time),
                "off" => "Next action: Paused (manual switching only)".into(),
                _ => "Next action: --".into(),
            };
            SetWindowTextW(h, widestring(&next_line).as_ptr());
        }

        let enable = mode == "schedule";
        if let Some(light_h) = hwnd_opt(hwnd, ID_EDIT_LIGHT) {
            send_message_enable(light_h, enable);
            SetWindowTextW(light_h, widestring(&cfg.light_time).as_ptr());
        }
        if let Some(dark_h) = hwnd_opt(hwnd, ID_EDIT_DARK) {
            send_message_enable(dark_h, enable);
            SetWindowTextW(dark_h, widestring(&cfg.dark_time).as_ptr());
        }
        if let Some(save_h) = hwnd_opt(hwnd, ID_BTN_SAVE_TIME) {
            send_message_enable(save_h, enable);
        }

        if let Some(h) = hwnd_opt(hwnd, ID_LBL_HINT) {
            SetWindowTextW(
                h,
                widestring(&format!(
                    "Check every {} seconds · Right-click system tray icon for quick switching",
                    cfg.check_interval_secs
                ))
                .as_ptr(),
            );
        }
    }
}

unsafe fn send_message_enable(h: HWND, enable: bool) {
    const WM_ENABLE: u32 = 0x000A;
    unsafe { SendMessageW(h, WM_ENABLE, enable as WPARAM, 0) };
}

fn hwnd_opt(parent: HWND, id: u32) -> Option<HWND> {
    let h = unsafe { GetDlgItem(parent, id as i32) };
    if h.is_null() { None } else { Some(h) }
}

fn read_edit_f64(parent: HWND, id: u32) -> Option<f64> {
    let h = hwnd_opt(parent, id)?;
    let mut buf = [0u16; 128];
    let len = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return None;
    }
    String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .parse()
        .ok()
}

fn edit_has_text(parent: HWND, id: u32) -> bool {
    let Some(h) = hwnd_opt(parent, id) else {
        return false;
    };
    let mut buf = [0u16; 2];
    unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) > 0 }
}

pub fn manual_coordinates(hwnd: HWND) -> Option<(f64, f64)> {
    let latitude = read_edit_f64(hwnd, ID_EDIT_LATITUDE)?;
    let longitude = read_edit_f64(hwnd, ID_EDIT_LONGITUDE)?;
    if !latitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !longitude.is_finite()
        || !(-180.0..=180.0).contains(&longitude)
    {
        return None;
    }
    Some((latitude, longitude))
}

fn fmt_hm(h: f64) -> String {
    let hh = h as u32;
    let mm = (((h - hh as f64) * 60.0) as u32) % 60;
    format!("{hh:02}:{mm:02}")
}

fn next_action_sun(now: NaiveTime, st: &sun::SunTimes) -> String {
    let nh = now.hour() as f64 + now.minute() as f64 / 60.0;
    if st.always_light {
        return "Next action: Polar day (always light)".into();
    }
    if st.always_dark {
        return "Next action: Polar night (always dark)".into();
    }
    if nh < st.sunrise {
        format!("Next action: {} switch to light", fmt_hm(st.sunrise))
    } else if nh < st.sunset {
        format!("Next action: {} switch to dark", fmt_hm(st.sunset))
    } else {
        format!("Next action: Tomorrow {} switch to light", fmt_hm(st.sunrise))
    }
}

fn next_action_sched(now: NaiveTime, light_s: &str, dark_s: &str) -> String {
    let Ok(lt) = crate::state::parse_hm(light_s) else {
        return "Next action: Please check time format".into();
    };
    let Ok(dt) = crate::state::parse_hm(dark_s) else {
        return "Next action: Please check time format".into();
    };
    if lt <= dt {
        if now < lt {
            format!("Next action: {light_s} switch to light")
        } else if now < dt {
            format!("Next action: {dark_s} switch to dark")
        } else {
            format!("Next action: Tomorrow {light_s} switch to light")
        }
    } else if now < dt {
        format!("Next action: {dark_s} switch to dark")
    } else if now < lt {
        format!("Next action: {light_s} switch to light")
    } else {
        format!("Next action: Tomorrow {dark_s} switch to dark")
    }
}
