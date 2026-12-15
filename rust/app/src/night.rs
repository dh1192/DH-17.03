//! The sun the night goes by (`night_from = "sunset"`, `night_to = "sunrise"`): its times of
//! the day at the weather's place, as the Python app's night_now took them.
//!
//! The brightness is asked for with every frame; the sun is computed once a day and place,
//! and a frame only compares the day and the place it was kept for.

use lp_config::night::{Sun, SUN_TIMES};
use lp_config::{DeviceConfig, WeatherConfig};
use lp_py::datetime::DateTime;
use lp_py::zones::{fromtimestamp, Zone};

/// The day (year, month, day) and the place (latitude, longitude) a sun was computed for.
type Key = ((i64, u32, u32), (f64, f64));

/// The day's sun at the weather's place, kept for that day and that place.
#[derive(Default)]
pub struct Kept {
    kept: Option<(Key, Option<Sun>)>,
}

impl Kept {
    /// The sun for night::brightness_now at `now` (local time): none where the night is off,
    /// names no sun or the place is not known (then 19:00 and 07:00 stand for it).
    pub fn sun(
        &mut self,
        device: &DeviceConfig,
        weather: &WeatherConfig,
        now: &DateTime,
    ) -> Option<Sun> {
        let named = |text: &str| SUN_TIMES.iter().any(|(name, _)| *name == text);
        if !device.night || !(named(&device.night_from) || named(&device.night_to)) {
            return None;
        }
        let place = weather.latitude.zip(weather.longitude)?;
        let key = ((now.year, now.month, now.day), place);
        if let Some((at, sun)) = &self.kept {
            if *at == key {
                return *sun;
            }
        }
        let utc = Zone::utc();
        let sun = sun_of(lp_py::zones::local().unwrap_or(&utc), now, place);
        self.kept = Some((key, sun));
        sun
    }
}

/// The sun of `day` at `place`, its times in minutes after midnight on the clock of `zone`;
/// in a polar night it is night all day, under the midnight sun never.
fn sun_of(zone: &Zone, day: &DateTime, (latitude, longitude): (f64, f64)) -> Option<Sun> {
    let times = lp_sensors::sky::sun_times(day, latitude, longitude);
    if let Some(midnight_sun) = times.always {
        return Some(Sun {
            always_night: Some(!midnight_sun),
            set: 0,
            rise: 0,
        });
    }
    let (rise, set) = times.day?;
    let minute = |t: f64| {
        let (at, _) = fromtimestamp(zone, t)?;
        Some(i64::from(at.hour) * 60 + i64::from(at.minute))
    };
    Some(Sun {
        always_night: None,
        set: minute(set)?,
        rise: minute(rise)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(month: u32, day: u32) -> DateTime {
        DateTime {
            hour: 12,
            ..DateTime::date(2026, month, day)
        }
    }

    #[test]
    fn the_sun_is_the_days_at_the_place_and_none_without_one() {
        let device = DeviceConfig {
            night: true,
            night_from: "sunset".into(),
            night_to: "sunrise".into(),
            ..DeviceConfig::default()
        };
        let oslo = WeatherConfig {
            latitude: Some(59.91),
            longitude: Some(10.75),
            ..WeatherConfig::default()
        };
        let utc = Zone::utc();
        // (late November in Oslo: the sun sets at about 14:15 and rises at about 7:30, UTC)
        let sun = sun_of(&utc, &day(11, 23), (59.91, 10.75)).unwrap();
        assert!((14 * 60..14 * 60 + 40).contains(&sun.set), "{sun:?}");
        assert!((7 * 60..8 * 60).contains(&sun.rise), "{sun:?}");
        let mut kept = Kept::default();
        assert!(kept.sun(&device, &oslo, &day(11, 23)).is_some());
        assert_eq!(
            kept.sun(&device, &WeatherConfig::default(), &day(11, 23)),
            None
        );
        let by_the_clock = DeviceConfig {
            night_from: "22:00".into(),
            night_to: "06:00".into(),
            ..device.clone()
        };
        assert_eq!(kept.sun(&by_the_clock, &oslo, &day(11, 23)), None);
        // the polar night far north, the midnight sun in summer
        let night = sun_of(&utc, &day(12, 21), (78.2, 15.6)).unwrap();
        assert_eq!(night.always_night, Some(true));
        let midnight_sun = sun_of(&utc, &day(6, 21), (78.2, 15.6)).unwrap();
        assert_eq!(midnight_sun.always_night, Some(false));
    }
}
