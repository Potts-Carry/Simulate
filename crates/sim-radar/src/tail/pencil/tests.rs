use sim_atmosphere::AtmosphereField;
use sim_rf::{OpenSea, RadarSurface, to_db};

use super::*;
use crate::fixtures::{Hills, Rain, Unmapped, WIND_M_S, dry, from_home_m, home, utc};

const FORWARD_M_S: f64 = 130.0;

/// A beam due east, `elevation_deg` over the horizon, of a set that flies
/// north.
fn eastward(height_m: f64, elevation_deg: f64) -> Aim {
    let (sin, cos) = elevation_deg.to_radians().sin_cos();
    Aim {
        antenna: home(height_m),
        velocity_ned_m_s: DVec3::ZERO,
        axis: DVec3::new(0.0, cos, -sin),
        along: DVec3::X,
    }
}

fn look(aim: &Aim, air: &dyn AtmosphereField, surface: &dyn RadarSurface) -> Vec<GateEcho> {
    let scene = RfScene {
        air,
        surface,
        emitters: &[],
        utc: utc(),
    };
    trace(&TailSpec::wp3d_tail(), scene, aim).unwrap()
}

fn gate(range_m: f64) -> usize {
    (range_m / 150.0) as usize
}

#[test]
fn rain_that_fills_the_beam_echoes_as_the_radar_equation_says() {
    let echoes = look(
        &eastward(6_000.0, 0.0),
        &Rain(|_: &Geodetic| 10.0),
        &Unmapped,
    );
    // The set's constant, Z = 300 R^1.35, inverse square and 0.1744 dB/km each
    // way, by hand.
    for range_m in [5_025.0, 20_025.0, 60_075.0] {
        let want_db = to_db(5.552_93e-5 * 6_716.2 / (range_m * range_m)) - 0.348_8 * range_m / 1e3;
        let got = echoes[gate(range_m)];
        let got_db = to_db(got.precipitation_w);
        assert!((got_db - want_db).abs() < 0.02, "{range_m}: {got_db}");
        assert_eq!(got.surface_w + got.sidelobe_w, 0.0);
    }
}

#[test]
fn a_still_set_reads_the_wind_and_the_falling_rain_along_its_beam() {
    for elevation_deg in [-20.0, 0.0, 35.0, 70.0] {
        let aim = eastward(6_000.0, elevation_deg);
        let echoes = look(&aim, &Rain(|_: &Geodetic| 10.0), &Unmapped);
        // The test air is as dense everywhere as at sea level.
        let fall = 2.6 * 6_716.2_f64.powf(0.107);
        let up = elevation_deg.to_radians().sin();
        let want = WIND_M_S * elevation_deg.to_radians().cos() - fall * up;
        let got = echoes[gate(5_000.0)].speed_m_s;
        assert!((got - want).abs() < 0.03, "{elevation_deg}: {got} {want}");
    }
}

/// The beam's two-way deviation is 9.96 mrad up and down and 7.075 mrad along
/// the fuselage. The first spreads the fall of the rain, the second the
/// aircraft's own speed.
#[test]
fn flying_along_spreads_the_speeds_across_the_beam() {
    let still = eastward(6_000.0, 0.0);
    let flying = Aim {
        velocity_ned_m_s: DVec3::X * FORWARD_M_S,
        ..still
    };
    let spread = |aim: &Aim| look(aim, &Rain(|_: &Geodetic| 10.0), &Unmapped)[60].spread_m_s;
    let by_fall = 2.6 * 6_716.2_f64.powf(0.107) * 9.96e-3;
    let by_flight = FORWARD_M_S * 7.075e-3;
    assert!((spread(&still) - by_fall).abs() < 1.0e-3);
    assert!((spread(&flying) - by_fall.hypot(by_flight)).abs() < 1.0e-3);
}

#[test]
fn the_sea_shows_as_a_ring_whose_radius_is_the_height_of_the_aircraft() {
    let up = eastward(3_000.0, 45.0);
    let echoes = look(&up, &dry(), &OpenSea);
    let first = echoes.iter().position(|e| e.sidelobe_w > 0.0).unwrap();
    assert_eq!(first, gate(3_000.0));
    let peak = echoes.iter().map(|e| e.sidelobe_w).fold(0.0_f64, f64::max);
    assert_eq!(peak, echoes[first].sidelobe_w);
    let noise_w = TailSpec::wp3d_tail().set.noise_power_w();
    assert!(peak > 10.0 * noise_w, "{}", peak / noise_w);
    let reach = echoes.iter().filter(|e| e.sidelobe_w > noise_w).count();
    // The published ring is about 2 km thick.
    let thick_m = 150.0 * reach as f64;
    assert!((1_500.0..2_500.0).contains(&thick_m), "{thick_m} m");
    assert!(echoes.iter().all(|e| e.surface_w == 0.0));
}

#[test]
fn the_main_beam_strikes_the_sea_where_it_points_and_reads_it_as_still() {
    let down = eastward(3_000.0, -30.0);
    let echoes = look(&down, &dry(), &OpenSea);
    let brightest = (0..echoes.len())
        .max_by(|a, b| echoes[*a].surface_w.total_cmp(&echoes[*b].surface_w))
        .unwrap();
    assert!(brightest.abs_diff(gate(6_000.0)) <= 2, "{brightest}");
    assert_eq!(echoes[brightest].speed_m_s, 0.0);
}

#[test]
fn a_ridge_hides_the_rain_behind_it() {
    let ridge = Hills(|out: f64| {
        if (20.0e3..21.0e3).contains(&out) {
            4_000.0
        } else {
            0.0
        }
    });
    let air = Rain(|at: &Geodetic| if from_home_m(at) > 25.0e3 { 10.0 } else { 0.0 });
    let level = eastward(3_000.0, 0.0);
    let rain = |surface: &dyn RadarSurface| -> f64 {
        let echoes = look(&level, &air, surface);
        echoes.iter().map(|e| e.precipitation_w).sum()
    };
    assert!(rain(&Hills(|_| 0.0)) > 0.0);
    assert_eq!(rain(&ridge), 0.0);
}

#[test]
fn the_beam_turns_clockwise_from_the_top_seen_from_behind() {
    let near = |got: DVec3, want: [f64; 3]| {
        assert!(got.distance(DVec3::from_array(want)) < 1.0e-12, "{got}");
    };
    let (sin, cos) = 20.0_f64.to_radians().sin_cos();
    near(aim_in_body(0.0, 0.0).0, [0.0, 0.0, -1.0]);
    near(aim_in_body(TAU / 4.0, 0.0).0, [0.0, 1.0, 0.0]);
    near(aim_in_body(TAU / 2.0, 0.0).0, [0.0, 0.0, 1.0]);
    near(
        aim_in_body(TAU / 4.0, 20.0_f64.to_radians()).0,
        [sin, cos, 0.0],
    );
    near(
        aim_in_body(TAU / 4.0, -20.0_f64.to_radians()).0,
        [-sin, cos, 0.0],
    );
    let (axis, along) = aim_in_body(1.0, 0.35);
    assert!(axis.dot(along).abs() < 1.0e-12);
}
