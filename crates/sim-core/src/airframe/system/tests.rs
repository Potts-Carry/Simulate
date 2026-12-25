//! Tests of the pilot's engine and propeller switches.

use super::SystemControls;

#[test]
fn feather_keys_reach_the_outermost_propeller_on_each_side() {
    let feathered = |starboard, engines| {
        let mut controls = SystemControls::running_defaults();
        controls.toggle_outer_feather(starboard, engines);
        let ([a, b], [c, d]) = (controls.prop_feather, controls.prop_feather_extra);
        [a, b, c, d].iter().position(|&on| on)
    };
    for engines in 1..=4 {
        assert_eq!(feathered(false, engines), Some(0));
    }
    assert_eq!(feathered(true, 2), Some(1));
    assert_eq!(feathered(true, 3), Some(2));
    assert_eq!(feathered(true, 4), Some(3));
}
