use super::Test;
use flightdeck_link::connext::{device::flight, encode_data_record, telemetry_encode::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fmt::Write, fs, path::Path};
#[path = "campaign.rs"]
pub mod campaign;
#[path = "guided.rs"]
mod guided;
#[path = "uplinks.rs"]
pub(super) mod uplinks;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Variant {
    Clean,
    Real,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flight {
    Normal,
    Polls,
    EmptyThenBack,
    Silence,
    Delayed,
    Missing,
    Different,
    SplitHolds,
    Passage,
    Arrival,
    Quiet,
    Device,
    NoCabinSensor,
    SourceSwitch,
    SequenceGap,
    RecoveryCut,
    Old,
    Incomplete,
    Reversed,
    Heading,
    MissingEpoch,
    Fault,
    Frozen,
    Leak,
    Window,
    Falling,
    Interrupted,
    Loaded,
    Recovered,
    Unidentified,
    GroundSetting,
    BetweenTurns,
    Short,
    OneBank,
    OtherBank,
    Gap,
    OpenGap,
    Cut,
    Slip,
    ClockStep,
    WrongScale,
    AmbiguousScale,
    ShortTurns,
    Long,
    Navigator,
    Hybrid,
    Pressurized,
    Outside,
}
fn clock(ms: u64) -> String {
    format!(
        "2026-01-01T{:02}:{:02}:{:02}.{:03}Z",
        12 + ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
struct Recorder<'a> {
    case: Flight,
    real: bool,
    received: u64,
    dir: &'a Path,
    ms: u64,
    text: String,
    parts: Vec<Value>,
    heading: f64,
    seed: u32,
    shift: u64,
}
impl Recorder<'_> {
    fn save(&mut self) -> Test {
        let name = format!("part-{:03}.tsv", self.parts.len() + 1);
        let hash = Sha256::digest(self.text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        self.parts
            .push(json!({"name":name,"sha256":hash,"rows":self.text.lines().count()}));
        fs::write(self.dir.join(name), &self.text)?;
        self.text.clear();
        Ok(())
    }
    fn row(&mut self, stream: &str, payload: &str) {
        let _result = writeln!(self.text, "{}\t{stream}\t{payload}", self.received);
    }
    fn mark(&mut self, kind: &str, detail: &str) {
        let _result = writeln!(
            self.text,
            "# MARKER\t{}\t{}\t{kind}\t{detail}",
            self.received,
            clock(self.received + self.shift)
        );
    }
    fn wire(&mut self, data: &[u8]) {
        let direction = if data.get(4..6) == Some(&[1, 80]) {
            "controller_to_device"
        } else {
            "device_to_controller"
        };
        let _result = write!(self.text, "{}\t{direction}\t", self.received);
        for byte in data {
            let _result = write!(self.text, "{byte:02x}");
        }
        self.text.push('\n');
    }
    fn data(&mut self, id: u16, b: &[u8]) {
        self.wire(&encode_data_record(
            12,
            id as u8,
            (id >> 8) as u8,
            if id >> 8 == 80 { 4096 } else { 0 },
            b,
        ));
    }
    fn state(&mut self, air: bool, lock: bool) {
        let selected = match self.case {
            Flight::Falling => self.ms >= 255000,
            Flight::GroundSetting => self.ms >= 49000,
            _ => self.ms >= 60000,
        } && (air || self.ms < 60000);
        self.row("app_state",&json!({"flight_phase":if air{"airborne"}else{"on_ground"},"screen_locked":lock,
 "app":if lock{"background"}else{"foreground"},"altitude_class":if selected {"baro_indicated"}else{"geometric_msl"},
 "baro_setting_hpa":selected.then_some(1013.2075888),"baro_standard":selected.then_some(false),"attitude_source":"panel","position_source":"panel",
 "guidance":"none","route_revision":1,"route_cause":"local"}).to_string());
    }
    fn noise(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(self.seed) / 4294967296. - 0.5
    }
    fn axes(&mut self, t: u64) {
        if self.case == Flight::Navigator {
            return;
        }
        let fault = self.case == Flight::Fault;
        let duration = if self.case == Flight::ShortTurns {
            8
        } else {
            12
        };
        let turn = (235..235 + duration).contains(&t) || (290..290 + duration).contains(&t);
        let slip = (380..400).contains(&t) || (620..638).contains(&t);
        let steep = self.case == Flight::OtherBank || t >= 290 && self.case != Flight::OneBank;
        let bank = if turn {
            if steep { 30. } else { 15. }
        } else if slip {
            8.
        } else {
            0.
        };
        let climb = (60..220).contains(&t) || (530..560).contains(&t);
        // Independent instrument setpoints for a four degree per second turn.
        let yaw = match (self.case, steep) {
            (Flight::AmbiguousScale, true) => 112.18,
            (Flight::AmbiguousScale, false) => 125.12,
            (Flight::WrongScale, true) => 113.51,
            (Flight::WrongScale, false) => 126.61,
            (Flight::Fault | Flight::Heading, _) => 128.,
            (_, true) => 110.85,
            (_, false) => 123.64,
        };
        let lateral = if slip {
            if fault || self.case == Flight::Reversed {
                139.
            } else {
                -139.
            }
        } else if fault {
            21.
        } else {
            2.
        };
        let long = if fault && turn {
            155.
        } else if climb && !fault {
            -87.
        } else {
            0.
        };
        let noise = if self.real { 4. } else { 2. };
        let axes = [
            (lateral + self.noise() * noise).round() as i16,
            (long + self.noise() * noise).round() as i16,
            if turn {
                (yaw + self.noise() * noise * 0.5).round() as i16
            } else {
                0
            },
        ];
        if self.case != Flight::Slip || slip {
            let (dh, dr, dp) = if self.real {
                (self.noise() * 0.4, self.noise() * 0.6, self.noise() * 0.6)
            } else {
                (0., 0., 0.)
            };
            self.wire(&flight::attitude(
                (self.heading + dh).rem_euclid(360.),
                dp + if climb { 5. } else { 0. },
                bank + dr,
                axes,
            ));
        }
        if turn {
            self.heading = (self.heading + 0.8) % 360.;
        }
    }
    fn sensors(&mut self, t: u64) {
        let seconds = t as f64 + (self.ms % 1000) as f64 / 1000.;
        let ft = match t {
            0..60 => 0.,
            60..220 => (seconds - 60.) * 12.5,
            220..480 => 2000.,
            480..530 => 2000. - (seconds - 480.) * 20.,
            530..560 => 1000. + (seconds - 530.) * 20.,
            560..640 => (640. - seconds) * 20.,
            _ => 0.,
        };
        let speed = if !(15..=650).contains(&t) {
            0.
        } else if !(60..640).contains(&t) {
            10.
        } else {
            100.
        };
        let mut offset = ((seconds - 345.) / 3600. * 100. / 60.).clamp(-0.15, 0.15);
        if t > 645 {
            offset = 0.15;
        }
        if self.case == Flight::Fault && (349..352).contains(&t) {
            offset = -0.002;
        }
        let lat = 40. + 350. / 600. + offset * 0.78;
        let lon = -74. - 442. / 600. + offset * 0.82;
        let fault = self.case == Flight::Fault;
        let drift = if matches!(self.case, Flight::Falling | Flight::GroundSetting) {
            (seconds - 260.).clamp(0., 180.)
        } else {
            0.
        };
        let static_ft = drift
            + if self.case == Flight::Frozen && (130..180).contains(&t) {
                875.
            } else {
                ft
            };
        let cabin = drift
            + if self.case == Flight::Leak {
                0.4 * ft + (seconds - 225.).clamp(0., 185.) * 6.
            } else if self.case == Flight::Window && (280..283).contains(&t) {
                ft + 220.
            } else if self.case == Flight::Pressurized || fault {
                0.4 * ft
            } else {
                ft
            };
        let hpa = 1013.25 * (1. - cabin / 145442.).powf(5.25588) + self.noise() * 0.02;
        let speed_ft = ft + self.noise() * 1.;
        if self.case != Flight::NoCabinSensor {
            self.row("device_pressure", &format!("{hpa:.3}"));
        }
        if matches!(
            self.case,
            Flight::Navigator | Flight::Quiet | Flight::MissingEpoch
        ) || !((if fault { 440 } else { 452 })..455).contains(&t)
        {
            self.wire(&encode_pressure_altitude_record(
                (static_ft + if fault { 100. } else { 0. }) as f32,
            ));
            if self.case != Flight::Device
                && !(self.case == Flight::SourceSwitch && t >= 140)
                && !(self.case == Flight::MissingEpoch && self.ms == 150200)
            {
                self.gnss(lat, lon, speed_ft * 0.3048, speed);
            }
            self.axes(t);
        }
        if !self.real && self.ms.is_multiple_of(1000) {
            self.row(
                "device_gps",
                &format!("{lat},{lon},{:.2},3,{speed},39,10", speed_ft * 0.3048),
            );
        }
    }
    fn gnss(&mut self, lat: f64, lon: f64, m: f64, kt: f64) {
        let utc = 43200 + ((self.ms + self.shift) / 1000) as u32;
        let gga = encode_nmea_gga_record(lat, lon, m, 10, utc);
        let rmc = encode_nmea_rmc_record(lat, lon, kt, 39., -12.1, utc);
        if self.ms.is_multiple_of(1000) {
            self.wire(&gga);
            self.wire(&rmc);
        }
        let fraction = ((self.ms % 1000) / 10) as u8;
        for record in [gga, rmc] {
            if let Some(data) = flight::fast_fix(&record, fraction) {
                self.wire(&data);
            }
        }
        self.data(
            0x2005,
            b"$GPGSA,A,3,01,02,03,04,05,06,07,08,09,10,,,1,1,1\r\n",
        );
    }
}

// Coalesce one, two and three samples. The last pre-pause receipt
// is at 299800 ms, and the next is exactly one second later.
fn receipt(tick: u64, real: bool) -> u64 {
    let ms = tick * 200;
    if !real {
        return ms;
    }
    if (300000..=300800).contains(&ms) {
        return 300800;
    }
    ms + match tick % 6 {
        0 | 3 => 200,
        2 => 400,
        _ => 0,
    }
}

pub fn write(dir: &Path, case: Flight) -> Test {
    build(dir, case, Variant::Clean)
}
pub fn build(dir: &Path, case: Flight, variant: Variant) -> Test {
    numbered(dir, case, variant, 0)
}
fn numbered(dir: &Path, case: Flight, variant: Variant, index: u32) -> Test {
    fs::create_dir_all(dir)?;
    let real = variant == Variant::Real;
    let mut r = Recorder {
        case,
        real,
        received: 0,
        dir,
        ms: 0,
        text: String::new(),
        parts: Vec::new(),
        heading: 350.,
        seed: 7 + index,
        shift: u64::from(index) * 1200000,
    };
    let end = match case {
        Flight::Long => 10800,
        Flight::Short => 3,
        Flight::Interrupted => 70,
        _ => 660,
    };
    let wait = end > 100
        && (real || matches!(case, Flight::Delayed | Flight::Missing | Flight::Different));
    let extra = if wait { 60 } else { 0 };
    for tick in 0..=(end + extra) * 5 {
        r.ms = tick * 200;
        r.received = receipt(tick, real);
        let elapsed = if wait && tick / 5 >= 35 {
            (tick / 5).saturating_sub(extra).max(35)
        } else {
            tick / 5
        };
        let t = if case == Flight::Long && elapsed >= 440 {
            elapsed.saturating_sub(10140).max(439)
        } else {
            elapsed
        };
        if tick.is_multiple_of(300) {
            if tick > 0 && tick.is_multiple_of(1500) {
                r.save()?;
            }
            r.row(
                "clock",
                &clock(
                    r.shift
                        + if case == Flight::ClockStep && t >= 360 {
                            r.ms - 90000
                        } else {
                            r.received
                        },
                ),
            );
        }
        if tick.is_multiple_of(5) {
            if wait {
                r.wait_step(tick / 5);
            }
            events(&mut r, t);
            r.panel(t);
        }
        r.sensors(t);
    }
    if case == Flight::RecoveryCut {
        r.ms += 200;
        r.received = r.ms;
        r.row(
            "gap",
            r#"{"reason":"write_error","from_ms":660000,"dropped":1}"#,
        );
    }
    r.save()?;
    finish(r)
}
fn events(r: &mut Recorder<'_>, t: u64) {
    let case = r.case;
    if matches!(t, 0 | 60 | 640) {
        r.state(t == 60, false);
    }
    if case == Flight::SequenceGap && t == 400 {
        r.row(
            "gap",
            r#"{"reason":"backlog","from_ms":399900,"dropped":2}"#,
        );
        r.state(true, false);
    }
    if case == Flight::Gap && t == 296 {
        r.row(
            "gap",
            r#"{"reason":"backlog","from_ms":295900,"dropped":2}"#,
        );
        r.state(true, false);
    }
    if case == Flight::Interrupted && t == 35 {
        r.row(
            "gap",
            r#"{"reason":"write_error","from_ms":34900,"dropped":3}"#,
        );
        r.state(false, false);
    }
    if case == Flight::Falling && t == 255 {
        r.state(true, false);
    }
    if case == Flight::BetweenTurns && t == 275 {
        r.row(
            "gap",
            r#"{"reason":"low_disk","from_ms":274900,"dropped":1}"#,
        );
        r.state(true, false);
    }
    if case == Flight::GroundSetting && t == 49 {
        r.state(false, false);
    }
    if case == Flight::Recovered && t == 380 {
        r.row("clock", &clock(r.ms + r.shift));
        r.row(
            "gap",
            r#"{"reason":"low_disk","from_ms":379900,"dropped":1}"#,
        );
        r.state(true, false);
    }
}
fn finish(r: Recorder<'_>) -> Test {
    let dir = r.dir;
    let case = r.case;
    let mut manifest = json!({"version":2,"parts":r.parts,"appBuild":"1","start":clock(r.shift),"end":clock(r.ms+r.shift),"panelSoftware":[]});
    if case == Flight::OpenGap {
        manifest.as_object_mut().ok_or("object")?.insert(
            "openGap".into(),
            json!({"from_ms":r.ms,"dropped":1,"reason":"low_disk"}),
        );
    }
    fs::write(dir.join("manifest.json"), manifest.to_string())?;
    if case == Flight::Cut {
        use std::io::Write;
        fs::OpenOptions::new()
            .append(true)
            .open(dir.join("part-003.tsv"))?
            .write_all(b"660001\tdevice_to_controller\t01")?;
    }
    uplinks::references(dir, case)
}

pub use campaign::check_positions;
