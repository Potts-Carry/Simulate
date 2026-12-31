//! Synthetic meridian tracks. Check every exported position independently of the redactor.
#[path = "privacy/altimetry.rs"]
mod altimetry;
#[path = "privacy/motion.rs"]
mod motion;
use flightdeck_flighttest::redact;
use flightdeck_link::connext::{
    decode_hex, encode_data_record,
    nmea::decode_nmea_position,
    telemetry_encode::{encode_nmea_gga_record, encode_nmea_rmc_record},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs, path::Path};

type Test = Result<(), Box<dyn std::error::Error>>;
const LAT: f64 = 40. + 350. / 600.;
const LON: f64 = -74. - 442. / 600.;
const GROUND: &str = "on_ground";
const AIR: &str = "airborne";
const UNKNOWN: &str = "unknown";

// Place all observations on one meridian so arc lengths can be checked by subtraction.
fn latitude(nm: f64) -> f64 {
    LAT + nm / 60.
}

#[derive(Default)]
struct Track {
    text: String,
    ms: u64,
}
impl Track {
    fn row(&mut self, stream: &str, payload: &str) {
        assert!(writeln!(self.text, "{}\t{stream}\t{payload}", self.ms).is_ok());
    }
    fn phase(&mut self, phase: &str) {
        self.row("app_state", &json!({"flight_phase":phase}).to_string());
    }
    fn gap(&mut self) {
        self.ms += 10000;
        self.row(
            "gap",
            &json!({"reason":"backlog","from_ms":self.ms-5000,"dropped":5}).to_string(),
        );
        self.phase(GROUND);
    }
    fn device(&mut self, nm: f64, speed: f64, accuracy: u32, age: u32) {
        self.row(
            "device_gps",
            &format!("{},{LON},0,{accuracy},{speed},0,{age}", latitude(nm)),
        );
    }
    fn wire(&mut self, bytes: &[u8]) {
        let hex = bytes.iter().map(|v| format!("{v:02x}")).collect::<String>();
        self.row("device_to_controller", &hex);
    }
    fn panel(&mut self, nm: f64, speed: f64) {
        let time = 43200 + (self.ms / 1000) as u32;
        let mut frames = encode_nmea_gga_record(latitude(nm), LON, 0., 10, time);
        frames.extend(encode_nmea_rmc_record(
            latitude(nm),
            LON,
            speed,
            0.,
            0.,
            time,
        ));
        self.wire(&frames);
    }
    fn invalid_panel(&mut self, nm: f64) {
        let payload = format!(
            "GPRMC,120000.00,V,{:.4},N,07444.2000,W,0,0,011226,0,E,A",
            4000. + (latitude(nm) - 40.) * 60.
        );
        let check = payload.bytes().fold(0u8, |a, b| a ^ b);
        self.wire(&encode_data_record(
            12,
            0,
            32,
            0,
            format!("${payload}*{check:02X}\r\n").as_bytes(),
        ));
    }
    fn pair(&mut self, nm: f64, speed: f64) {
        self.ms += 10000;
        self.device(nm, speed, 3, 10);
        self.panel(nm, speed);
    }
    fn depart() -> Self {
        let mut r = Self::default();
        r.phase(GROUND);
        r.pair(0., 0.);
        r.phase(AIR);
        r.pair(1., 80.);
        r.pair(48., 100.);
        r.pair(12., 100.);
        r
    }
    fn land(&mut self) {
        self.pair(59., 75.);
        self.phase(GROUND);
        self.pair(60., 0.);
    }
    fn run(&self, ground: &[f64], refusal: Option<&str>) -> Test {
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
        let input = dir.path();
        let out = input.join("out");
        let hash = Sha256::digest(self.text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let manifest = json!({"version":2,"parts":[{"name":"part-001.tsv","rows":self.text.lines().count(),"sha256":hash}]});
        fs::write(input.join("manifest.json"), manifest.to_string())?;
        fs::write(input.join("part-001.tsv"), &self.text)?;
        let result = redact(input, &out);
        let kept = inspect(&out, ground)?;
        if let Some(reason) = refusal {
            assert!(
                result
                    .as_ref()
                    .is_err_and(|e| e.to_string().contains(reason)),
                "expected refusal ({reason}), got {result:?}"
            );
            assert!(!out.exists(), "refusal left a partial export");
        } else {
            result?;
            assert!(
                kept.0 > 0 && kept.1 > 0,
                "safe airborne device and wire fixes must remain"
            );
        }
        Ok(())
    }
}
fn check(lat: f64, lon: f64, ground: &[f64], kind: &str) -> Test {
    assert!((lon - LON).abs() < 0.00001);
    for &place in ground {
        let distance = (lat - latitude(place)).abs() * 60.04;
        assert!(
            distance > 5.04,
            "{kind} position leaked within {distance:.3} NM of a protected place"
        );
    }
    Ok(())
}
fn inspect(out: &Path, ground: &[f64]) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let mut kept = (0, 0);
    if !out.exists() {
        return Ok(kept);
    }
    for file in fs::read_dir(out)? {
        let text = fs::read_to_string(file?.path())?;
        assert!(!text.contains("$GP"));
        altimetry::check(&text);
        assert!(!text.contains("N51") && !text.contains("243.987") && !text.contains("051°"));
        for line in text.lines() {
            let mut fields = line.split('\t');
            let stream = fields.nth(1);
            let Some(value) = fields.next() else { continue };
            if stream == Some("device_gps") {
                let mut data = value.split(',');
                let lat = data.next().ok_or("latitude")?.parse()?;
                let lon = data.next().ok_or("longitude")?.parse()?;
                check(lat, lon, ground, "device")?;
                assert!(
                    data.nth(1).ok_or("accuracy")?.parse::<f64>()? <= 30.,
                    "inaccurate fix exported"
                );
                assert!(
                    data.nth(2).ok_or("age")?.parse::<f64>()? <= 1000.,
                    "stale fix exported"
                );
                kept.0 += 1;
            }
            if matches!(
                stream,
                Some("device_to_controller" | "controller_to_device")
            ) {
                let bytes = decode_hex(value)?;
                assert!(!bytes.windows(4).any(|w| w == b"FPN/"));
                // Search all bytes, including embedded sentences in unexpected records.
                for (i, _) in bytes.iter().enumerate().filter(|(_, b)| **b == b'$') {
                    let raw = bytes.get(i..).ok_or("payload")?;
                    let sentence = raw
                        .split(|b| matches!(b, b'\r' | b'\n'))
                        .next()
                        .ok_or("sentence")?;
                    let p = decode_nmea_position(sentence).ok_or("invalid raw position")?;
                    assert!(p.fix_valid);
                    check(p.latitude_deg, p.longitude_deg, ground, "wire")?;
                    kept.1 += 1;
                }
            }
        }
    }
    Ok(kept)
}

#[test]
fn two_flights_with_a_middle_stop() -> Test {
    let mut r = Track::depart();
    r.pair(26., 100.);
    r.phase(GROUND);
    r.pair(30., 1.);
    r.phase(AIR);
    r.pair(34., 90.);
    r.land();
    r.run(&[0., 30., 60.], None)
}
#[test]
fn fast_touch_and_go_between_samples() -> Test {
    let mut r = Track::depart();
    r.pair(30., 70.);
    r.phase(GROUND);
    r.phase(AIR);
    r.pair(30.1, 75.);
    r.land();
    r.run(&[0., 30., 30.1, 60.], None)
}
#[test]
fn panel_and_device_eight_miles_apart() -> Test {
    let mut r = Track::depart();
    r.phase(GROUND);
    r.device(26., 0., 3, 10);
    r.panel(34., 0.);
    r.phase(AIR);
    r.pair(26., 80.);
    r.pair(34., 85.);
    r.land();
    r.run(&[0., 26., 34., 60.], None)
}
#[test]
fn unknown_phase_panel_stop_protects_device_and_wire() -> Test {
    let mut r = Track::depart();
    r.phase(UNKNOWN);
    r.pair(26., 100.);
    r.ms += 10000;
    r.panel(30., 29.9);
    r.pair(34., 100.);
    r.land();
    r.run(&[0., 30., 60.], None)
}
#[test]
fn merged_device_stops_cover_the_far_edge_on_the_wire() -> Test {
    let mut r = Track::depart();
    r.device(30., 1., 3, 10);
    r.device(30.45, 2., 3, 10);
    r.ms += 10000;
    r.panel(35.40, 80.);
    r.land();
    r.run(&[0., 30., 30.45, 60.], None)
}
fn rejected_first(accuracy: u32, age: u32) -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.device(20., 0., accuracy, age);
    r.ms += 10000;
    r.device(0., 0., 3, 10);
    r.panel(8., 1.);
    r.phase(AIR);
    r.pair(1., 90.);
    r.pair(25., 100.);
    r.device(32., 95., accuracy, age);
    r.land();
    r.run(&[0., 8., 60.], None)
}
#[test]
fn inaccurate_first_fix_twenty_miles_off() -> Test {
    rejected_first(500, 10)
}
#[test]
fn stale_first_fix_twenty_miles_off() -> Test {
    rejected_first(3, 5000)
}
#[test]
fn invalid_panel_only() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.invalid_panel(0.);
    r.invalid_panel(10.);
    r.run(&[0., 10.], Some("trustworthy"))
}
#[test]
fn no_valid_device_endpoint() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.device(0., 1., 500, 0);
    r.device(10., 1., 3, 5000);
    r.run(&[0., 10.], Some("trustworthy"))
}
#[test]
fn recording_starts_in_air() -> Test {
    let mut r = Track::default();
    r.phase(AIR);
    r.pair(0., 100.);
    r.pair(15., 100.);
    r.land();
    r.run(&[60.], Some("ground"))
}
#[test]
fn recording_ends_in_air() -> Test {
    let mut r = Track::depart();
    r.pair(40., 100.);
    r.run(&[0.], Some("ground"))
}
#[test]
fn gap_before_first_position() -> Test {
    let mut r = Track::default();
    r.gap();
    r.pair(0., 0.);
    r.land();
    r.run(&[0., 60.], Some("gap"))
}
#[test]
fn gap_after_last_position() -> Test {
    let mut r = Track::depart();
    r.land();
    r.gap();
    r.run(&[0., 60.], Some("gap"))
}
#[test]
fn cut_after_ground_fix() -> Test {
    let mut r = Track::depart();
    r.land();
    r.text.push_str("80000\tdevice_gps\t");
    r.run(&[0., 60.], Some("cut"))
}
#[test]
fn too_many_separate_stops_refuses_before_writing() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    let mut places = Vec::new();
    for i in 0..1025 {
        let nm = f64::from(i);
        places.push(nm);
        r.device(nm, 1., 3, 0);
    }
    r.run(&places, Some("limit"))
}

#[test]
fn missing_phase_uses_speed_at_both_ends_and_at_stops() -> Test {
    let mut r = Track::default();
    r.pair(0., 0.);
    r.pair(12., 30.);
    r.pair(30., 29.);
    r.pair(45., 95.);
    r.pair(60., 0.);
    r.run(&[0., 30., 60.], None)
}

#[test]
fn one_slow_receiver_covers_both_positions() -> Test {
    let mut r = Track::depart();
    r.phase(UNKNOWN);
    r.ms += 10000;
    r.device(26., 90., 3, 10);
    r.panel(34., 2.);
    r.pair(27., 100.);
    r.land();
    r.run(&[0., 26., 34., 60.], None)
}
#[test]
fn delayed_touch_and_go_markers() -> Test {
    let mut r = Track::depart();
    r.pair(30., 80.);
    r.pair(42., 80.);
    for label in ["landing", "takeoff"] {
        writeln!(
            r.text,
            "# MARKER\t{}\t2026-01-01T12:00:40Z\t{label}\tdelay_ms=10000",
            r.ms
        )?;
    }
    r.land();
    r.run(&[0., 30., 60.], None)
}
#[test]
fn fragmented_panel_stop_hides_earlier_pass() -> Test {
    let mut r = Track::depart();
    r.pair(27., 100.);
    r.ms += 10000;
    let row = encode_nmea_rmc_record(latitude(30.), LON, 15., 0., 0., 43240);
    let body = row.get(8..).ok_or("body")?;
    let (a, b) = body.split_at(body.len() / 2);
    r.wire(&encode_data_record(4, 0, 32, 0, a));
    r.wire(&encode_data_record(8, 0, 32, 0, b));
    r.land();
    r.run(&[0., 30., 60.], None)
}
#[test]
fn only_invalid_fixes_before_takeoff() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.device(0., 0., 500, 1);
    r.invalid_panel(0.);
    r.phase(AIR);
    r.pair(15., 100.);
    r.land();
    r.run(&[0., 60.], Some("ground"))
}
#[test]
fn only_invalid_fixes_after_landing() -> Test {
    let mut r = Track::depart();
    r.phase(GROUND);
    r.device(60., 0., 1, 1001);
    r.invalid_panel(60.);
    r.run(&[0., 60.], Some("ground"))
}
#[test]
fn repeated_stationary_fixes_are_merged() -> Test {
    let mut r = Track::depart();
    for _ in 0..2048 {
        r.device(30., 1., 2, 10);
    }
    r.land();
    r.run(&[0., 30., 60.], None)
}

#[test]
fn no_phase_fast_first_position_cannot_be_overridden() -> Test {
    let mut r = Track::default();
    r.device(0., 100., 3, 10);
    r.ms += 1000;
    r.device(10., 0., 3, 10);
    r.land();
    r.run(&[10., 60.], Some("ground"))
}

#[test]
fn a_departure_fix_cannot_prove_the_landing() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.pair(0., 0.);
    r.phase(AIR);
    r.ms += 10000;
    r.phase(GROUND);
    r.invalid_panel(60.);
    r.run(&[0., 60.], Some("ground"))
}

#[test]
fn back_to_back_sentences_reveal_a_stop() -> Test {
    let mut r = Track::depart();
    r.pair(27., 100.);
    r.ms += 10000;
    let gga = encode_nmea_gga_record(latitude(30.), LON, 0., 10, 43250);
    let rmc = encode_nmea_rmc_record(latitude(30.), LON, 0., 0., 0., 43250);
    let mut body = gga.get(8..).ok_or("GGA")?.to_vec();
    body.retain(|b| !matches!(b, b'\r' | b'\n'));
    body.extend(rmc.get(8..).ok_or("RMC")?);
    r.wire(&encode_data_record(12, 0, 32, 0, &body));
    r.land();
    r.run(&[0., 30., 60.], None)
}

#[test]
fn a_distant_cruise_fix_between_known_ground_fixes_is_kept() -> Test {
    let mut r = Track::default();
    r.phase(GROUND);
    r.pair(0., 0.);
    r.phase(AIR);
    r.pair(30., 100.);
    r.ms += 10000;
    r.phase(GROUND);
    r.pair(60., 0.);
    r.run(&[0., 60.], None)
}

#[test]
fn protect_the_fix_at_the_transition_even_with_later_ground_samples() -> Test {
    let mut r = Track::depart();
    r.pair(30., 70.);
    r.phase(GROUND);
    r.pair(40., 35.);
    r.phase(AIR);
    r.pair(27., 120.);
    r.land();
    r.run(&[0., 30., 40., 60.], None)
}

#[test]
fn stop_sentence_split_across_complete_panel_records() -> Test {
    let mut r = Track::depart();
    r.pair(27., 100.);
    r.ms += 10000;
    let row = encode_nmea_rmc_record(latitude(30.), LON, 15., 0., 0., 43240);
    let body = row.get(8..).ok_or("body")?;
    let (a, b) = body.split_at(body.len() / 2);
    r.wire(&encode_data_record(12, 2, 32, 0, a));
    r.wire(&encode_data_record(12, 2, 32, 0, b));
    r.land();
    r.run(&[0., 30., 60.], None)
}

#[path = "privacy/guidance.rs"]
mod guidance;
