use flightdeck_link::connext::nmea;
use serde_json::Value;
#[derive(Clone, Copy, Default)]
pub(crate) struct Fix {
    pub ms: u64,
    pub utc: Option<i64>,
    pub lat: f64,
    pub lon: f64,
    pub ft: Option<f64>,
    pub speed: Option<f64>,
}
pub(crate) fn distance(lat: f64, lon: f64, a: f64, b: f64) -> f64 {
    let h = ((lat - a).to_radians() / 2.).sin().powi(2)
        + lat.to_radians().cos()
            * a.to_radians().cos()
            * ((lon - b).to_radians() / 2.).sin().powi(2);
    6880.13 * h.clamp(0., 1.).sqrt().asin()
}
impl Fix {
    pub fn parse(ms: u64, utc: Option<i64>, payload: &str) -> Option<Self> {
        let mut fields = payload.split(',');
        let mut next = || fields.next()?.parse::<f64>().ok().filter(|x| x.is_finite());
        let (lat, lon, alt, accuracy, speed) = (next()?, next()?, next()?, next()?, next()?);
        let _track = next();
        let age = next()?;
        if !valid(lat, lon)
            || !(0.0..=30.).contains(&accuracy)
            || !(0.0..=1000.).contains(&age)
            || speed < 0.
        {
            return None;
        }
        Some(Self {
            ms,
            utc,
            lat,
            lon,
            ft: Some(alt / 0.3048),
            speed: Some(speed),
        })
    }
    pub fn near(self, row: &Value, limit: f64) -> bool {
        let coords = || Some((row.get("lat")?.as_f64()?, row.get("lon")?.as_f64()?));
        coords().is_some_and(|(lat, lon)| {
            valid(lat, lon) && distance(self.lat, self.lon, lat, lon) <= limit
        })
    }
}
pub(crate) fn valid(lat: f64, lon: f64) -> bool {
    lat.abs() <= 90. && lon.abs() <= 180.
}
pub(crate) fn sentence(bytes: &[u8]) -> Option<&str> {
    nmea::verified(
        std::str::from_utf8(bytes)
            .ok()?
            .trim_end_matches(['\r', '\n', '\0']),
    )
}

/// A short GPS-only history. Tracking a climb does not require pressure sensors.
#[derive(Default)]
pub(crate) struct Motion {
    fixes: std::collections::VecDeque<(u64, f64)>,
}
impl Motion {
    pub fn push(&mut self, fix: Fix) {
        let Some(ft) = fix.ft else { return };
        if let Some(&(t, _)) = self.fixes.back() {
            let delta = fix.ms.saturating_sub(t);
            if delta < 500 {
                return;
            }
            if delta > 2200 {
                self.fixes.clear();
            }
        }
        self.fixes.push_back((fix.ms, ft));
        while self
            .fixes
            .front()
            .is_some_and(|(t, _)| fix.ms.saturating_sub(*t) > 7500)
        {
            self.fixes.pop_front();
        }
    }
    pub fn vertical(&self, ms: u64) -> Option<f64> {
        let &(last, ft) = self.fixes.back()?;
        if ms.saturating_sub(last) > 1500 {
            return None;
        }
        let &(start, base) = self
            .fixes
            .iter()
            .rev()
            .find(|(t, _)| last.saturating_sub(*t) >= 5000)?;
        Some((ft - base) * 60000. / (last - start) as f64)
    }
}
