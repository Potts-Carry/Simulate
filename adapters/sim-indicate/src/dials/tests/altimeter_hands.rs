//! Altimeter hands of every built-in aircraft. The three-handed ones are held to
//! the angles they had before a pack could ask for a single hand.

use super::air_data::lit;
use super::{GaugeIndications, PanelDials, SlotDial, values, wrapped_deg};
use crate::dials::{FaceBake, bake_face};
use indicate_instrument_glyphs::FaceTable;
use syspack::InstrumentPackDocument;

/// Manifest, instruments and artwork of an aircraft with an altimeter.
struct Panel {
    aircraft: &'static str,
    manifest: &'static str,
    pack: &'static str,
    instruments: &'static [u8],
    artwork: &'static [u8],
}

macro_rules! panel {
    ($aircraft:literal, $pack:literal, $artwork:expr) => {
        Panel {
            aircraft: $aircraft,
            manifest: include_str!(concat!(
                "../../../../../vehicles/",
                $aircraft,
                "/syspack.json"
            )),
            pack: $pack,
            instruments: include_bytes!(concat!(
                "../../../../../instruments/",
                $pack,
                "/instruments.json"
            )),
            artwork: $artwork,
        }
    };
}

/// The built-in aircraft with an altimeter, the A6M2 apart. N642SP is the
/// C172S's own default aircraft.
const OTHERS: [Panel; 4] = [
    panel!("c172s", "ga-analog-six-pack", b"{}"),
    panel!("c172p", "ga-analog-six-pack", b"{}"),
    panel!(
        "p38g",
        "usaaf-1943-fighter",
        include_bytes!("../../../../../instruments/usaaf-1943-fighter/artwork.json")
    ),
    panel!(
        "wp3d",
        "wp3d-orion",
        include_bytes!("../../../../../instruments/wp3d-orion/artwork.json")
    ),
];

const ZERO: Panel = panel!(
    "a6m2",
    "ijn-1941-fighter",
    include_bytes!("../../../../../instruments/ijn-1941-fighter/artwork.json")
);

/// Altitude in metres and the angles recorded there, on every one of [`OTHERS`].
const COMMON: [(f64, [f32; 3]); 6] = [
    (-200., [-0.04122825, -0.41228247, -4.122825]),
    (0., [0.0, 0.0, 0.0]),
    (152.4, [0.031415924, 0.31415924, 3.1415923]),
    (1000., [0.20614123, 2.0614126, 20.614126]),
    (2500., [0.51535314, 5.1535316, 51.535313]),
    (5000., [1.0307063, 10.307063, 103.070625]),
];
/// Above 20,000 ft, where the six-pack's hands stop.
const SIX_PACK: [(f64, [f32; 3]); 3] = [
    (7500., [1.2566371, 12.566371, 125.663704]),
    (9876.5, [1.2566371, 12.566371, 125.663704]),
    (12_345.678, [1.2566371, 12.566371, 125.663704]),
];
/// The same altitudes on an altimeter that reads to 50,000 ft.
const HIGH: [(f64, [f32; 3]); 3] = [
    (7500., [1.5460594, 15.460594, 154.60593]),
    (9876.5, [2.035954, 20.35954, 203.5954]),
    (12_345.678, [2.544953, 25.449535, 254.49533]),
];

fn printed(panel: &Panel) -> PanelDials {
    assert!(
        panel
            .manifest
            .contains(&format!("\"id\": \"{}\"", panel.pack)),
        "{} flies another instrument pack",
        panel.aircraft
    );
    let pack = InstrumentPackDocument::parse(panel.instruments).unwrap();
    PanelDials::from_pack(&pack, &[])
        .0
        .printed(&serde_json::from_slice(panel.artwork).unwrap())
        .unwrap()
}

fn altimeter(dials: &PanelDials) -> &SlotDial {
    let mut fitted = dials.slots().iter().filter(|s| s.instrument == "altimeter");
    let slot = fitted.next().unwrap();
    assert!(fitted.next().is_none());
    slot
}

/// Angles of the hands from twelve o'clock, radians, lowest hand first.
fn hands(slot: &SlotDial, altitude_m: f64) -> Vec<f32> {
    let shown = GaugeIndications {
        altitude_m: Some(altitude_m),
        altimeter_setting_hpa: Some(1_013.25),
        ..GaugeIndications::default()
    };
    let pose = slot.dial.pose(&values(&slot.dial, &shown));
    assert!(!pose.flag);
    pose.pointers
        .iter()
        .filter(|p| p.live)
        .map(|p| p.angle_rad)
        .collect()
}

#[test]
fn the_other_aircraft_keep_their_recorded_hands_to_the_last_bit() {
    for panel in &OTHERS {
        let dials = printed(panel);
        let high = if panel.pack == "ga-analog-six-pack" {
            SIX_PACK
        } else {
            HIGH
        };
        for (metres, recorded) in COMMON.into_iter().chain(high) {
            let shown = hands(altimeter(&dials), metres);
            assert_eq!(
                shown.iter().map(|a| a.to_bits()).collect::<Vec<_>>(),
                recorded.map(f32::to_bits),
                "{} at {metres} m: {shown:?}, recorded {recorded:?}",
                panel.aircraft
            );
        }
    }
}

/// Whether the scale is inked `deg` clockwise from twelve, on the ring of ticks.
fn inked(face: &FaceBake, slot: &SlotDial, deg: f32) -> bool {
    let (sin, cos) = deg.to_radians().sin_cos();
    lit(face, &slot.dial, 0.9 * sin, -0.9 * cos)
}

#[test]
fn the_a6m2_has_one_hand_that_turns_once_in_five_kilometres_of_its_printed_scale() {
    let dials = printed(&ZERO);
    let slot = altimeter(&dials);
    let ring = &slot.dial.rings[0];
    let figures: Vec<_> = ring
        .numerals
        .iter()
        .map(|(v, t)| (*v, t.as_str()))
        .collect();
    assert_eq!(
        figures,
        [
            (0., "0"),
            (1000., "1"),
            (2000., "2"),
            (3000., "3"),
            (4000., "4")
        ]
    );
    let face = bake_face(&slot.dial, 768, &FaceTable::DEFAULT).unwrap();
    for (km, printed_deg) in [(0., 180.), (1., 252.), (2.5, 0.), (5., 180.), (7.5, 0.)] {
        let shown = hands(slot, km * 1000.);
        assert_eq!(shown.len(), 1, "one hand");
        let deg = wrapped_deg(shown[0]);
        let error = (deg - printed_deg + 180.).rem_euclid(360.) - 180.;
        assert!(
            error.abs() < 0.01,
            "{km} km: {deg}, printed at {printed_deg}"
        );
        assert!(inked(&face, slot, deg), "no tick under the hand at {km} km");
        assert!(!inked(&face, slot, deg + 3.6), "ticks are 100 m apart");
    }
    let build = slot.dial.physical_build().unwrap();
    assert!(build.windows.iter().flatten().next().is_none());
}
