use super::*;

const FLAP_COMMAND: &str = "fcs/flap-cmd-norm";
const FLAP_POSITION: &str = "fcs/flap-pos-norm";
const PROPELLER_RPM: &str = "propulsion/engine[0]/propeller-rpm";

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

/// The C172 that reads its flap position and propeller speed and can hold its flap command.
fn wired_c172() -> JsbsimFdmBlock {
    let mut block = c172(0.0);
    block
        .wire(
            &names(&[FLAP_POSITION, PROPELLER_RPM]),
            &names(&[FLAP_COMMAND]),
        )
        .unwrap();
    block
}

fn flap_position(block: &JsbsimFdmBlock) -> f64 {
    block.wired()[0]
}

#[test]
fn a_block_that_holds_nothing_flies_the_same_bits_as_one_that_is_not_wired() {
    let [mut plain, mut wired] = [c172(0.0), wired_c172()];
    assert!(plain.wired().is_empty());
    assert_eq!(wired.held_wired(), [None]);
    assert_eq!(wired.wired().len(), 2, "read at once, before any step");
    for step in 0..240_u32 {
        run(&mut plain, 1, cruise());
        run(&mut wired, 1, cruise());
        assert_eq!(bits(&wired.output()), bits(&plain.output()), "step {step}");
    }
    assert_eq!(flap_position(&wired), 0.0);
    assert!(wired.wired()[1] > 500.0, "{:?}", wired.wired());
}

#[test]
fn a_property_is_held_until_it_is_let_go() {
    let mut block = wired_c172();
    // The block itself commands the flaps up at every step; what is held is written
    // after that.
    block.hold_wired(&[Some(1.0)]).unwrap();
    run(&mut block, 240, cruise());
    let out = flap_position(&block);
    assert!(
        (0.3..0.4).contains(&out),
        "two of six seconds of travel: {out}"
    );

    block.hold_wired(&[None]).unwrap();
    run(&mut block, 1, cruise());
    assert!(flap_position(&block) < out, "the block's own command again");
    run(&mut block, 360, cruise());
    assert_eq!(flap_position(&block), 0.0);
}

#[test]
fn a_snapshot_keeps_what_is_held_and_what_was_read() {
    let mut block = wired_c172();
    block.hold_wired(&[Some(1.0)]).unwrap();
    run(&mut block, 60, cruise());
    let held = block.snapshot();
    let read_then = block.wired().to_vec();
    run(&mut block, 120, cruise());
    let on = (bits(&block.output()), block.wired().to_vec());

    // Let go and flown on, then taken back to where the flaps were held.
    block.hold_wired(&[None]).unwrap();
    run(&mut block, 30, cruise());
    block.try_restore(&held).unwrap();
    assert_eq!(block.held_wired(), [Some(1.0)]);
    assert_eq!(block.wired(), read_then);
    assert_eq!(block.snapshot(), held);
    run(&mut block, 120, cruise());
    assert_eq!((bits(&block.output()), block.wired().to_vec()), on);
}

#[test]
fn a_name_the_aircraft_does_not_have_is_refused_by_name() {
    let mut block = wired_c172();
    let before = block.snapshot();
    for (read, set) in [
        (names(&["systems/no-such-gauge"]), names(&[])),
        (names(&[]), names(&["systems/no-such-valve"])),
    ] {
        let missing = read.iter().chain(&set).next().unwrap().clone();
        let refused = block.wire(&read, &set).unwrap_err().to_string();
        assert!(refused.contains(&missing), "{refused}");
    }
    let twice = block
        .wire(&names(&[]), &names(&[FLAP_COMMAND, FLAP_COMMAND]))
        .unwrap_err()
        .to_string();
    assert!(twice.contains(FLAP_COMMAND), "{twice}");
    assert_eq!(block.snapshot(), before, "the wiring it had stays");
    assert_eq!(block.wired().len(), 2);
}

#[test]
fn a_value_that_is_not_finite_or_a_wrong_count_is_refused() {
    let mut block = wired_c172();
    block.hold_wired(&[Some(0.5)]).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refused = block.hold_wired(&[Some(bad)]).unwrap_err().to_string();
        assert!(refused.contains(FLAP_COMMAND), "{refused}");
    }
    assert!(block.hold_wired(&[]).is_err());
    assert!(block.hold_wired(&[None, None]).is_err());
    assert_eq!(block.held_wired(), [Some(0.5)], "what was held stays");
}

#[test]
fn wiring_anew_lets_go_of_everything() {
    let mut block = wired_c172();
    block.hold_wired(&[Some(1.0)]).unwrap();
    block
        .wire(&names(&[FLAP_POSITION]), &names(&[FLAP_COMMAND]))
        .unwrap();
    assert_eq!(block.held_wired(), [None]);
    assert_eq!(block.wired().len(), 1);
}
