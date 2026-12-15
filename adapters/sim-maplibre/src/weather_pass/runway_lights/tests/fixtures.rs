//! Fixture-specific photometry, geometry and operational timing.

use super::super::fixture::{AMBER, GREEN, RED, STROBE, WHITE};
use super::{
    ApproachLightSystem as Als, DVec3, GpuRunwayLight, RunwayEdgeLightIntensity as Edge,
    RunwayEnuFrame, RunwayLightGroupLevels as Levels, VgsiSide, VgsiSystem,
    emit_runway_lights_in_frame as emit, frame_for_camera, synthetic_runway, vgsi_only_levels,
};

fn is_color(lamp: &GpuRunwayLight, color: [f64; 3]) -> bool {
    let [r, g, b, ..] = lamp.color_intensity;
    [r, g, b] == color.map(|c| c as f32)
}

fn radius_and_power(lamp: &GpuRunwayLight) -> (f32, f32) {
    let [.., radius] = lamp.pos_radius;
    let [.., intensity] = lamp.color_intensity;
    (radius, intensity)
}

#[test]
fn apertures_are_independent_of_step_and_class_order_is_preserved() -> Result<(), &'static str> {
    let mut rwy = synthetic_runway(3000.0, 45.0, 3.0, VgsiSystem::None, Als::None);
    let frame = frame_for_camera(&rwy, DVec3::new(0.0, -1500.0, 80.0));
    let mut previous = (f32::INFINITY, f32::INFINITY);
    for class in [Edge::High, Edge::Medium, Edge::Low] {
        rwy.edge_lights = class;
        let edge = |level| {
            let levels = Levels {
                edge: level,
                ..Levels::OFF
            };
            emit(&frame, &rwy, levels, 0.0, 1.0)
                .first()
                .map(radius_and_power)
        };
        let (radius, power) = edge(1.0).ok_or("no edge")?;
        assert!(radius < previous.0 && power < previous.1);
        assert_eq!(edge(0.25), Some((radius, power * 0.25)));
        assert!(edge(0.0).is_none());
        previous = (radius, power);
    }
    Ok(())
}

#[test]
fn als_barrettes_and_crossbars_do_not_stack_white_and_red() {
    let levels = Levels {
        approach_steady: 1.0,
        ..Levels::OFF
    };
    for (kind, white, red) in [
        (Als::Alsf2, 144, 54),
        (Als::Alsf1, 126, 17),
        (Als::Malsr, 45, 0),
    ] {
        let rwy = synthetic_runway(3000.0, 45.0, 3.0, VgsiSystem::None, kind);
        let frame = frame_for_camera(&rwy, DVec3::new(0.0, -1600.0, 95.0));
        let row = emit(&frame, &rwy, levels, 0.0, 1.0);
        assert_eq!(
            row.iter().filter(|lamp| is_color(lamp, WHITE)).count(),
            white
        );
        assert_eq!(row.iter().filter(|lamp| is_color(lamp, RED)).count(), red);
        for lamp in row.iter().filter(|lamp| is_color(lamp, RED)) {
            assert!(
                !row.iter()
                    .any(|other| is_color(other, WHITE) && other.pos_radius == lamp.pos_radius)
            );
        }
    }
}

#[test]
fn rabbit_moves_toward_threshold_and_restarts_every_half_second() -> Result<(), &'static str> {
    for (kind, mid) in [(Als::Alsf2, -510.0), (Als::Malsr, -600.0)] {
        let rwy = synthetic_runway(3000.0, 45.0, 3.0, VgsiSystem::None, kind);
        let frame = frame_for_camera(&rwy, DVec3::new(0.0, -1600.0, 95.0));
        let levels = Levels {
            approach_flasher: 1.0,
            ..Levels::OFF
        };
        for (t, station) in [(0.0, -720.0), (0.25, mid), (0.5, -720.0)] {
            let lamps = emit(&frame, &rwy, levels, t, 1.0);
            let peak = lamps
                .iter()
                .max_by(|a, b| radius_and_power(a).1.total_cmp(&radius_and_power(b).1))
                .ok_or("missing flash")?;
            let [_, y, _, radius] = peak.pos_radius;
            assert!(is_color(peak, STROBE));
            assert_eq!(radius, 0.175);
            assert_eq!(y, 1600.0 + station);
        }
    }
    Ok(())
}

#[test]
fn green_thresholds_move_inward_and_red_end_bars_stay_at_the_pavement_ends()
-> Result<(), &'static str> {
    let mut rwy = synthetic_runway(3000.0, 45.0, 3.0, VgsiSystem::None, Als::None);
    rwy.displaced_threshold_m = 210.0;
    rwy.reciprocal_displaced_m = 120.0;
    rwy.landing_length_m = 2790.0;
    let levels = Levels {
        edge: 1.0,
        ..Levels::OFF
    };
    for (eye, green, red) in [(-1500.0, 210.0, 3000.0), (4500.0, 2880.0, 0.0)] {
        let origin = DVec3::new(0.0, -eye, -80.0);
        let frame = RunwayEnuFrame::from_enu_endpoints(
            origin,
            origin + DVec3::Y * 210.0,
            origin + DVec3::Y * 3000.0,
            &rwy,
        )
        .ok_or("invalid runway")?;
        let lamps = emit(&frame, &rwy, levels, 0.0, 1.0);
        let count = |station: f64, color| {
            lamps
                .iter()
                .filter(|lamp| {
                    let [x, y, ..] = lamp.pos_radius;
                    x.abs() < 22.0
                        && (f64::from(y) + eye - station).abs() < 0.01
                        && is_color(lamp, color)
                })
                .count()
        };
        assert!(count(green, GREEN) > 5 && count(red, RED) > 5);
        assert_eq!(count(green, RED) + count(red, GREEN), 0);
    }
    Ok(())
}

fn indicator(
    system: VgsiSystem,
    degrees: f64,
    t: f64,
    along: f64,
    night: f64,
) -> Option<GpuRunwayLight> {
    let rwy = synthetic_runway(3000.0, 45.0, 3.0, system, Als::None);
    let station = 12.0 / rwy.glidepath_rad.tan();
    let eye = DVec3::new(
        0.0,
        station - along,
        1.0 + along * degrees.to_radians().tan(),
    );
    let frame = frame_for_camera(&rwy, eye);
    emit(&frame, &rwy, vgsi_only_levels(), t, night)
        .into_iter()
        .next()
}

#[test]
fn single_box_indicators_follow_their_distinct_color_pulse_and_range_envelopes()
-> Result<(), &'static str> {
    let side = VgsiSide::Left;
    let tri = VgsiSystem::TriColor { side };
    for (elevation, color) in [(2.5, RED), (3.0, GREEN), (3.5, AMBER)] {
        let lamp = indicator(tri, elevation, 0.0, 1000.0, 0.0).ok_or("no tri-color light")?;
        assert!(is_color(&lamp, color));
    }
    assert!(indicator(tri, 3.0, 0.0, 2000.0, 0.0).is_none());
    assert!(indicator(tri, 3.0, 0.0, 2000.0, 1.0).is_some());
    let pulses = VgsiSystem::Pulsating { side };
    for angle in [3.0, 2.6, 1.0, 5.0] {
        let lamp = indicator(pulses, angle, 0.0, 1000.0, 0.0).ok_or("no pulsing light")?;
        let dim = indicator(pulses, angle, 0.12, 1000.0, 0.0).ok_or("no pulse minimum")?;
        assert_eq!(is_color(&lamp, RED), angle < 3.0);
        if (2.5..=3.25).contains(&angle) {
            assert_eq!(radius_and_power(&lamp), radius_and_power(&dim));
        } else {
            assert!(radius_and_power(&dim).1 < 0.02 * radius_and_power(&lamp).1);
        }
    }
    assert!(indicator(pulses, 3.0, 0.0, 7000.0, 0.0).is_none());
    assert!(indicator(pulses, 3.0, 0.0, 7000.0, 1.0).is_some());
    let papi = VgsiSystem::Papi4 { side };
    assert!(indicator(papi, 3.0, 0.0, 11_000.0, 0.0).is_none());
    assert!(indicator(papi, 3.0, 0.0, 11_000.0, 1.0).is_some());
    assert!(indicator(papi, 3.0, 0.0, 38_000.0, 1.0).is_none());
    Ok(())
}
