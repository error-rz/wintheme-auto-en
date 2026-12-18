use chrono::{Local, NaiveTime, Timelike};
use std::ptr;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, GetClientRect, GetDlgItem, GetWindowTextW, HMENU,
    SendMessageW, SetWindowTextW, ShowWindow, SW_HIDE, SW_SHOWNORMAL, WM_SETFONT,
};

use crate::i18n;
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
pub const ID_LBL_LANGUAGE: u32 = 216;

pub const ID_EDIT_LIGHT: u32 = 210;
pub const ID_EDIT_DARK: u32 = 211;
pub const ID_BTN_SAVE_TIME: u32 = 212;
pub const ID_EDIT_LATITUDE: u32 = 214;
pub const ID_EDIT_LONGITUDE: u32 = 215;
pub const ID_CMB_LANGUAGE: u32 = 217;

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
const WS_VSCROLL: u32 = 0x00200000;
const SS_LEFT: u32 = 0x00000000;
const SS_ICON: u32 = 0x00000003;
const SS_CENTERIMAGE: u32 = 0x00000200;
const BS_OWNERDRAW: u32 = 0x0000000B;
const STM_SETICON: u32 = 0x0170;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const CB_ADDSTRING: u32 = 0x0143;
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;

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
            | ID_LBL_LATITUDE
            | ID_LBL_LONGITUDE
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

    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if unsafe { GetClientRect(parent, &mut client) } == 0 {
        crate::state::log("GetClientRect failed while laying out the main window");
        return;
    }

    let card_mx = s(18);
    let card_w = client.right - client.left - card_mx * 2;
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
            &i18n::text("theme.current"),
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
            &i18n::text("mode.placeholder"),
        );
        make_button(
            parent,
            hinst,
            ID_BTN_TOGGLE,
            inner_mx + inner_w - toggle_w,
            s(43),
            toggle_w,
            toggle_h,
            &i18n::text("button.switch_now"),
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
            &i18n::text("mode.sun"),
        );
        make_button(
            parent,
            hinst,
            ID_BTN_MODE_SCHED,
            inner_mx + pill_w + pill_gap,
            pill_y,
            pill_w,
            pill_h,
            &i18n::text("mode.schedule"),
        );
        make_button(
            parent,
            hinst,
            ID_BTN_MODE_OFF,
            inner_mx + (pill_w + pill_gap) * 2,
            pill_y,
            pill_w,
            pill_h,
            &i18n::text("mode.off"),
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
            &i18n::text("coordinates.latitude"),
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
            &i18n::text("coordinates.longitude"),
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
            &i18n::text("location.placeholder"),
        );
        let loc_btn = make_button(
            parent,
            hinst,
            ID_BTN_OPEN_LOCATION_SETTINGS,
            inner_mx + inner_w - loc_btn_w,
            s(182),
            loc_btn_w,
            s(30),
            &i18n::text("location.open_settings"),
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
            &i18n::text("next.placeholder"),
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
            &i18n::text("settings.light_color"),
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
            &i18n::text("settings.dark_color"),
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
            &i18n::text("settings.save_time"),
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
            &i18n::text("settings.autostart"),
        );
        let sub_h = make_toggle(
            parent,
            hinst,
            ID_CHK_START_MINIMIZED,
            inner_mx + s(18),
            s(372),
            inner_w - s(18),
            sw_h,
            &i18n::text("settings.start_minimized"),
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
            &i18n::text("settings.night_light"),
        );
        make_toggle(
            parent,
            hinst,
            ID_CHK_NOTIFICATIONS,
            inner_mx,
            s(444),
            inner_w,
            sw_h,
            &i18n::text("settings.notifications"),
        );

        // ---- Bottom tips and action bar (y: 498 .. 580) ----
        make_static(
            parent,
            hinst,
            ID_LBL_HINT,
            SS_LEFT,
            card_mx,
            s(498),
            card_w - s(210),
            s(22),
            &i18n::text("hint"),
        );

        let bar_y = s(530);
        let bar_h = s(34);
        let gap = s(8);
        let btn_w = (card_w - gap * 4) / 5;
        let labels = [
            (ID_BTN_CHECK, "button.refresh"),
            (ID_BTN_OPEN_CFG, "button.configuration"),
            (ID_BTN_ABOUT, "button.about"),
            (ID_BTN_HIDE, "button.hide"),
            (ID_BTN_EXIT, "button.exit"),
        ];
        for (idx, (id, key)) in labels.into_iter().enumerate() {
            make_button(
                parent,
                hinst,
                id,
                card_mx + (btn_w + gap) * idx as i32,
                bar_y,
                btn_w,
                bar_h,
                &i18n::text(key),
            );
        }

        make_static(
            parent,
            hinst,
            ID_LBL_LANGUAGE,
            SS_LEFT | SS_CENTERIMAGE,
            card_mx + card_w - s(198),
            s(498),
            s(58),
            s(24),
            &i18n::text("settings.language"),
        );
        let language_combo = make_combo(
            parent,
            hinst,
            ID_CMB_LANGUAGE,
            card_mx + card_w - s(136),
            s(494),
            s(128),
            s(150),
        );
        let languages = i18n::available_languages();
        let selected = i18n::selected_language();
        let mut selected_index = 0usize;
        for (index, language) in languages.iter().enumerate() {
            let name = widestring(&language.language_name);
            SendMessageW(
                language_combo,
                CB_ADDSTRING,
                0,
                name.as_ptr() as isize,
            );
            if language.language_code == selected {
                selected_index = index;
            }
        }
        SendMessageW(
            language_combo,
            CB_SETCURSEL,
            selected_index as WPARAM,
            0,
        );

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

unsafe fn make_combo(
    parent: HWND,
    hinst: HINSTANCE,
    id: u32,
    x: i32,
    y: i32,
    cx: i32,
    cy: i32,
) -> HWND {
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST;
    unsafe {
        let control = CreateWindowExW(
            0,
            widestring("COMBOBOX").as_ptr(),
            ptr::null(),
            style,
            x,
            y,
            cx,
            cy,
            parent,
            id as usize as HMENU,
            hinst,
            ptr::null(),
        );
        apply_ui_font(parent, control);
        control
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
        let localized_controls = [
            (ID_BTN_TOGGLE, "button.switch_now"),
            (ID_BTN_MODE_SUN, "mode.sun"),
            (ID_BTN_MODE_SCHED, "mode.schedule"),
            (ID_BTN_MODE_OFF, "mode.off"),
            (ID_LBL_LATITUDE, "coordinates.latitude"),
            (ID_LBL_LONGITUDE, "coordinates.longitude"),
            (ID_BTN_OPEN_LOCATION_SETTINGS, "location.open_settings"),
            (ID_LBL_LIGHT, "settings.light_color"),
            (ID_LBL_DARK, "settings.dark_color"),
            (ID_BTN_SAVE_TIME, "settings.save_time"),
            (ID_CHK_AUTOSTART, "settings.autostart"),
            (ID_CHK_START_MINIMIZED, "settings.start_minimized"),
            (ID_CHK_NIGHT_LIGHT, "settings.night_light"),
            (ID_CHK_NOTIFICATIONS, "settings.notifications"),
            (ID_LBL_HINT, "hint"),
            (ID_BTN_CHECK, "button.refresh"),
            (ID_BTN_OPEN_CFG, "button.configuration"),
            (ID_BTN_ABOUT, "button.about"),
            (ID_BTN_HIDE, "button.hide"),
            (ID_BTN_EXIT, "button.exit"),
            (ID_LBL_LANGUAGE, "settings.language"),
        ];
        for (id, key) in localized_controls {
            if let Some(control) = hwnd_opt(hwnd, id) {
                SetWindowTextW(control, widestring(&i18n::text(key)).as_ptr());
            }
        }

        let cur_theme = theme::get_theme().unwrap_or(Theme::Light);
        let theme_text = match cur_theme {
            Theme::Light => i18n::text("theme.light"),
            Theme::Dark => i18n::text("theme.dark"),
        };
        if let Some(h) = hwnd_opt(hwnd, ID_LBL_THEME) {
            SetWindowTextW(
                h,
                widestring(&i18n::format("theme.current", &[("theme", &theme_text)])).as_ptr(),
            );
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
                    Some(s) => i18n::format(
                        "mode.sun_summary",
                        &[
                            ("sunrise", &fmt_hm(s.sunrise)),
                            ("sunset", &fmt_hm(s.sunset)),
                        ],
                    ),
                    None => i18n::text("mode.sun_calculating"),
                },
                "schedule" => i18n::format(
                    "mode.schedule_summary",
                    &[("light", &cfg.light_time), ("dark", &cfg.dark_time)],
                ),
                "off" => i18n::text("mode.paused"),
                other => i18n::format("mode.unknown", &[("mode", other)]),
            };
            SetWindowTextW(h, widestring(&line).as_ptr());
        }

        if let Some(h) = hwnd_opt(hwnd, ID_LBL_LOCATION) {
            let manual_text_present = edit_has_text(hwnd, ID_EDIT_LATITUDE)
                || edit_has_text(hwnd, ID_EDIT_LONGITUDE);

            let loc_line = match manual_coordinates(hwnd) {
                Some((lat, lon)) => i18n::format(
                    "location.manual",
                    &[
                        ("latitude", &format!("{lat:.2}")),
                        ("longitude", &format!("{lon:.2}")),
                    ],
                ),
                None if manual_text_present => i18n::text("location.invalid"),
                None => match coords {
                    Some((lat, lon)) => {
                        let src = match coords_source {
                            CoordsSource::Config => i18n::text("location.manual_source"),
                            CoordsSource::System => i18n::text("location.system"),
                            CoordsSource::CachedFile => i18n::text("location.cached"),
                            CoordsSource::None => i18n::text("location.unknown"),
                        };
                        i18n::format(
                            "location.source",
                            &[
                                ("latitude", &format!("{lat:.2}")),
                                ("longitude", &format!("{lon:.2}")),
                                ("source", &src),
                            ],
                        )
                    }
                    None => match location_status.as_deref() {
                        Some("Disabled") => i18n::text("location.disabled"),
                        Some("NotAvailable") => i18n::text("location.unavailable"),
                        Some(_) => i18n::text("location.failed"),
                        None if fetching_coords => i18n::text("location.fetching"),
                        None => i18n::text("location.not_fetched"),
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
                    None => i18n::text("next.waiting_location"),
                },
                "schedule" => next_action_sched(now, &cfg.light_time, &cfg.dark_time),
                "off" => i18n::text("next.paused"),
                _ => i18n::text("next.unknown"),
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
                widestring(&i18n::format(
                    "hint.interval",
                    &[("seconds", &cfg.check_interval_secs.to_string())],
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

pub fn selected_language(parent: HWND) -> Option<String> {
    let control = hwnd_opt(parent, ID_CMB_LANGUAGE)?;
    let index = unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) };
    if index < 0 {
        return None;
    }
    i18n::language_code_at(index as usize)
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
        return i18n::text("next.polar_day");
    }
    if st.always_dark {
        return i18n::text("next.polar_night");
    }
    if nh < st.sunrise {
        i18n::format("next.switch_light", &[("time", &fmt_hm(st.sunrise))])
    } else if nh < st.sunset {
        i18n::format("next.switch_dark", &[("time", &fmt_hm(st.sunset))])
    } else {
        i18n::format(
            "next.tomorrow_switch_light",
            &[("time", &fmt_hm(st.sunrise))],
        )
    }
}

fn next_action_sched(now: NaiveTime, light_s: &str, dark_s: &str) -> String {
    let Ok(lt) = crate::state::parse_hm(light_s) else {
        return i18n::text("next.invalid_time");
    };
    let Ok(dt) = crate::state::parse_hm(dark_s) else {
        return i18n::text("next.invalid_time");
    };
    if lt <= dt {
        if now < lt {
            i18n::format("next.switch_light", &[("time", light_s)])
        } else if now < dt {
            i18n::format("next.switch_dark", &[("time", dark_s)])
        } else {
            i18n::format("next.tomorrow_switch_light", &[("time", light_s)])
        }
    } else if now < dt {
        i18n::format("next.switch_dark", &[("time", dark_s)])
    } else if now < lt {
        i18n::format("next.switch_light", &[("time", light_s)])
    } else {
        i18n::format("next.tomorrow_switch_dark", &[("time", dark_s)])
    }
}
