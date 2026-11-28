//! Standalone command: map actual solar events to the scene's canonical day phase.
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::{fs, path::Path, time::{SystemTime, UNIX_EPOCH}};
use sunrise::{Coordinates, SolarDay, SolarEvent};

const RISE: f64 = 0.0;
const SET: f64 = 0.5;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    test_day_seconds: f64,
    #[serde(default)]
    test_epoch_seconds: f64,
    #[serde(default = "default_start")]
    test_start_degrees: f64,
}
fn default_start() -> f64 { 0.0 }

fn interpolate_phase(now: f64, before: (f64, bool), after: (f64, bool)) -> Result<f64> {
    if before.1 == after.1 || !(before.0 <= now && now < after.0) {
        bail!("Solar events do not bracket time with alternating sunrise and sunset");
    }
    let progress = (now - before.0) / (after.0 - before.0);
    // Day and night each occupy half an artistic orbit, despite their unequal durations.
    Ok(((if before.1 { RISE } else { SET }) + progress * 0.5).rem_euclid(1.0))
}

fn astronomical_phase(coords: Coordinates, now: f64) -> Result<f64> {
    let date = DateTime::<Utc>::from_timestamp(now.floor() as i64, 0)
        .context("Current timestamp out of range")?.date_naive();
    // UTC timestamps avoid dependence on the machine's time zone or DST.
    // Adjacent dates cover events crossing UTC midnight at any longitude.
    let mut events = Vec::new();
    for delta in -2..=2 {
        let day = SolarDay::new(coords, date + chrono::Duration::days(delta));
        for (event, rising) in [(SolarEvent::Sunrise, true), (SolarEvent::Sunset, false)] {
            if let Some(time) = day.event_time(event) {
                events.push((time.timestamp() as f64, rising));
            }
        }
    }
    events.sort_by(|a,b| a.0.total_cmp(&b.0));
    let before = events.iter().rev().find(|e| e.0 <= now).copied()
        .context("No recent solar event; polar day/night is not supported by this orbit")?;
    let after = events.iter().find(|e| e.0 > now).copied()
        .context("No upcoming solar event; polar day/night is not supported by this orbit")?;
    interpolate_phase(now, before, after)
}

fn run(path: &Path) -> Result<()> {
    let c: Config = toml::from_str(&fs::read_to_string(path).with_context(|| format!("Read solar clock config {}", path.display()))?)
        .context("Parse solar clock config")?;
    let coords = Coordinates::new(c.latitude, c.longitude).context("Invalid solar coordinates")?;
    if !c.latitude.is_finite() || !c.longitude.is_finite() { bail!("Coordinates must be finite"); }
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs_f64();
    let override_number = |key: &str, default: f64| -> Result<f64> {
        match std::env::var(key) {
            Ok(value) => value.parse::<f64>().with_context(|| format!("Invalid {key}")),
            Err(std::env::VarError::NotPresent) => Ok(default),
            Err(error) => Err(error.into()),
        }
    };
    let cycle = override_number("FLOATPAPER_DAY_TEST_SECONDS", c.test_day_seconds)?;
    let epoch = override_number("FLOATPAPER_DAY_TEST_EPOCH", c.test_epoch_seconds)?;
    let start = override_number("FLOATPAPER_DAY_START_DEGREES", c.test_start_degrees)?;
    if !cycle.is_finite() || cycle < 0.0 || !epoch.is_finite() || !(0.0..360.0).contains(&start) {
        bail!("Invalid accelerated clock settings");
    }
    let phase = if cycle > 0.0 {
        ((now - epoch) / cycle + start / 360.0).rem_euclid(1.0)
    } else {
        astronomical_phase(coords, now)?
    };
    if !phase.is_finite() { bail!("Non-finite solar phase"); }
    // Integer angle on stdout, with no other output.
    println!("{}", (phase * 360.0).round() as u16 % 360);
    Ok(())
}

fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).context("Usage: day_clock <config.toml>")?;
    run(Path::new(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unequal_day_and_night_map_to_opposite_half_orbits() {
        assert!((interpolate_phase(100.0, (100.0,true), (140.0,false)).unwrap()-RISE).abs()<1e-9);
        assert!((interpolate_phase(120.0, (100.0,true), (140.0,false)).unwrap()-0.25).abs()<1e-9);
        assert!((interpolate_phase(140.0, (140.0,false), (200.0,true)).unwrap()-SET).abs()<1e-9);
        assert!((interpolate_phase(170.0, (140.0,false), (200.0,true)).unwrap()-0.75).abs()<1e-9);
        assert!(interpolate_phase(150.0, (140.0,false), (200.0,false)).is_err());
    }

    #[test]
    fn paris_events_drive_phase_on_actual_event_timestamps() {
        let coords = Coordinates::new(48.8566,2.3522).unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026,11,28).unwrap();
        let day = SolarDay::new(coords, date);
        let rise = day.event_time(SolarEvent::Sunrise).unwrap().timestamp() as f64;
        let set = day.event_time(SolarEvent::Sunset).unwrap().timestamp() as f64;
        assert!((astronomical_phase(Coordinates::new(48.8566,2.3522).unwrap(),rise).unwrap()-RISE).abs()<1e-9);
        assert!((astronomical_phase(Coordinates::new(48.8566,2.3522).unwrap(),set).unwrap()-SET).abs()<1e-9);
        assert!(set-rise<10.0*3600.0);
    }
}
