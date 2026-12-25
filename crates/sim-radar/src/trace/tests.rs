use core::cell::Cell;

use sim_atmosphere::AtmosphereField;
use sim_rf::{OpenSea, RadarSurface, to_db};

use super::*;
use crate::fixtures::{Broken, Hills, Rain, Unmapped, dry, from_home_m, home, utc};

/// Loss law of the WP-3D's frequency, worked out apart from this crate.
fn loss_db_km(rate_mm_h: f64) -> f64 {
    3.369_094e-4 * rate_mm_h.powf(1.661_696)
}

fn range_m(gate: usize) -> f64 {
    (gate as f64 + 0.5) * 750.0
}

fn paint(
    (height_m, tilt_deg): (f64, f64),
    air: &dyn AtmosphereField,
    surface: &dyn RadarSurface,
    gates: u32,
) -> Result<Vec<GateEcho>, RfError> {
    let scene = RfScene {
        air,
        surface,
        emitters: &[],
        utc: utc(),
    };
    let pointing = Pointing {
        antenna: home(height_m),
        bearing_rad: 1.0,
        elevation_deg: tilt_deg,
    };
    trace(&RadarSpec::wp3d_lower_fuselage(), scene, &pointing, gates)
}

fn rain_db(echoes: &[GateEcho], gate: usize) -> f64 {
    to_db(echoes[gate].precipitation_w)
}

#[test]
fn rain_that_fills_the_beam_echoes_as_the_radar_equation_says() {
    let echoes = paint((10_000.0, 0.0), &Rain(|_: &Geodetic| 10.0), &Unmapped, 40).unwrap();
    // Constant, Z = 300 R^1.35, inverse square and two-way loss, by hand.
    let want_w = 9.106_43e-10;
    let got_w = echoes[39].precipitation_w;
    assert!((got_w / want_w - 1.0).abs() < 1.0e-3, "{got_w}");
    assert_eq!(echoes[39].surface_w, 0.0);
}

#[test]
fn a_wall_of_rain_dims_what_lies_behind_it_by_the_path_through_it() {
    let light = 5.0;
    let heavy = 42.0;
    // Thirteen whole gates of wall, 30 to 39.75 km out.
    let wall = Rain(|at: &Geodetic| {
        let out = from_home_m(at);
        if (30.0e3..39.75e3).contains(&out) {
            heavy
        } else {
            light
        }
    });
    let open = paint((6_000.0, 0.0), &Rain(|_: &Geodetic| light), &Unmapped, 80).unwrap();
    let walled = paint((6_000.0, 0.0), &wall, &Unmapped, 80).unwrap();
    assert_eq!(open[..40], walled[..40]);
    assert!(rain_db(&walled, 45) > rain_db(&open, 45) + 10.0);
    let path_db = 2.0 * 9.75 * (loss_db_km(heavy) - loss_db_km(light));
    for gate in [54, 60, 79] {
        let dimmed_db = rain_db(&open, gate) - rain_db(&walled, gate);
        assert!((dimmed_db - path_db).abs() < 1.0e-3, "{gate}: {dimmed_db}");
    }
}

/// Marks (1985) put the WP-3D's mean loss to an unevenly filled beam at about
/// 5 dB at 100 km and up to 30 dB at 300 km, from 1.5 km up. The figures here
/// are a fine integral of a 4.1 degree beam over rain that is even up to 5 km
/// and whose echo falls 6 dB a kilometre above, as in a hurricane, with the
/// loss each ray picks up in it.
#[test]
fn far_rain_reads_weak_because_the_beam_outgrows_it() {
    let falling = Rain(|at: &Geodetic| {
        let above_km = (at.height_m - 5_000.0).max(0.0) * 1.0e-3;
        10.0_f64.powf(-0.6 * above_km / 1.35)
    });
    let spec = RadarSpec::wp3d_lower_fuselage();
    let one_metre_db = to_db(spec.set.weather_constant_w_m2() * spec.rain.coefficient);
    for (tilt_deg, losses) in [
        (1.0, [(66, 0.089), (133, 1.257), (266, 5.233), (400, 9.441)]),
        (
            2.0,
            [(66, 0.154), (133, 2.937), (266, 9.545), (400, 15.241)],
        ),
        (
            3.0,
            [(66, 0.585), (133, 6.327), (266, 16.328), (400, 23.778)],
        ),
    ] {
        let echoes = paint((1_500.0, tilt_deg), &falling, &OpenSea, 401).unwrap();
        for (gate, want_db) in losses {
            let filled_db = one_metre_db - 20.0 * range_m(gate).log10();
            let loss_db = filled_db - rain_db(&echoes, gate);
            assert!(
                (loss_db - want_db).abs() < 0.25,
                "tilt {tilt_deg}, gate {gate}: {loss_db} against {want_db}"
            );
        }
    }
}

/// Rain up to `top_m`. Its sharp top blurs over the kilometre between two air
/// samples.
fn rain_up_to(top_m: f64) -> impl AtmosphereField {
    Rain(move |at: &Geodetic| if at.height_m <= top_m { 10.0 } else { 0.0 })
}

#[test]
fn a_ridge_hides_the_rain_behind_it() {
    let ridge = Hills(|out: f64| {
        if (20.0e3..22.0e3).contains(&out) {
            2_000.0
        } else {
            0.0
        }
    });
    let plain = Hills(|_| 0.0);
    let view = (1_500.0, 1.0);
    let open = paint(view, &rain_up_to(1_500.0), &plain, 90).unwrap();
    let hidden = paint(view, &rain_up_to(1_500.0), &ridge, 90).unwrap();
    assert_eq!(open[..27], hidden[..27]);
    // The crest stands 1.3 degrees up, 3.1 km high by the time the beam is 60
    // km out.
    for gate in 80..90 {
        assert!(open[gate].precipitation_w > 0.0);
        assert_eq!(hidden[gate], GateEcho::default(), "gate {gate}");
    }
    // The face of the ridge stands across the beam and outshines level ground.
    let face_db = to_db(hidden[27].surface_w) - to_db(open[27].surface_w);
    assert!(face_db > 8.0, "{face_db}");
}

/// Worked out apart from this crate: constant-gamma land 30 km out, 5.77
/// degrees below an antenna at 3 km.
#[test]
fn flat_land_echoes_as_the_radar_equation_says() {
    let land = Hills(|_| 0.0);
    for (tilt_deg, want_w) in [
        (-5.0, 7.910_79e-9),
        (0.0, 1.635_47e-13),
        (8.0, 9.619_33e-14),
    ] {
        let echoes = paint((3_000.0, tilt_deg), &dry(), &land, 41).unwrap();
        let got_w = echoes[40].surface_w;
        assert!((got_w / want_w - 1.0).abs() < 1.0e-3, "{tilt_deg}: {got_w}");
        assert_eq!(echoes[40].precipitation_w, 0.0);
    }
}

#[test]
fn the_sea_returns_nothing_before_the_first_pulse_or_past_the_horizon() {
    let echoes = paint((3_000.0, 0.0), &dry(), &OpenSea, 320).unwrap();
    // The first gate whose middle lies further than the sea below.
    assert!(echoes[..4].iter().all(|echo| echo.surface_w == 0.0));
    assert!(echoes[4].surface_w > 0.0);
    // 4/3 Earth puts the horizon 225.85 km away.
    assert!(echoes[300].surface_w > 0.0);
    assert!(echoes[302..].iter().all(|echo| echo.surface_w == 0.0));
}

#[test]
fn unmapped_ground_gives_no_echo_but_the_earth_still_hides_the_rain() {
    let echoes = paint((3_000.0, 0.0), &rain_up_to(1_000.0), &Unmapped, 600).unwrap();
    assert!(echoes.iter().all(|echo| echo.surface_w == 0.0));
    assert!(echoes[250].precipitation_w > 0.0);
    // Even blurred to 2 km deep, the rain is under the horizon 410 km out.
    assert!(echoes[560..].iter().all(|echo| echo.precipitation_w == 0.0));
}

#[test]
fn a_broken_ground_store_is_reported_with_the_range_it_failed_at() {
    let ground = Broken {
        reads: Cell::new(7),
    };
    let Err(RfError::Surface { range_m: at_m, .. }) = paint((3_000.0, 0.0), &dry(), &ground, 20)
    else {
        panic!("the failure was swallowed");
    };
    assert_eq!(at_m, range_m(7));
}
