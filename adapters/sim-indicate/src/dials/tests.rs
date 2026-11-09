use std::f32::consts::TAU;

use indicate_instrument_analog::{DialReading, ScaleLaw};
use syspack::InstrumentPackDocument;

use super::{EngineGauges, GaugeIndications, PanelDials, bake_face};

const FIGHTER: &[u8] =
    include_bytes!("../../../../instruments/usaaf-1943-fighter/instruments.json");
const SIX_PACK: &[u8] =
    include_bytes!("../../../../instruments/ga-analog-six-pack/instruments.json");

const KT_TO_M_S: f64 = 1_852.0 / 3_600.0;
const MPH_TO_M_S: f64 = 0.447_04;
const FT_TO_M: f64 = 0.3048;
const INHG_TO_PA: f64 = 3_386.389;

fn dials(pack: &[u8]) -> PanelDials {
    let pack = InstrumentPackDocument::parse(pack).unwrap();
    let (dials, refused) = PanelDials::from_pack(&pack);
    assert!(refused.is_empty(), "{refused:?}");
    dials
}

fn slot<'a>(dials: &'a PanelDials, name: &str) -> &'a super::SlotDial {
    dials.slots().iter().find(|s| s.name == name).unwrap()
}

/// Clockwise from twelve, folded into `[0, 360)`.
fn wrapped_deg(rad: f32) -> f32 {
    rad.rem_euclid(TAU).to_degrees()
}

#[test]
fn every_slot_of_both_packs_makes_a_dial() {
    assert_eq!(dials(FIGHTER).slots().len(), 7);
    assert_eq!(dials(SIX_PACK).slots().len(), 4);
}

#[test]
fn the_fighter_airspeed_needle_sits_on_the_packs_scale_point() {
    let dials = dials(FIGHTER);
    let asi = &slot(&dials, "flight_left").dial;
    let data = GaugeIndications {
        airspeed_m_s: Some(300.0 * MPH_TO_M_S),
        ..GaugeIndications::default()
    }
    .resolve();
    let reading = asi.reading(&data.data, &data.engines());
    assert!(
        (reading.primary.unwrap() - 300.0).abs() < 0.05,
        "{reading:?}"
    );
    let pose = asi.pose(&reading);
    // The pack engraves 300 mph at 180 degrees from the reference mark.
    let law = asi.physical_build().unwrap().pointers[0].unwrap().law;
    let ScaleLaw::Piecewise { reference_deg, .. } = law else {
        panic!("airspeed is piecewise");
    };
    assert!((wrapped_deg(pose.pointers[0].angle_rad) - (reference_deg + 180.0)).abs() < 0.1);
    assert!(pose.pointers[0].live && !pose.flag);
}

#[test]
fn the_altimeter_hands_turn_once_per_thousand_ten_thousand_and_hundred_thousand_feet() {
    let dials = dials(FIGHTER);
    let alt = &slot(&dials, "flight_right").dial;
    let data = GaugeIndications {
        altitude_m: Some(12_345.0 * FT_TO_M),
        altimeter_setting_hpa: Some(1_013.25),
        ..GaugeIndications::default()
    }
    .resolve();
    let reading = alt.reading(&data.data, &data.engines());
    assert!(
        (reading.primary.unwrap() - 12_345.0).abs() < 0.5,
        "{reading:?}"
    );
    assert!(
        (reading.secondary.unwrap() - 29.92).abs() < 0.01,
        "{reading:?}"
    );
    let pose = alt.pose(&reading);
    // Lowest first: ten-thousands pointer, thousands hand, hundreds hand.
    let [ten_thousands, thousands, hundreds, _] = pose.pointers.map(|p| wrapped_deg(p.angle_rad));
    assert!((hundreds - 0.345 * 360.0).abs() < 0.2, "{hundreds}");
    assert!((thousands - 0.2345 * 360.0).abs() < 0.2, "{thousands}");
    assert!(
        (ten_thousands - 0.12345 * 360.0).abs() < 0.2,
        "{ten_thousands}"
    );
    assert!(pose.windows[0].live);
}

#[test]
fn each_engine_gauge_reads_its_own_engine() {
    let dials = dials(FIGHTER);
    let mut engines = [EngineGauges::default(); 4];
    engines[0] = EngineGauges {
        manifold_pressure_pa: Some(30.0 * INHG_TO_PA),
        rpm: Some(2_000.0),
    };
    engines[1] = EngineGauges {
        manifold_pressure_pa: Some(45.0 * INHG_TO_PA),
        rpm: Some(3_000.0),
    };
    let data = GaugeIndications {
        engines,
        engine_count: 2,
        ..GaugeIndications::default()
    }
    .resolve();
    let read = |name: &str| {
        let dial = &slot(&dials, name).dial;
        dial.reading(&data.data, &data.engines()).primary.unwrap()
    };
    assert!((read("engine_mp_left") - 30.0).abs() < 0.01);
    assert!((read("engine_mp_right") - 45.0).abs() < 0.01);
    assert!((read("engine_rpm_left") - 2_000.0).abs() < 0.5);
    assert!((read("engine_rpm_right") - 3_000.0).abs() < 0.5);
}

#[test]
fn a_dial_without_input_parks_and_flags() {
    let dials = dials(SIX_PACK);
    let asi = &slot(&dials, "top_left").dial;
    let pose = asi.pose(&DialReading::default());
    assert!(pose.flag && !pose.pointers[0].live);
    let state = GaugeIndications {
        airspeed_m_s: Some(100.0 * KT_TO_M_S),
        ..GaugeIndications::default()
    }
    .resolve();
    let kt = asi.reading(&state.data, &state.engines());
    assert!((kt.primary.unwrap() - 100.0).abs() < 0.05);
}

#[test]
fn the_face_bakes_with_luminous_paint_marked_in_alpha() {
    let dials = dials(FIGHTER);
    let asi = &slot(&dials, "flight_left").dial;
    let side = 256;
    let face = bake_face(asi, side).unwrap();
    assert_eq!(face.rgba.len(), (side * side * 4) as usize);
    let glowing = face.rgba.chunks(4).filter(|px| px[3] > 128).count();
    assert!(glowing > 200, "{glowing} luminous pixels");
    // The centre of the face carries no paint at all.
    let centre = ((side / 2) * side + side / 2) as usize * 4;
    assert_eq!(face.rgba[centre + 3], 0);
}

#[test]
fn the_same_dial_draws_whole_for_a_flat_panel() {
    use indicate_instrument_analog::Lighting;
    use indicate_instrument_descriptor::DesignFrame;
    use indicate_instrument_scene::{MAX_SCENE_BYTES, SceneWriter};

    let dials = dials(FIGHTER);
    let alt = &slot(&dials, "flight_right").dial;
    let pose = alt.pose(&DialReading {
        primary: Some(5_000.0),
        secondary: Some(29.92),
    });
    let mut scene = vec![0_u8; MAX_SCENE_BYTES];
    let mut writer = SceneWriter::new(&mut scene).unwrap();
    let frame = DesignFrame {
        width: 240.0,
        height: 240.0,
    };
    alt.draw_dial(&pose, Lighting::Day, frame, &mut writer)
        .unwrap();
    assert!(writer.finish() > 0);
}
