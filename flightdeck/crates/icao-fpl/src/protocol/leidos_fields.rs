//! Conversion between [`IcaoFlightPlan`] and Leidos FFSP `ICAOFlightPlan` field names
//! (`WebService.xml`), flat, as the relay forwards them form-encoded.
//!
//! Outbound (`to_leidos_fields`) is exact: every value is formatted from the typed plan.
//! Inbound (`from_leidos_fields`) starts from a base plan and replaces only what Leidos sent and
//! this crate can parse; anything unparseable keeps the base value rather than failing a sync.
//! `pilotData` is not parsed back (free text; the structured contact stays as entered).

use serde_json::{Map, Value};

use crate::icao::{
    AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, Field18, FlightRules, FlightType,
    Item7AircraftId,
};
use crate::plan::IcaoFlightPlan;
use crate::plan::time_util::{CivilDateTime, civil_to_unix, unix_to_civil};
use crate::vehicle::{
    AircraftTypeDesignator, ComNavEquipment, Dinghies, SurveillanceEquipment,
    WakeTurbulenceCategory,
};

/// The plan as Leidos `ICAOFlightPlan` fields (`speedKnots`, `altitudeTypeA`, `otherInfo`, …).
#[must_use]
pub fn to_leidos_fields(plan: &IcaoFlightPlan, now_unix: i64) -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |k: &str, v: String| {
        m.insert(k.to_owned(), Value::String(v));
    };
    put("flightRules", plan.flight_rules.as_str().to_owned());
    put("aircraftIdentifier", plan.aircraft_id.item7_code());
    if let Some(t) = plan.flight_type {
        put("typeOfFlight", t.as_str().to_owned());
    }
    put("numberOfAircraft", plan.aircraft_count.max(1).to_string());
    put("aircraftType", plan.aircraft_type.item9_code());
    put("wakeTurbulence", wake_word(plan.wake_turbulence).to_owned());
    put("aircraftEquipment", plan.encoded_field_10a(now_unix));
    put("surveillanceEquipment", plan.encoded_field_10b());
    if let Some(d) = &plan.departure {
        put("departure", d.as_str().to_owned());
    }
    if let Some(t) = plan.departure_schedule.departure_utc_unix {
        put("departureInstant", leidos_instant(t));
    }
    match plan.cruising_speed {
        CruisingSpeed::Knots(kt) => put("speedKnots", kt.to_string()),
        CruisingSpeed::KilometersPerHour(_) => {
            put("speedKnots", plan.cruising_speed.approx_knots().to_string());
        }
        CruisingSpeed::Mach(m100) => put("speedMach", format!("{}.{:02}", m100 / 100, m100 % 100)),
    }
    let (alt_key, alt_val) = match plan.cruising_level {
        CruisingLevel::AltitudeHundredsFt(v) => ("altitudeTypeA", v.to_string()),
        CruisingLevel::FlightLevel(v) => ("altitudeTypeF", v.to_string()),
        CruisingLevel::MetricTens(v) => ("altitudeTypeM", v.to_string()),
        CruisingLevel::StandardMetricTens(v) => ("altitudeTypeS", v.to_string()),
        // Presence alone is the value (WSDL); the relay sends it empty.
        CruisingLevel::Vfr => ("altitudeVFR", String::new()),
        CruisingLevel::VfrAltitudeHundredsFt(v) => ("altitudeVFRFL", v.to_string()),
    };
    put(alt_key, alt_val);
    put("route", plan.route_raw.trim().to_owned());
    if let Some(d) = &plan.destination {
        put("destination", d.as_str().to_owned());
    }
    put(
        "flightDuration",
        plan.total_eet
            .unwrap_or(DurationHm { total_minutes: 0 })
            .to_iso8601(),
    );
    if let Some(eta) = plan.eta_utc_unix {
        put("estimatedTimeOfArrival", leidos_instant(eta));
    }
    for (key, alt) in [
        ("altDestination1", &plan.alternate_1),
        ("altDestination2", &plan.alternate_2),
    ] {
        if let Some(a) = alt {
            put(key, a.as_str().to_owned());
        }
    }
    let f18 = plan.effective_field18(now_unix).format_canonical();
    if f18 != "0" {
        put("otherInfo", f18);
    }
    put_item19(plan, &mut put);
    put("pilotData", plan.pilot_data.format_pilot_data());
    m
}

fn put_item19(plan: &IcaoFlightPlan, put: &mut impl FnMut(&str, String)) {
    let sup = &plan.supplementary;
    if let Some(f) = sup.fuel_endurance {
        put("fuelOnBoard", f.to_iso8601());
    }
    let pob = sup.persons_on_board.trim();
    if pob.eq_ignore_ascii_case("TBN") {
        put("peopleOnBoardIsTBN", "true".to_owned());
    } else if let Some(n) = pob.parse::<u16>().ok().filter(|n| *n <= 999) {
        put("peopleOnBoard", n.to_string());
    } else if !pob.is_empty() {
        put("peopleOnBoardExtended", pob.to_owned());
    }
    short_or_extended(
        sup.effective_color(),
        15,
        |c| c.is_ascii_uppercase() || c == '/',
        "aircraftColor",
        put,
    );
    if let Some(r) = sup.supplemental_remarks.as_deref() {
        short_or_extended(r, 80, |_| true, "suppRemarks", put);
    }
    let pic = sup
        .pilot_in_command
        .clone()
        .or_else(|| plan.pilot_data.format_pic());
    if let Some(p) = pic.as_deref() {
        short_or_extended(p, 50, |_| true, "pilotInCommand", put);
    }
    let sar = &sup.sar;
    let letters = |pairs: &[(bool, char)]| {
        pairs
            .iter()
            .filter(|(on, _)| *on)
            .map(|(_, c)| *c)
            .collect::<String>()
    };
    let radios = letters(&[
        (sar.emergency_radios.uhf, 'U'),
        (sar.emergency_radios.vhf, 'V'),
        (sar.emergency_radios.elba, 'E'),
    ]);
    let survival = letters(&[
        (sar.survival_equipment.polar, 'P'),
        (sar.survival_equipment.desert, 'D'),
        (sar.survival_equipment.maritime, 'M'),
        (sar.survival_equipment.jungle, 'J'),
    ]);
    let jackets = letters(&[
        (sar.jackets.light, 'L'),
        (sar.jackets.fluorescent, 'F'),
        (sar.jackets.uhf, 'U'),
        (sar.jackets.vhf, 'V'),
    ]);
    for (k, v) in [
        ("radios", radios),
        ("survival", survival),
        ("jackets", jackets),
    ] {
        if !v.is_empty() {
            put(k, v);
        }
    }
    if let Some(d) = &sar.dinghies {
        put("numberOfDinghies", d.count.to_string());
        put("capacityOfDinghies", d.capacity.to_string());
        put("coveredDinghies", d.covered.to_string());
        if !d.color.trim().is_empty() {
            put("colorOfDinghies", d.color.trim().to_ascii_uppercase());
        }
    }
}

/// Leidos has a short field with a strict pattern and an `…Extended` free-text one.
fn short_or_extended(
    raw: &str,
    short_max: usize,
    short_ok: impl Fn(char) -> bool,
    key: &str,
    put: &mut impl FnMut(&str, String),
) {
    let v = raw.trim();
    if v.is_empty() {
        return;
    }
    if v.chars().count() <= short_max && v.chars().all(short_ok) {
        put(key, v.to_owned());
    } else {
        put(&format!("{key}Extended"), v.to_owned());
    }
}

const fn wake_word(w: WakeTurbulenceCategory) -> &'static str {
    match w {
        WakeTurbulenceCategory::Light => "LIGHT",
        WakeTurbulenceCategory::Medium => "MEDIUM",
        WakeTurbulenceCategory::Heavy => "HEAVY",
    }
}

/// `YYYY-MM-DDTHH:MM:SS.0Z`, the instant form the relay's briefing calls already use with Leidos.
#[must_use]
pub fn leidos_instant(unix: i64) -> String {
    let c = unix_to_civil(unix, 0);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.0Z",
        c.year, c.month, c.day, c.hour, c.minute, c.second
    )
}

/// Parses `YYYY-MM-DDTHH:MM[:SS[.f]]` with `Z`, `±HH:MM`, `±HHMM` or no offset (UTC).
#[must_use]
pub fn parse_instant(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    if s.len() < 16 || s.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let mut rest = &s[16..];
    let mut second = 0;
    if let Some(r) = rest.strip_prefix(':') {
        second = r.get(..2)?.parse().ok()?;
        rest = &r[2..];
        if let Some(r) = rest.strip_prefix('.') {
            rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
        }
    }
    let offset_min = match rest {
        "" | "Z" | "z" => 0,
        _ => {
            let sign = match rest.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let digits: String = rest[1..].chars().filter(char::is_ascii_digit).collect();
            if digits.len() != 4 {
                return None;
            }
            sign * (digits[..2].parse::<i32>().ok()? * 60 + digits[2..].parse::<i32>().ok()?)
        }
    };
    let dt = CivilDateTime {
        year: i32::try_from(num(0, 4)?).ok()?,
        month: u8::try_from(num(5, 7)?).ok()?,
        day: u8::try_from(num(8, 10)?).ok()?,
        hour: u8::try_from(num(11, 13)?).ok()?,
        minute: u8::try_from(num(14, 16)?).ok()?,
        second,
    };
    civil_to_unix(dt, offset_min)
}

/// `PT1H30M` / `PT2H` / `PT45M` → minutes.
#[must_use]
pub fn parse_duration(raw: &str) -> Option<DurationHm> {
    let body = raw.trim().strip_prefix("PT")?;
    let (h, rest) = match body.split_once('H') {
        Some((h, rest)) => (h.parse::<u16>().ok()?, rest),
        None => (0, body),
    };
    let m = match rest.strip_suffix('M') {
        Some(m) if !m.is_empty() => m.parse::<u16>().ok()?,
        None if rest.is_empty() => 0,
        _ => return None,
    };
    (m < 60 && h <= 99).then_some(DurationHm {
        total_minutes: h * 60 + m,
    })
}

/// A string from a Leidos value: JSON string, number, or `{locationIdentifier}` object.
fn text(obj: &Map<String, Value>, key: &str) -> Option<String> {
    match obj.get(key)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Object(o) => text(o, "locationIdentifier"),
        _ => None,
    }
}

/// `base` with every field Leidos sent (and this crate can read) replaced by Leidos' value.
#[must_use]
pub fn from_leidos_fields(icao: &Value, base: &IcaoFlightPlan) -> IcaoFlightPlan {
    let mut p = base.clone();
    let Some(o) = icao.as_object() else {
        return p;
    };
    if let Some(r) = text(o, "flightRules").and_then(|s| FlightRules::parse(&s)) {
        p.flight_rules = r;
    }
    if let Some(t) = text(o, "typeOfFlight").and_then(|s| FlightType::parse(&s)) {
        p.flight_type = Some(t);
    }
    if let Some(n) = text(o, "numberOfAircraft").and_then(|s| s.parse::<u8>().ok()) {
        p.aircraft_count = n;
    }
    if let Some(w) = text(o, "wakeTurbulence").and_then(|s| parse_wake(&s)) {
        p.wake_turbulence = w;
    }
    if let Some(f18) = text(o, "otherInfo") {
        p.field18 = Field18::parse(&f18);
    }
    if let Some(t) = text(o, "aircraftType") {
        p.aircraft_type = AircraftTypeDesignator::parse(&t, p.field18.typ.as_deref());
    }
    if let Some(id) = text(o, "aircraftIdentifier")
        && id != base.aircraft_id.item7_code()
    {
        p.aircraft_id = match p
            .field18
            .reg
            .clone()
            .filter(|r| !r.eq_ignore_ascii_case(&id))
        {
            Some(reg) => Item7AircraftId::Callsign {
                callsign: id,
                registration: Some(reg),
            },
            None => Item7AircraftId::Registration(id),
        };
    }
    if let Some(e) =
        text(o, "aircraftEquipment").and_then(|s| ComNavEquipment::parse_strict(&s).ok())
    {
        p.equipment_10a = e;
    }
    if let Some(s) =
        text(o, "surveillanceEquipment").and_then(|s| SurveillanceEquipment::parse_strict(&s).ok())
    {
        p.surveillance_10b = s;
    }
    let loc = |k: &str| text(o, k).and_then(|s| AerodromeLocation::parse(&s).ok());
    if let Some(d) = loc("departure") {
        p.departure = Some(d);
    }
    if let Some(d) = loc("destination") {
        p.destination = Some(d);
    }
    if let Some(a) = loc("altDestination1") {
        p.alternate_1 = Some(a);
    }
    if let Some(a) = loc("altDestination2") {
        p.alternate_2 = Some(a);
    }
    if let Some(t) = text(o, "departureInstant").and_then(|s| parse_instant(&s)) {
        p.departure_schedule.departure_utc_unix = Some(t);
    }
    if let Some(t) = text(o, "estimatedTimeOfArrival").and_then(|s| parse_instant(&s)) {
        p.eta_utc_unix = Some(t);
    }
    if let Some(d) = text(o, "flightDuration").and_then(|s| parse_duration(&s)) {
        p.total_eet = Some(d);
    }
    if let Some(r) = text(o, "route") {
        p.route_raw = r;
    }
    read_speed_level(o, &mut p);
    read_item19(o, &mut p);
    p
}

fn parse_wake(raw: &str) -> Option<WakeTurbulenceCategory> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "LIGHT" | "L" => Some(WakeTurbulenceCategory::Light),
        "MEDIUM" | "M" => Some(WakeTurbulenceCategory::Medium),
        "HEAVY" | "H" => Some(WakeTurbulenceCategory::Heavy),
        _ => None,
    }
}

/// Speed and level may arrive flat or nested under `speed` / `altitude`.
fn read_speed_level(o: &Map<String, Value>, p: &mut IcaoFlightPlan) {
    let nested = |k: &str| {
        o.get(k)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let (speed, alt) = (nested("speed"), nested("altitude"));
    let get = |inner: &Map<String, Value>, k: &str| text(inner, k).or_else(|| text(o, k));
    if let Some(kt) = get(&speed, "speedKnots").and_then(|s| s.parse::<u16>().ok()) {
        p.cruising_speed = CruisingSpeed::Knots(kt);
    } else if let Some(mach) = get(&speed, "speedMach").and_then(|s| s.parse::<f64>().ok()) {
        let hundredths = (mach * 100.0).round();
        if (1.0..=500.0).contains(&hundredths) {
            p.cruising_speed = CruisingSpeed::Mach(hundredths as u16);
        }
    }
    let n = |k: &str| get(&alt, k).and_then(|s| s.parse::<u16>().ok());
    let level = if let Some(v) = n("altitudeTypeA") {
        Some(CruisingLevel::AltitudeHundredsFt(v))
    } else if let Some(v) = n("altitudeTypeF") {
        Some(CruisingLevel::FlightLevel(v))
    } else if let Some(v) = n("altitudeTypeM") {
        Some(CruisingLevel::MetricTens(v))
    } else if let Some(v) = n("altitudeTypeS") {
        Some(CruisingLevel::StandardMetricTens(v))
    } else if let Some(v) = n("altitudeVFRFL") {
        Some(CruisingLevel::VfrAltitudeHundredsFt(v))
    } else if alt.contains_key("altitudeVFR") || o.contains_key("altitudeVFR") {
        Some(CruisingLevel::Vfr)
    } else {
        None
    };
    if let Some(l) = level {
        p.cruising_level = l;
    }
}

fn read_item19(o: &Map<String, Value>, p: &mut IcaoFlightPlan) {
    let sup = &mut p.supplementary;
    if let Some(f) = text(o, "fuelOnBoard").and_then(|s| parse_duration(&s)) {
        sup.fuel_endurance = Some(f);
    }
    if text(o, "peopleOnBoardIsTBN").as_deref() == Some("true") {
        sup.persons_on_board = "TBN".to_owned();
    } else if let Some(n) = text(o, "peopleOnBoard").or_else(|| text(o, "peopleOnBoardExtended")) {
        sup.persons_on_board = n;
    }
    if let Some(c) = text(o, "aircraftColorExtended").or_else(|| text(o, "aircraftColor")) {
        sup.color_and_markings = c;
    }
    if let Some(r) = text(o, "suppRemarksExtended").or_else(|| text(o, "suppRemarks")) {
        sup.supplemental_remarks = Some(r);
    }
    if let Some(pic) = text(o, "pilotInCommandExtended").or_else(|| text(o, "pilotInCommand")) {
        sup.pilot_in_command = Some(pic);
    }
    let sar = &mut sup.sar;
    if let Some(r) = text(o, "radios") {
        sar.emergency_radios.uhf = r.contains('U');
        sar.emergency_radios.vhf = r.contains('V');
        sar.emergency_radios.elba = r.contains('E');
    }
    if let Some(s) = text(o, "survival") {
        sar.survival_equipment.polar = s.contains('P');
        sar.survival_equipment.desert = s.contains('D');
        sar.survival_equipment.maritime = s.contains('M');
        sar.survival_equipment.jungle = s.contains('J');
    }
    if let Some(j) = text(o, "jackets") {
        sar.jackets.light = j.contains('L');
        sar.jackets.fluorescent = j.contains('F');
        sar.jackets.uhf = j.contains('U');
        sar.jackets.vhf = j.contains('V');
    }
    if let Some(count) = text(o, "numberOfDinghies").and_then(|s| s.parse::<u8>().ok()) {
        sar.dinghies = (count > 0).then(|| Dinghies {
            count,
            capacity: text(o, "capacityOfDinghies")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            covered: text(o, "coveredDinghies").as_deref() == Some("true"),
            color: text(o, "colorOfDinghies").unwrap_or_default(),
        });
    }
}
