use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, FillRect, FrameRect, HBRUSH, HDC, HFONT, HGDIOBJ,
    PS_SOLID, RoundRect, SRCCOPY, SelectObject, SetBkMode, SetTextColor,
};
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;

use crate::gui;
use crate::state::{APP_STATE, SUB_ANIM_ACTIVE, SUB_ANIM_FRAME, SUB_ANIM_FRAMES, chk_state};
use crate::theme::{self, Theme};
use crate::win32::{dpi_scale_for_system, dpi_scale_for_window, widestring};

// ---- Fluent Design Color Palette（COLORREF: 0x00BBGGRR）----
const BG_LIGHT: u32 = 0x00F3F3F3;
const BG_DARK: u32 = 0x00202020;

const CARD_LIGHT: u32 = 0x00FFFFFF;
const CARD_DARK: u32 = 0x002B2B2B;

const CARD_BORDER_LIGHT: u32 = 0x00E5E5E5;
const CARD_BORDER_DARK: u32 = 0x003A3A3A;

const TEXT_LIGHT: u32 = 0x001A1A1A;
const TEXT_DARK: u32 = 0x00F5F5F5;

const TEXT_MUTED_LIGHT: u32 = 0x00666666;
const TEXT_MUTED_DARK: u32 = 0x00A8A8A8;

const EDIT_LIGHT: u32 = 0x00F9F9F9;
const EDIT_DARK: u32 = 0x00333333;

// Fluent Accent Blue: Light #0067C0 / Dark #4CC2FF
const ACCENT_LIGHT: u32 = 0x00C06700;
const ACCENT_LIGHT_HOVER: u32 = 0x00C57519;
const ACCENT_LIGHT_PRESS: u32 = 0x009E5400;

const ACCENT_DARK: u32 = 0x00FFC24C;
const ACCENT_DARK_HOVER: u32 = 0x00FFCC66;
const ACCENT_DARK_PRESS: u32 = 0x00EBAE38;

const BTN_SEC_LIGHT: u32 = 0x00FBFBFB;
const BTN_SEC_LIGHT_HOVER: u32 = 0x00EFEFEF;
const BTN_SEC_LIGHT_PRESS: u32 = 0x00E2E2E2;
const BTN_SEC_LIGHT_BORDER: u32 = 0x00D8D8D8;

const BTN_SEC_DARK: u32 = 0x00343434;
const BTN_SEC_DARK_HOVER: u32 = 0x00414141;
const BTN_SEC_DARK_PRESS: u32 = 0x00292929;
const BTN_SEC_DARK_BORDER: u32 = 0x00484848;

const BTN_TEXT_DISABLED: u32 = 0x00808080;
const TOGGLE_OFF_BORDER_LIGHT: u32 = 0x00999999;
const TOGGLE_OFF_BORDER_DARK: u32 = 0x009A9A9A;
const TOGGLE_OFF_KNOB_LIGHT: u32 = 0x005F5F5F;
const TOGGLE_OFF_KNOB_DARK: u32 = 0x009A9A9A;
const TOGGLE_OFF_FILL_HOVER_LIGHT: u32 = 0x00F0F0F0;
const TOGGLE_OFF_FILL_HOVER_DARK: u32 = 0x003A3A3A;
const TOGGLE_OFF_BORDER_HOVER_LIGHT: u32 = 0x00868686;
const TOGGLE_OFF_BORDER_HOVER_DARK: u32 = 0x00ADADAD;
const TOGGLE_OFF_KNOB_HOVER_LIGHT: u32 = 0x00484848;
const TOGGLE_OFF_KNOB_HOVER_DARK: u32 = 0x00B5B5B5;
const TOGGLE_KNOB_ON_LIGHT: u32 = 0x00FFFFFF;
const TOGGLE_KNOB_ON_DARK: u32 = 0x00000000;

pub fn is_dark() -> bool {
    theme::get_theme().map(|t| t == Theme::Dark).unwrap_or(false)
}

pub fn bg_color() -> u32 {
    if is_dark() { BG_DARK } else { BG_LIGHT }
}

pub fn card_color() -> u32 {
    if is_dark() { CARD_DARK } else { CARD_LIGHT }
}

pub fn card_border_color() -> u32 {
    if is_dark() {
        CARD_BORDER_DARK
    } else {
        CARD_BORDER_LIGHT
    }
}

pub fn text_color() -> u32 {
    if is_dark() { TEXT_DARK } else { TEXT_LIGHT }
}

pub fn muted_text_color() -> u32 {
    if is_dark() {
        TEXT_MUTED_DARK
    } else {
        TEXT_MUTED_LIGHT
    }
}

pub fn edit_color() -> u32 {
    if is_dark() { EDIT_DARK } else { EDIT_LIGHT }
}

pub fn edit_text_color() -> u32 {
    text_color()
}

static BG_BRUSH: Mutex<Option<isize>> = Mutex::new(None);
static CARD_BRUSH: Mutex<Option<isize>> = Mutex::new(None);
static EDIT_BRUSH: Mutex<Option<isize>> = Mutex::new(None);

fn ensure_brush(slot: &'static Mutex<Option<isize>>, color: u32) -> HBRUSH {
    let mut g = slot.lock().unwrap();
    if let Some(h) = *g
        && h != 0
    {
        return h as HBRUSH;
    }
    let h = unsafe { CreateSolidBrush(color) };
    *g = Some(h as isize);
    h
}

pub fn win_brush() -> HBRUSH {
    ensure_brush(&BG_BRUSH, bg_color())
}

pub fn card_brush() -> HBRUSH {
    ensure_brush(&CARD_BRUSH, card_color())
}

pub fn edit_brush() -> HBRUSH {
    ensure_brush(&EDIT_BRUSH, edit_color())
}

pub unsafe fn invalidate_theme_brushes() {
    for slot in [&BG_BRUSH, &CARD_BRUSH, &EDIT_BRUSH] {
        if let Ok(mut g) = slot.lock() {
            if let Some(h) = *g
                && h != 0
            {
                unsafe { DeleteObject(h as HGDIOBJ) };
            }
            *g = None;
        }
    }
}

// ---- Font Cache ----
static UI_FONT: OnceLock<usize> = OnceLock::new();
static TITLE_FONT: OnceLock<usize> = OnceLock::new();
static MENU_FONT: OnceLock<usize> = OnceLock::new();

fn make_font(px: i32, weight: i32) -> HFONT {
    let name = widestring("Microsoft YaHei UI");
    unsafe {
        CreateFontW(
            px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            0x86, // GB2312_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            name.as_ptr(),
        )
    }
}

pub fn ui_font(k: f64) -> HFONT {
    (*UI_FONT.get_or_init(|| make_font((17.0 * k).round() as i32, 400) as usize)) as HFONT
}

pub fn title_font(k: f64) -> HFONT {
    (*TITLE_FONT.get_or_init(|| make_font((24.0 * k).round() as i32, 600) as usize)) as HFONT
}

pub fn menu_font() -> HFONT {
    (*MENU_FONT.get_or_init(|| {
        let k = dpi_scale_for_system();
        make_font((18.0 * k).round() as i32, 400) as usize
    })) as HFONT
}

/// Draw a Windows 11-style rounded-corner card (filled with a 1px stroke) within the specified rectangle.
pub unsafe fn draw_rounded_card(hdc: HDC, r: RECT, radius: i32, fill: u32, border: u32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID as i32, 1, border);
        let old_brush = SelectObject(hdc, brush as HGDIOBJ);
        let old_pen = SelectObject(hdc, pen as HGDIOBJ);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        DeleteObject(brush as HGDIOBJ);
        DeleteObject(pen as HGDIOBJ);
    }
}

fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xFF) as f32;
        let cb = ((b >> shift) & 0xFF) as f32;
        ((ca + (cb - ca) * t).round() as u32).min(255) << shift
    };
    mix(0) | mix(8) | mix(16)
}

// ---- GDI+ Anti-aliased vector drawing (for shapes such as switches that require smooth edges)----
mod gp {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::OnceLock;
    use windows_sys::Win32::Graphics::Gdi::HDC;

    type GpGraphics = *mut c_void;
    type GpBrush = *mut c_void;
    type GpPath = *mut c_void;
    type GpPen = *mut c_void;

    #[repr(C)]
    struct GdiplusStartupInput {
        version: u32,
        debug_event_callback: *const c_void,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }

    #[link(name = "gdiplus")]
    unsafe extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdipCreateFromHDC(hdc: HDC, graphics: *mut GpGraphics) -> i32;
        fn GdipDeleteGraphics(graphics: GpGraphics) -> i32;
        fn GdipSetPageUnit(graphics: GpGraphics, unit: i32) -> i32;
        fn GdipSetSmoothingMode(graphics: GpGraphics, mode: i32) -> i32;
        fn GdipSetPixelOffsetMode(graphics: GpGraphics, mode: i32) -> i32;
        fn GdipCreateSolidFill(color: u32, brush: *mut GpBrush) -> i32;
        fn GdipDeleteBrush(brush: GpBrush) -> i32;
        fn GdipCreatePath(fill_mode: i32, path: *mut GpPath) -> i32;
        fn GdipDeletePath(path: GpPath) -> i32;
        fn GdipAddPathArc(
            path: GpPath,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            start_angle: f32,
            sweep_angle: f32,
        ) -> i32;
        fn GdipClosePathFigure(path: GpPath) -> i32;
        fn GdipFillPath(graphics: GpGraphics, brush: GpBrush, path: GpPath) -> i32;
        fn GdipFillEllipse(
            graphics: GpGraphics,
            brush: GpBrush,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
        ) -> i32;
        fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut GpPen) -> i32;
        fn GdipDeletePen(pen: GpPen) -> i32;
        fn GdipDrawPath(graphics: GpGraphics, pen: GpPen, path: GpPath) -> i32;
        fn GdipSetPenLineJoin(pen: GpPen, line_join: i32) -> i32;
    }

    static STARTED: OnceLock<bool> = OnceLock::new();

    fn ensure_started() -> bool {
        *STARTED.get_or_init(|| unsafe {
            let input = GdiplusStartupInput {
                version: 1,
                debug_event_callback: ptr::null(),
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            let mut token: usize = 0;
            GdiplusStartup(&mut token, &input, ptr::null_mut()) == 0
        })
    }

    /// COLORREF (0x00BBGGRR) -> GDI+ ARGB (0xAARRGGBB)
    fn argb(colorref: u32) -> u32 {
        let r = colorref & 0xFF;
        let g = (colorref >> 8) & 0xFF;
        let b = (colorref >> 16) & 0xFF;
        0xFF00_0000 | (r << 16) | (g << 8) | b
    }

    unsafe fn round_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> GpPath {
        unsafe {
            let mut path: GpPath = ptr::null_mut();
            if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
                return ptr::null_mut();
            }
            let r = radius.clamp(0.0, w.min(h) * 0.5);
            let d = r * 2.0;
            // When four 90° arcs are joined clockwise, GdipAddPathArc automatically fills in the connecting straight lines.
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            path
        }
    }

    pub struct Canvas(GpGraphics);

    impl Canvas {
        pub unsafe fn new(hdc: HDC) -> Option<Self> {
            unsafe {
                if !ensure_started() {
                    return None;
                }
                let mut g: GpGraphics = ptr::null_mut();
                if GdipCreateFromHDC(hdc, &mut g) != 0 || g.is_null() {
                    return None;
                }
                GdipSetPageUnit(g, 2); // UnitPixel
                GdipSetSmoothingMode(g, 4); // SmoothingModeAntiAlias
                GdipSetPixelOffsetMode(g, 2); // PixelOffsetModeHighQuality
                Some(Canvas(g))
            }
        }

        pub unsafe fn fill_round_rect(
            &self,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            radius: f32,
            colorref: u32,
        ) {
            unsafe {
                let path = round_rect_path(x, y, w, h, radius);
                if path.is_null() {
                    return;
                }
                let mut brush: GpBrush = ptr::null_mut();
                if GdipCreateSolidFill(argb(colorref), &mut brush) == 0 && !brush.is_null() {
                    GdipFillPath(self.0, brush, path);
                    GdipDeleteBrush(brush);
                }
                GdipDeletePath(path);
            }
        }

        pub unsafe fn stroke_round_rect(
            &self,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            radius: f32,
            width: f32,
            colorref: u32,
        ) {
            unsafe {
                let path = round_rect_path(x, y, w, h, radius);
                if path.is_null() {
                    return;
                }
                let mut pen: GpPen = ptr::null_mut();
                if GdipCreatePen1(argb(colorref), width.max(0.5), 2, &mut pen) == 0
                    && !pen.is_null()
                {
                    GdipSetPenLineJoin(pen, 2); // LineJoinRound
                    GdipDrawPath(self.0, pen, path);
                    GdipDeletePen(pen);
                }
                GdipDeletePath(path);
            }
        }

        pub unsafe fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, colorref: u32) {
            unsafe {
                let mut brush: GpBrush = ptr::null_mut();
                if GdipCreateSolidFill(argb(colorref), &mut brush) == 0 && !brush.is_null() {
                    GdipFillEllipse(self.0, brush, x, y, w, h);
                    GdipDeleteBrush(brush);
                }
            }
        }
    }

    impl Drop for Canvas {
        fn drop(&mut self) {
            unsafe { GdipDeleteGraphics(self.0) };
        }
    }
}

// ---- WinUI 3 Smooth animation style (16 ms / 60fps，ease-out cubic）----
#[derive(Clone, Copy)]
struct AnimTrack {
    id: u32,
    start: f32,
    current: f32,
    target: f32,
    step: u8,
    total_steps: u8,
}

static ANIM_TRACKS: Mutex<Vec<AnimTrack>> = Mutex::new(Vec::new());

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub fn init_ui_anims(autostart: bool, start_min: bool, night_light: bool, notifications: bool, mode: &str) {
    let mut g = ANIM_TRACKS.lock().unwrap();
    *g = vec![
        AnimTrack {
            id: gui::ID_CHK_AUTOSTART,
            start: if autostart { 1.0 } else { 0.0 },
            current: if autostart { 1.0 } else { 0.0 },
            target: if autostart { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_CHK_START_MINIMIZED,
            start: if start_min { 1.0 } else { 0.0 },
            current: if start_min { 1.0 } else { 0.0 },
            target: if start_min { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_CHK_NIGHT_LIGHT,
            start: if night_light { 1.0 } else { 0.0 },
            current: if night_light { 1.0 } else { 0.0 },
            target: if night_light { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_CHK_NOTIFICATIONS,
            start: if notifications { 1.0 } else { 0.0 },
            current: if notifications { 1.0 } else { 0.0 },
            target: if notifications { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_BTN_MODE_SUN,
            start: if mode == "sun" { 1.0 } else { 0.0 },
            current: if mode == "sun" { 1.0 } else { 0.0 },
            target: if mode == "sun" { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_BTN_MODE_SCHED,
            start: if mode == "schedule" { 1.0 } else { 0.0 },
            current: if mode == "schedule" { 1.0 } else { 0.0 },
            target: if mode == "schedule" { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
        AnimTrack {
            id: gui::ID_BTN_MODE_OFF,
            start: if mode == "off" { 1.0 } else { 0.0 },
            current: if mode == "off" { 1.0 } else { 0.0 },
            target: if mode == "off" { 1.0 } else { 0.0 },
            step: 0,
            total_steps: 0,
        },
    ];
}

pub fn trigger_anim(id: u32, target_on: bool) {
    let mut g = ANIM_TRACKS.lock().unwrap();
    let target = if target_on { 1.0 } else { 0.0 };
    if let Some(t) = g.iter_mut().find(|t| t.id == id) {
        t.start = t.current;
        t.target = target;
        t.step = 0;
        t.total_steps = 10; // ~160ms @ 60fps
    } else {
        g.push(AnimTrack {
            id,
            start: 1.0 - target,
            current: 1.0 - target,
            target,
            step: 0,
            total_steps: 10,
        });
    }
}

pub fn trigger_mode_anims(mode: &str) {
    trigger_anim(gui::ID_BTN_MODE_SUN, mode == "sun");
    trigger_anim(gui::ID_BTN_MODE_SCHED, mode == "schedule");
    trigger_anim(gui::ID_BTN_MODE_OFF, mode == "off");
}

/// Advances the animation by one frame, returns the IDs of the controls that need to be redrawn, and indicates whether any animations are still in progress.
pub fn step_ui_anims() -> (Vec<u32>, bool) {
    let mut g = ANIM_TRACKS.lock().unwrap();
    let mut dirty = Vec::new();
    let mut any_active = false;
    for t in g.iter_mut() {
        if t.total_steps > 0 && t.step < t.total_steps {
            t.step += 1;
            let raw = t.step as f32 / t.total_steps as f32;
            let eased = ease_out_cubic(raw);
            t.current = t.start + (t.target - t.start) * eased;
            dirty.push(t.id);
            if t.step < t.total_steps {
                any_active = true;
            } else {
                t.current = t.target;
                t.total_steps = 0;
            }
        }
    }
    (dirty, any_active)
}

fn anim_value(id: u32, fallback: f32) -> f32 {
    ANIM_TRACKS
        .lock()
        .ok()
        .and_then(|g| g.iter().find(|t| t.id == id).map(|t| t.current))
        .unwrap_or(fallback)
}

/// In-Memory Double-Buffering Rendering Support: Eliminates flickering during animation redraws.
unsafe fn with_double_buffer<F: FnOnce(HDC, RECT)>(hdc: HDC, rc: RECT, draw: F) {
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        if mem_dc.is_null() {
            draw(hdc, rc);
            return;
        }
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        if bmp.is_null() {
            DeleteDC(mem_dc);
            draw(hdc, rc);
            return;
        }
        let old_bmp = SelectObject(mem_dc, bmp as HGDIOBJ);
        let local_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        draw(mem_dc, local_rc);
        BitBlt(hdc, rc.left, rc.top, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem_dc);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnRole {
    Primary,
    ModePill { active: bool },
    Secondary,
}

fn classify_button(ctl_id: u32) -> BtnRole {
    if ctl_id == gui::ID_BTN_TOGGLE {
        return BtnRole::Primary;
    }
    let mode = APP_STATE
        .get()
        .and_then(|s| s.lock().ok())
        .map(|st| st.cfg.mode.clone())
        .unwrap_or_default();
    match ctl_id {
        gui::ID_BTN_MODE_SUN => BtnRole::ModePill {
            active: mode == "sun",
        },
        gui::ID_BTN_MODE_SCHED => BtnRole::ModePill {
            active: mode == "schedule",
        },
        gui::ID_BTN_MODE_OFF => BtnRole::ModePill {
            active: mode == "off",
        },
        _ => BtnRole::Secondary,
    }
}

pub unsafe fn draw_owner_button(lparam: LPARAM, inside_card: bool) -> LRESULT {
    if lparam == 0 {
        return 0;
    }
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
        let dis = &*(lparam as *const DRAWITEMSTRUCT);
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let dark = is_dark();
        let disabled = (dis.itemState & 0x0004) != 0;
        let pressed = (dis.itemState & 0x0001) != 0;
        let hot = (dis.itemState & 0x0040) != 0;
        let focused = (dis.itemState & 0x0010) != 0;

        let role = classify_button(dis.CtlID);
        let accent_bg = if dark {
            if pressed {
                ACCENT_DARK_PRESS
            } else if hot {
                ACCENT_DARK_HOVER
            } else {
                ACCENT_DARK
            }
        } else if pressed {
            ACCENT_LIGHT_PRESS
        } else if hot {
            ACCENT_LIGHT_HOVER
        } else {
            ACCENT_LIGHT
        };
        let accent_fg = if dark { 0x00000000 } else { 0x00FFFFFF };

        let sec_bg = if dark {
            if pressed {
                BTN_SEC_DARK_PRESS
            } else if hot {
                BTN_SEC_DARK_HOVER
            } else {
                BTN_SEC_DARK
            }
        } else if pressed {
            BTN_SEC_LIGHT_PRESS
        } else if hot {
            BTN_SEC_LIGHT_HOVER
        } else {
            BTN_SEC_LIGHT
        };
        let sec_border = if dark {
            BTN_SEC_DARK_BORDER
        } else {
            BTN_SEC_LIGHT_BORDER
        };

        let (bg, border_color, fg) = if disabled {
            (
                if dark { 0x002A2A2A } else { 0x00EDEDED },
                if dark { 0x00383838 } else { 0x00DCDCDC },
                BTN_TEXT_DISABLED,
            )
        } else {
            match role {
                BtnRole::Primary => (accent_bg, accent_bg, accent_fg),
                BtnRole::ModePill { active } => {
                    let t = anim_value(dis.CtlID, if active { 1.0 } else { 0.0 });
                    (
                        lerp_color(sec_bg, accent_bg, t),
                        lerp_color(sec_border, accent_bg, t),
                        lerp_color(text_color(), accent_fg, t),
                    )
                }
                BtnRole::Secondary => (sec_bg, sec_border, text_color()),
            }
        };

        let outer_bg = if inside_card { card_color() } else { bg_color() };
        let k = dpi_scale_for_window(dis.hwndItem);
        let radius = (10.0 * k).round() as i32;
        let mut buf = [0u16; 128];
        let n = GetWindowTextW(dis.hwndItem, buf.as_mut_ptr(), buf.len() as i32) as usize;

        with_double_buffer(hdc, rc, |mem_dc, local_rc| {
            let outer_brush = CreateSolidBrush(outer_bg);
            FillRect(mem_dc, &local_rc, outer_brush);
            DeleteObject(outer_brush as HGDIOBJ);

            let mut btn_rc = local_rc;
            if pressed && !disabled {
                // WinUI 3 Pressure-Sensitive Feedback
                btn_rc.left += 1;
                btn_rc.top += 1;
                btn_rc.right -= 1;
                btn_rc.bottom -= 1;
            }
            draw_rounded_card(mem_dc, btn_rc, radius, bg, border_color);

            if focused && !disabled {
                let mut fr = btn_rc;
                fr.left += 2;
                fr.top += 2;
                fr.right -= 2;
                fr.bottom -= 2;
                let fb = CreateSolidBrush(if dark { 0x00888888 } else { 0x00606060 });
                FrameRect(mem_dc, &fr, fb);
                DeleteObject(fb as HGDIOBJ);
            }

            if n > 0 {
                let old_font = SelectObject(mem_dc, ui_font(k) as HGDIOBJ);
                SetBkMode(mem_dc, 1);
                SetTextColor(mem_dc, fg);
                let mut tr = btn_rc;
                DrawTextW(mem_dc, buf.as_ptr(), n as i32, &mut tr, 0x0025);
                SelectObject(mem_dc, old_font);
            }
        });
    }
    1
}

/// Creating a Modern Windows 11 Toggle Switch (Double Buffering + Slider Translation Animation + Color Gradient).
pub unsafe fn draw_owner_toggle(dis: &DRAWITEMSTRUCT) -> LRESULT {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let dark = is_dark();

        let alpha = if dis.CtlID == gui::ID_CHK_START_MINIMIZED && SUB_ANIM_ACTIVE.load(Ordering::Relaxed)
        {
            SUB_ANIM_FRAME.load(Ordering::Relaxed) as f32 / SUB_ANIM_FRAMES as f32
        } else {
            1.0
        };

        let card_bg = card_color();
        let k = dpi_scale_for_window(dis.hwndItem);
        let kf = k as f32;
        let checked = chk_state(dis.CtlID);
        let pos = anim_value(dis.CtlID, if checked { 1.0 } else { 0.0 });
        let hot = (dis.itemState & 0x0040) != 0;
        let pressed = (dis.itemState & 0x0001) != 0;

        let mut buf = [0u16; 128];
        let n = GetWindowTextW(dis.hwndItem, buf.as_mut_ptr(), buf.len() as i32) as usize;

        // WinUI 3 Color Scheme: Light and dark colors are taken from the Fluent palette, respectively
        let accent = if dark { ACCENT_DARK } else { ACCENT_LIGHT };
        let accent_hover = if dark { ACCENT_DARK_HOVER } else { ACCENT_LIGHT_HOVER };
        let accent_press = if dark { ACCENT_DARK_PRESS } else { ACCENT_LIGHT_PRESS };
        let off_border = if dark {
            TOGGLE_OFF_BORDER_DARK
        } else {
            TOGGLE_OFF_BORDER_LIGHT
        };
        let off_knob = if dark {
            TOGGLE_OFF_KNOB_DARK
        } else {
            TOGGLE_OFF_KNOB_LIGHT
        };
        let off_fill_hover = if dark {
            TOGGLE_OFF_FILL_HOVER_DARK
        } else {
            TOGGLE_OFF_FILL_HOVER_LIGHT
        };
        let off_border_hover = if dark {
            TOGGLE_OFF_BORDER_HOVER_DARK
        } else {
            TOGGLE_OFF_BORDER_HOVER_LIGHT
        };
        let off_knob_hover = if dark {
            TOGGLE_OFF_KNOB_HOVER_DARK
        } else {
            TOGGLE_OFF_KNOB_HOVER_LIGHT
        };
        let knob_on = if dark {
            TOGGLE_KNOB_ON_DARK
        } else {
            TOGGLE_KNOB_ON_LIGHT
        };

        let on_fill = if pressed {
            accent_press
        } else if hot {
            accent_hover
        } else {
            accent
        };
        let hovered = hot || pressed;
        let off_fill = if hovered { off_fill_hover } else { card_bg };
        let off_stroke = if hovered { off_border_hover } else { off_border };
        let off_knob_c = if hovered { off_knob_hover } else { off_knob };

        let fill = lerp_color(card_bg, lerp_color(off_fill, on_fill, pos), alpha);
        let stroke = lerp_color(card_bg, lerp_color(off_stroke, on_fill, pos), alpha);
        let knob_c = lerp_color(card_bg, lerp_color(off_knob_c, knob_on, pos), alpha);

        with_double_buffer(hdc, rc, |mem_dc, local_rc| {
            let bg_brush = CreateSolidBrush(card_bg);
            FillRect(mem_dc, &local_rc, bg_brush);
            DeleteObject(bg_brush as HGDIOBJ);

            // WinUI 3 Geometry (100% DPI): 40×20 capsule rail, slider diameter 12, inner margin 4
            let sw_w = 40.0 * kf;
            let sw_h = 20.0 * kf;
            let sw_right = local_rc.right as f32 - 2.0 * kf;
            let sw_left = sw_right - sw_w;
            let sw_top = local_rc.top as f32
                + (local_rc.bottom as f32 - local_rc.top as f32 - sw_h) * 0.5;

            if let Some(canvas) = gp::Canvas::new(mem_dc) {
                let radius = sw_h * 0.5;
                canvas.fill_round_rect(sw_left, sw_top, sw_w, sw_h, radius, fill);
                let stroke_w = (1.0 * kf).max(1.0);
                // Indent the stroke path by half the line width so that the outer edge of the stroke aligns with the fill area.
                canvas.stroke_round_rect(
                    sw_left + stroke_w * 0.5,
                    sw_top + stroke_w * 0.5,
                    sw_w - stroke_w,
                    sw_h - stroke_w,
                    (sw_h - stroke_w) * 0.5,
                    stroke_w,
                    stroke,
                );

                let pad = 4.0 * kf;
                let knob_d = sw_h - pad * 2.0;
                let travel = sw_w - pad * 2.0 - knob_d;
                let knob_x = sw_left + pad + travel * pos;
                let knob_y = sw_top + pad;

                // WinUI 3 The slider stretches slightly sideways when pressed.
                let stretch = if pressed { 3.0 * kf } else { 0.0 };
                let (knob_l, knob_r) = if pos > 0.5 {
                    (knob_x - stretch, knob_x + knob_d)
                } else {
                    (knob_x, knob_x + knob_d + stretch)
                };
                if stretch > 0.0 {
                    canvas.fill_round_rect(
                        knob_l,
                        knob_y,
                        knob_r - knob_l,
                        knob_d,
                        knob_d * 0.5,
                        knob_c,
                    );
                } else {
                    canvas.fill_ellipse(knob_x, knob_y, knob_d, knob_d, knob_c);
                }
            }

            if n > 0 {
                let old_font = SelectObject(mem_dc, ui_font(k) as HGDIOBJ);
                let fg = if hot {
                    text_color()
                } else if dis.CtlID == gui::ID_CHK_START_MINIMIZED {
                    muted_text_color()
                } else {
                    text_color()
                };
                let fg = lerp_color(card_bg, fg, alpha);
                SetBkMode(mem_dc, 1);
                SetTextColor(mem_dc, fg);
                let mut tr = RECT {
                    left: local_rc.left,
                    top: local_rc.top,
                    right: (sw_left - 10.0 * kf).round() as i32,
                    bottom: local_rc.bottom,
                };
                DrawTextW(mem_dc, buf.as_ptr(), n as i32, &mut tr, 0x0024);
                SelectObject(mem_dc, old_font);
            }
        });
    }
    1
}
