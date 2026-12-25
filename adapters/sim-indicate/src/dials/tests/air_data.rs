use super::{FIGHTER, FT_TO_M, GaugeIndications, MPH_TO_M_S, dials, slot, values, wrapped_deg};
use crate::dials::{DialSource, bake_face};
use indicate_instrument_glyphs::FaceTable;

#[test]
fn the_d7_starts_upright_and_follows_the_single_turn_scale() {
    let panel = dials(FIGHTER);
    let dial = &slot(&panel, "flight_airspeed").dial;
    for (speed, angle) in [
        (0., 0.),
        (50., 22.2),
        (80., 58.9),
        (100., 91.1),
        (115., 108.25),
        (150., 151.6),
        (250., 225.1),
        (400., 282.5),
        (500., 333.3),
    ] {
        let input = GaugeIndications {
            airspeed_m_s: Some(speed * MPH_TO_M_S),
            ..GaugeIndications::default()
        };
        assert_angle(dial, &input, angle);
    }
    let image = bake_face(dial, 768, &FaceTable::DEFAULT).unwrap();
    assert!(lit(&image, dial, 0., -0.89));
    assert!(!lit(&image, dial, 0.165, -0.903));
}

fn assert_angle(dial: &DialSource, input: &GaugeIndications, target: f32) {
    let pose = dial.pose(&values(dial, input));
    let theta = wrapped_deg(pose.pointers[0].angle_rad);
    assert!(pose.pointers[0].live && !pose.flag);
    let error = (theta - target + 180.).rem_euclid(360.) - 180.;
    assert!(error.abs() < 0.04, "{theta} degrees, expected {target}");
}

#[test]
fn the_c2_points_at_opposite_ends_of_the_same_bracket() {
    let panel = dials(FIGHTER);
    let dial = &slot(&panel, "flight_rate_of_climb").dial;
    for (rate, angle) in [
        (0., 0.),
        (500., 23.5),
        (1000., 45.4),
        (1500., 62.6),
        (2000., 79.8),
        (4000., 129.),
        (6000., 169.6),
    ] {
        for sign in [-1., 1.] {
            let input = GaugeIndications {
                vertical_speed_m_s: Some(f64::from(sign) * rate * FT_TO_M / 60.),
                ..GaugeIndications::default()
            };
            assert_angle(dial, &input, -90. + sign * angle);
        }
    }
    let image = bake_face(dial, 768, &FaceTable::DEFAULT).unwrap();
    assert!(lit(&image, dial, 0.883, 0.));
    assert!(!lit(&image, dial, 0.95, 0.));
    for sign in [-1., 1.] {
        assert!(lit(&image, dial, -0.68, 0.218 * sign));
    }
}

pub(super) fn lit(image: &crate::dials::FaceBake, dial: &DialSource, x: f32, y: f32) -> bool {
    let side = image.width as f32;
    let pixel =
        |d: f32| (side * (0.5 + d * dial.face_radius_mm() / dial.case_diameter_mm())) as usize;
    image.rgba[4 * (pixel(y) * image.width as usize + pixel(x)) + 3] > 100
}
