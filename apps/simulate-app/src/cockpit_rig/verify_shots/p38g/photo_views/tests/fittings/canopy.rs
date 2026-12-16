//! Independent marks on the upper windscreen frame. Follow the same
//! metal in both latch poses, including the short elbow at each end.

use super::{centre, front, points, wings};
use sim_core::AirframeArticulation;

#[test]
fn both_curved_latch_handles_land_in_their_photographed_positions() {
    let mut parked = AirframeArticulation::default();
    let mut lowered = parked;
    super::super::super::wing_controls(&mut parked, false);
    super::super::super::front_controls(&mut lowered);
    for (name, end, swung, upright) in [
        ("Left", 0.824, [68., 269.], [[108., 42.], [107., 60.]]),
        ("Right", 0.831, [634., 231.], [[474., 4.], [467., 85.]]),
    ] {
        let path = format!("/Latch{name}/Handle");
        let a = points(&parked, &path);
        let b = points(&lowered, &path);
        assert_eq!(a.len(), b.len());
        let tips = a.iter().zip(&b).filter(|(p, _)| p.z > end);
        wings(centre(tips.clone().map(|(p, _)| *p)), upright, 5.);
        front(centre(tips.map(|(_, p)| *p)), swung, 5.);
    }
}

#[test]
fn the_triangle_clears_the_roll_and_appears_edge_on_in_the_front_view() {
    let mut state = AirframeArticulation::default();
    super::super::super::front_controls(&mut state);
    let ring = points(&state, "/CrownPull");
    let centreline = ring.iter().copied().filter(|p| p.x.abs() < 0.001);
    let grip = centre(centreline.clone().filter(|p| p.y < 0.23));
    let nose = centre(centreline.filter(|p| p.y > 0.23));
    front(grip, [402., 37.], 2.5);
    front(nose, [403., 16.], 2.5);
    // The projected sides in figure 23 of 01-75FB-1 are roughly
    // 45 mm apart in depth despite the shallow view in Z-4986.
    assert!((0.037..0.051).contains(&(nose.y - grip.y)));
    let pad = points(&state, "/BrowPad");
    assert!(pad.iter().all(|p| p.z < grip.z - 0.008));
}
