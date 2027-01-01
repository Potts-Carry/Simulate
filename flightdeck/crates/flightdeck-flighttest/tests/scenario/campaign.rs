use super::{
    Flight, Path, Recorder, Test, Variant, clock, encode_nmea_gga_record, encode_nmea_rmc_record,
    encode_pressure_altitude_record, finish, fs, numbered,
};
use flightdeck_flighttest::{Report, report};
type Trial = Result<Report, Box<dyn std::error::Error>>;

// Three separate starts, fresh sensor noise and separate landings.
pub fn series(case: Flight, mode: Variant) -> Trial {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let mut dirs = Vec::new();
    for n in 0..3 {
        let dir = d.path().join(n.to_string());
        numbered(&dir, case, mode, n)?;
        dirs.push(dir);
    }
    let paths = dirs.iter().map(|d| d.as_path()).collect::<Vec<_>>();
    Ok(report(&paths, paths.first().copied())?)
}

// Measure the candidate alert during a full test flight, plus three
// independent long sectors with pressure and 1 Hz GPS logged throughout.
pub fn exposure(case: Flight, mode: Variant) -> Trial {
    let d = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?;
    let first = d.path().join("test");
    numbered(&first, case, mode, 0)?;
    let mut dirs = vec![first];
    for n in 0..3 {
        let dir = d.path().join(n.to_string());
        sector(&dir, mode, n)?;
        dirs.push(dir);
    }
    let paths = dirs.iter().map(|d| d.as_path()).collect::<Vec<_>>();
    Ok(report(&paths, paths.first().copied())?)
}

fn sector(dir: &Path, mode: Variant, index: u32) -> Test {
    fs::create_dir_all(dir)?;
    let shift = 1200000 + u64::from(index) * 13200000;
    let mut r = Recorder {
        case: Flight::Normal,
        real: mode == Variant::Real,
        received: 0,
        dir,
        ms: 0,
        text: String::new(),
        parts: Vec::new(),
        heading: 0.,
        seed: 60 + index,
        shift,
    };
    for t in 0..=12300_u64 {
        r.ms = t * 1000;
        r.received = super::receipt(t * 5, r.real);
        if t % 900 == 0 {
            if t > 0 {
                r.save()?;
            }
            r.row("clock", &clock(shift + r.received));
        }
        if matches!(t, 0 | 60 | 12240) {
            r.state(t == 60, false);
        }
        let airborne = (60..12240).contains(&t);
        let speed = if airborne { 100. } else { 0. };
        let ft = (t
            .saturating_sub(60)
            .min(12240u64.saturating_sub(t))
            .min(300)
            * 10) as f64;
        let cabin = 1013.25 * (1. - ft / 145442.).powf(5.25588) + r.noise() * 0.02;
        r.row("device_pressure", &format!("{cabin:.3}"));
        r.wire(&encode_pressure_altitude_record(ft as f32));
        let lat = 40. + 350. / 600. + t.saturating_sub(60).min(12180) as f64 / 2160.;
        let lon = -74. - 442. / 600.;
        let metres = (ft + r.noise()) * 0.3048;
        let utc = 43200 + (shift / 1000 + t) as u32;
        r.wire(&encode_nmea_gga_record(lat, lon, metres, 10, utc));
        r.wire(&encode_nmea_rmc_record(lat, lon, speed, 0., 0., utc));
        if !r.real {
            r.row(
                "device_gps",
                &format!("{lat},{lon},{metres},3,{speed},0,10"),
            );
        }
    }
    r.save()?;
    finish(r)
}
pub fn check_positions(dir: &Path) -> Test {
    let mut kept = 0;
    for item in fs::read_dir(dir)? {
        for line in fs::read_to_string(item?.path())?.lines() {
            if let Some((_, gps)) = line.split_once("\tdevice_gps\t") {
                let lat = gps.split(',').next().ok_or("latitude")?.parse::<f64>()?;
                assert!((lat - (40. + 350. / 600.)).abs() < 0.055);
                kept += 1;
            }
        }
    }
    assert!(kept > 10);
    Ok(())
}
