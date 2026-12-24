use super::*;

fn at(heading_deg: f64, pitch_deg: f64, roll_deg: f64) -> RadarPlatform {
    RadarPlatform {
        at: SimInstant::from_ticks_u128(0),
        position: Geodetic::from_degrees(26.0, -76.0, 3_000.0),
        velocity_ned_m_s: DVec3::ZERO,
        heading_rad: heading_deg.to_radians(),
        pitch_rad: pitch_deg.to_radians(),
        roll_rad: roll_deg.to_radians(),
    }
}

#[test]
fn the_airframe_turns_the_way_its_angles_are_signed() {
    let near = |got: DVec3, want: [f64; 3]| {
        assert!(got.distance(DVec3::from_array(want)) < 1.0e-12, "{got}");
    };
    near(at(90.0, 0.0, 0.0).ned(DVec3::X), [0.0, 1.0, 0.0]);
    near(at(0.0, 90.0, 0.0).ned(DVec3::X), [0.0, 0.0, -1.0]);
    near(at(0.0, 0.0, 90.0).ned(DVec3::Y), [0.0, 0.0, 1.0]);
    near(at(90.0, 0.0, 90.0).ned(DVec3::Z), [1.0, 0.0, 0.0]);
}
