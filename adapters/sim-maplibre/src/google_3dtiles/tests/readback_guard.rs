//! Boundary-guard assertions confirming Google 3D Tiles fail closed on OTW readback and probes
//! while leaving the isolated optical sensor slot unaffected.

use crate::{MapAdapterError, TruthSceneMap};

pub(super) fn assert_otw_guarded_and_sensor_isolated(truth: &mut TruthSceneMap) {
    assert!(matches!(
        truth.read_slot_rgba(truth.otw_slot()),
        Err(MapAdapterError::DisplayOnlyReadbackForbidden { .. })
    ));
    assert!(matches!(
        truth.take_otw_probe_results(),
        Err(MapAdapterError::DisplayOnlyReadbackForbidden { .. })
    ));
    let otw_green = count_green_pixels(&truth.read_slot_rgba_for_test(truth.otw_slot()).unwrap());
    let sen_green = count_green_pixels(&truth.read_slot_rgba(truth.sensor_slot()).unwrap());
    assert!(
        otw_green > 100,
        "expected OTW slot green 3D tile, got {otw_green}"
    );
    assert_eq!(
        sen_green, 0,
        "sensor slot must stay isolated from Google 3D Tiles"
    );
}

fn count_green_pixels(buf: &[u8]) -> usize {
    buf.as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[1] > px[0].saturating_add(30) && px[1] > px[2].saturating_add(30))
        .count()
}
