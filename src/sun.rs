use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use std::f64::consts::PI;
use crate::theme::Theme;

/// Sun's Altitude and Distance from the Zenith (Official definitions of sunrise and sunset, including atmospheric refraction).
const ZENITH: f64 = 90.833;

#[derive(Debug, Clone, Copy)]
pub struct SunTimes {
    /// Local sunrise time (decimal hours, 0–24); NaN during the polar night
    pub sunrise: f64,
    /// Local sunset time (decimal hours, 0–24); NaN during the midnight sun
    pub sunset: f64,
    /// Midsummer (The Sun Never Sets)
    pub always_light: bool,
    /// Polar Night (when the sun does not rise)
    pub always_dark: bool,
}

fn to_rad(d: f64) -> f64 {
    d * PI / 180.0
}
fn to_deg(r: f64) -> f64 {
    r * 180.0 / PI
}
fn norm360(x: f64) -> f64 {
    let mut r = x % 360.0;
    if r < 0.0 {
        r += 360.0;
    }
    r
}
fn norm24(x: f64) -> f64 {
    let mut r = x % 24.0;
    if r < 0.0 {
        r += 24.0;
    }
    r
}
fn atan_deg(x: f64) -> f64 {
    to_deg(x.atan())
}

/// Adjust the solar right ascension to the same quadrant as the solar ecliptic longitude (0–360).
fn ra_quadrant(l: f64, ra: f64) -> f64 {
    let lq = (l / 90.0).floor() * 90.0;
    let rq = (ra / 90.0).floor() * 90.0;
    let mut ra = ra + (lq - rq);
    if ra < 0.0 {
        ra += 360.0;
    }
    ra
}

/// Calculate sunrise and sunset times (in local hours) for a given date, coordinates, and time zone.
/// Algorithm reference: "Almanac for Computers" (NOAA classic implementation).
pub fn sun_times(date: NaiveDate, lat: f64, lon: f64, tz: f64) -> SunTimes {
    let (year, month, day) = (date.year(), date.month() as i32, date.day() as i32);

    // The Xth day of the year
    let n1 = (274 * month) / 9;
    let n2 = ((month + 9) / 12) * (1 + ((year - 4 * (year / 4) + 2) / 3));
    let n = (n1 - n2 + day - 30) as f64;

    let lng_hour = lon / 15.0;

    // Approximate times of sunrise / sunset (in days)
    let t_rise = n + (6.0 - lng_hour) / 24.0;
    let t_set = n + (18.0 - lng_hour) / 24.0;

    // Sun's angular distance from the perihelion
    let m_rise = 0.9856 * t_rise - 3.289;
    let m_set = 0.9856 * t_set - 3.289;

    // Solar Longitude
    let l_rise =
        norm360(m_rise + 1.916 * to_rad(m_rise).sin() + 0.020 * to_rad(2.0 * m_rise).sin() + 282.634);
    let l_set =
        norm360(m_set + 1.916 * to_rad(m_set).sin() + 0.020 * to_rad(2.0 * m_set).sin() + 282.634);

    // Solar Right Ascension
    let ra_rise = norm360(atan_deg(0.91764 * to_rad(l_rise).tan()));
    let ra_set = norm360(atan_deg(0.91764 * to_rad(l_set).tan()));
    let ra_rise = ra_quadrant(l_rise, ra_rise);
    let ra_set = ra_quadrant(l_set, ra_set);
    let ra_rise_h = ra_rise / 15.0;
    let ra_set_h = ra_set / 15.0;

    // Solar Declination
    let sin_dec_rise = 0.39782 * to_rad(l_rise).sin();
    let cos_dec_rise = (1.0 - sin_dec_rise * sin_dec_rise).sqrt();
    let sin_dec_set = 0.39782 * to_rad(l_set).sin();
    let cos_dec_set = (1.0 - sin_dec_set * sin_dec_set).sqrt();

    // Cosine of the angle
    let cos_h_rise =
        (to_rad(ZENITH).cos() - sin_dec_rise * to_rad(lat).sin()) / (cos_dec_rise * to_rad(lat).cos());
    let cos_h_set =
        (to_rad(ZENITH).cos() - sin_dec_set * to_rad(lat).sin()) / (cos_dec_set * to_rad(lat).cos());

    // Polar Condition Monitoring
    let always_light = cos_h_rise < -1.0 && cos_h_set < -1.0; // Midnight Sun
    let always_dark = cos_h_rise > 1.0 && cos_h_set > 1.0; // Polar Night

    let h_rise_deg = to_deg(cos_h_rise.max(-1.0).min(1.0).acos());
    let h_set_deg = to_deg(cos_h_set.max(-1.0).min(1.0).acos());

    // Local Mean Time
    // Note: In the classic Almanac algorithm, sunrise is calculated as (360 - H) and sunset as H; these are different
    // Notation convention (derived from taking the acos of the hour angle, then taking the complement for sunrise and the positive value for sunset). If the original implementation is reversed, it will result in
    // sunrise and sunset times being swapped. This has been cross-validated using the Python port (see the repository’s `suncheck.py` file).
    let t_rise_lmt = (360.0 - h_rise_deg) / 15.0 + ra_rise_h - 0.06571 * t_rise - 6.622;
    let t_set_lmt = h_set_deg / 15.0 + ra_set_h - 0.06571 * t_set - 6.622;

    let ut_rise = norm24(t_rise_lmt - lng_hour);
    let ut_set = norm24(t_set_lmt - lng_hour);
    let local_rise = norm24(ut_rise + tz);
    let local_set = norm24(ut_set + tz);

    SunTimes {
        sunrise: if always_light { f64::NAN } else { local_rise },
        sunset: if always_dark { f64::NAN } else { local_set },
        always_light,
        always_dark,
    }
}

/// Determine the desired theme based on the current time and the day's sunrise and sunset times.
pub fn desired_theme_for_sun(now: NaiveTime, st: &SunTimes) -> Theme {
    if st.always_light {
        return Theme::Light;
    }
    if st.always_dark {
        return Theme::Dark;
    }
    let nh = now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    if nh >= st.sunrise && nh < st.sunset {
        Theme::Light
    } else {
        Theme::Dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn sun_order_sane() {
        // Near Beijing, non-polar region: Sunrise should occur before sunset
        let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let st = sun_times(d, 39.9, 116.4, 8.0);
        assert!(!st.always_light && !st.always_dark);
        assert!(st.sunrise < st.sunset, "sunrise={} sunset={}", st.sunrise, st.sunset);
        // Approximate Range
        assert!((4.0..=9.0).contains(&st.sunrise), "sunrise out of range: {}", st.sunrise);
        assert!((17.0..=21.0).contains(&st.sunset), "sunset out of range: {}", st.sunset);
    }
}
