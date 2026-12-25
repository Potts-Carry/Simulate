use sim_atmosphere::StandardAtmosphere;
use sim_geo::{Geodetic, UtcTime, geodetic_to_ecef};
use sim_rf::{Antenna, Band, Emitter, RadarSurface, RfScene, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;

use super::super::{build_aviate_x500_with_ground, step_aviate_x500};
use super::*;
use crate::weather_rig::SharedWeatherField;

const HOVER_M: f64 = 40.0;

struct Flat;

impl RadarSurface for Flat {
    fn patch(&self, _: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 0.0,
            kind: SurfaceKind::Land,
        }))
    }
}

fn above(height_m: f64) -> Geodetic {
    Geodetic::from_degrees(39.3, -75.5, height_m)
}

/// A van 300 m away that fills the band from `lowest_hz` to `highest_hz` with 10 W.
fn van(lowest_hz: f64, highest_hz: f64) -> Emitter {
    let mut foot = above(0.0);
    foot.lat_rad += 300.0 / 6.37e6;
    Emitter {
        antenna: Antenna::Mast {
            foot,
            height_m: 3.0,
        },
        band: Band {
            center_hz: f64::midpoint(lowest_hz, highest_hz),
            width_hz: highest_hz - lowest_hz,
        },
        radiated_dbm: 40.0,
    }
}

fn satellites() -> Emitter {
    van(1_565.0e6, 1_586.0e6)
}

fn link() -> Emitter {
    van(915.0e6, 928.0e6)
}

fn hovering() -> AviateX500Rig {
    let wx = SharedWeatherField::default();
    build_aviate_x500_with_ground(above(HOVER_M), 0.0, Some(0.0), &wx).expect("x500")
}

fn hands_off() -> ControlInputs {
    ControlInputs {
        throttle: 0.5,
        ..ControlInputs::default()
    }
}

/// Flies `rig` for `seconds` among `emitters` and returns where it truly is and moves, north,
/// east and down of where it started.
fn fly(
    rig: &mut AviateX500Rig,
    seconds: u32,
    controls: ControlInputs,
    emitters: &[Emitter],
) -> (DVec3, DVec3) {
    let scene = RfScene {
        air: &StandardAtmosphere,
        surface: &Flat,
        emitters,
        utc: UtcTime::from_unix_seconds(1_780_000_000.0),
    };
    for _ in 0..seconds * 400 {
        rig.step_radios(scene).expect("radio");
        step_aviate_x500(rig, controls).expect("step");
    }
    let state = rig.body.output();
    let from = geodetic_to_ecef(&above(HOVER_M));
    let ned = |ecef| rig.origin_frame.ecef_to_ned_vector(ecef);
    (ned(state.position_ecef - from), ned(state.velocity_ecef))
}

#[test]
fn without_satellites_a_drone_keeps_its_height_and_leans_where_the_stick_points() {
    let mut rig = hovering();
    fly(&mut rig, 2, hands_off(), &[]);
    assert!(rig.knows_place());
    let (place, _) = fly(&mut rig, 40, hands_off(), &[satellites()]);
    assert!(!rig.knows_place() && rig.hears_operator() && rig.is_armed());
    assert!(place.z.abs() < 3.0, "{:.1} m of height lost", place.z);

    let forward = ControlInputs {
        pitch: -0.5,
        ..hands_off()
    };
    let (_, before) = fly(&mut rig, 0, forward, &[]);
    let (place, after) = fly(&mut rig, 4, forward, &[satellites()]);
    assert!(after.x - before.x > 3.0, "from {before} to {after}");
    assert!(place.z.abs() < 5.0, "{:.1} m of height lost", place.z);

    fly(&mut rig, 30, hands_off(), &[]);
    let (_, still) = fly(&mut rig, 10, hands_off(), &[]);
    assert!(rig.knows_place() && still.length() < 0.5, "{still}");
}

#[test]
fn a_drone_told_to_land_without_satellites_comes_down_and_stops() {
    let mut rig = hovering();
    fly(&mut rig, 20, hands_off(), &[satellites()]);
    rig.command_land();
    let (place, _) = fly(&mut rig, 70, hands_off(), &[satellites()]);
    assert!(!rig.is_armed(), "{:.1} m below the start", place.z);
    assert!((place.z - HOVER_M).abs() < 0.5, "{:.1} m down", place.z);
}

/// The way home takes a position, and there is nobody left to fly it by hand.
#[test]
fn a_drone_without_link_and_satellites_sinks_to_the_ground() {
    let mut rig = hovering();
    let mut far = above(0.0);
    far.lat_rad -= 2_000.0 / 6.37e6;
    rig.operate_from(far);
    let both = [satellites(), link()];
    let (place, _) = fly(&mut rig, 90, hands_off(), &both);
    assert!(!rig.hears_operator() && !rig.knows_place());
    assert!(!rig.is_armed(), "{:.1} m below the start", place.z);
}
