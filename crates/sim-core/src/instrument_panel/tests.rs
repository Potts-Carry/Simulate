use super::{InstrumentNeedles, NEEDLE_HANDS_PER_SLOT, NEEDLE_SLOTS};

#[test]
fn every_channel_holds_its_angle_and_visibility() {
    let mut needles = InstrumentNeedles::default();
    let last = InstrumentNeedles::channel(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1).unwrap();
    needles.set(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, 1.25);
    needles.set_visible(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, false);
    assert!((needles.angle_rad(last) - 1.25).abs() < 1e-6);
    assert!(!needles.visible(last));
    assert!(needles.visible(0));
    needles.set_visible(NEEDLE_SLOTS - 1, NEEDLE_HANDS_PER_SLOT - 1, true);
    assert!(needles.visible(last));
    assert_eq!(InstrumentNeedles::channel(NEEDLE_SLOTS, 0), None);
    needles.set(0, 0, f64::NAN);
    assert_eq!(needles.angle_rad(0), 0.0);
}
