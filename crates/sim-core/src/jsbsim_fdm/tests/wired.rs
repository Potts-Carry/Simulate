use super::*;

const FLAP_COMMAND: &str = "fcs/flap-cmd-norm";
const FLAP_POSITION: &str = "fcs/flap-pos-norm";
const PROPELLER_RPM: &str = "propulsion/engine[0]/propeller-rpm";
const MIXTURE: &str = "fcs/mixture-cmd-norm";
const AIRSPEED: &str = "velocities/vc-kts";
const STEERING: &str = "fcs/steer-cmd-norm";
const CENTRE_BRAKE: &str = "fcs/center-brake-cmd-norm";
const HEIGHT: &str = "position/h-sl-ft";
const HEIGHT_OVER_GROUND: &str = "position/h-agl-ft";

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
fn what_is_held_is_written_in_the_order_it_was_wired() {
    // Both properties state the height, so the one written last is the height flown from.
    let flown_from = |set: [&str; 2]| {
        let mut block = c172(0.0);
        block.wire(&names(&[HEIGHT]), &names(&set)).unwrap();
        let held = set.map(|name| Some(if name == HEIGHT { 6_000.0 } else { 1_000.0 }));
        block.hold_wired(&held).unwrap();
        run(&mut block, 1, cruise());
        block.wired()[0]
    };
    let over_the_sea_last = flown_from([HEIGHT_OVER_GROUND, HEIGHT]);
    let over_the_ground_last = flown_from([HEIGHT, HEIGHT_OVER_GROUND]);
    assert!(
        (over_the_sea_last - 6_000.0).abs() < 5.0,
        "{over_the_sea_last}"
    );
    assert!(
        (over_the_ground_last - 1_000.0).abs() < 5.0,
        "{over_the_ground_last}"
    );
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
    let mut block = c172(0.0);
    let before = block.snapshot();
    for (read, set) in [
        (names(&["systems/no-such-gauge"]), names(&[])),
        (names(&[]), names(&["systems/no-such-valve"])),
    ] {
        let missing = read.iter().chain(&set).next().unwrap().clone();
        let refused = block.wire(&read, &set).unwrap_err().to_string();
        assert!(refused.contains(&missing), "{refused}");
    }
    assert_eq!(block.snapshot(), before, "a refused wiring leaves no trace");
    assert!(block.wired().is_empty() && block.held_wired().is_empty());
    block.wire(&names(&[FLAP_POSITION]), &names(&[])).unwrap();
}

#[test]
fn one_property_cannot_be_set_twice_whatever_it_is_called() {
    // A path without an index names the first of its kind: both spellings are one place.
    for (first, second) in [
        (FLAP_COMMAND, FLAP_COMMAND),
        (FLAP_COMMAND, "fcs/flap-cmd-norm[0]"),
        ("propulsion/engine/propeller-rpm", PROPELLER_RPM),
    ] {
        let mut block = c172(0.0);
        let refused = block
            .wire(&names(&[]), &names(&[MIXTURE, first, second]))
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains(first) && refused.contains(second),
            "{refused}"
        );
        assert!(block.held_wired().is_empty(), "not wired");
    }
    // Read twice is harmless, and so is reading what is also set.
    let mut block = c172(0.0);
    block
        .wire(
            &names(&[FLAP_COMMAND, "fcs/flap-cmd-norm[0]"]),
            &names(&[FLAP_COMMAND]),
        )
        .unwrap();
    assert_eq!(block.wired(), [0.0, 0.0]);
}

#[test]
fn a_property_whose_writing_starts_an_action_cannot_be_held() {
    for action in [
        "simulation/reset",
        "simulation/reset[0]",
        "simulation/do_simple_trim",
        "simulation/do_linearization",
        "propulsion/set-running",
    ] {
        let mut block = c172(0.0);
        let before = block.snapshot();
        let refused = block
            .wire(&names(&[]), &names(&[FLAP_COMMAND, action]))
            .unwrap_err()
            .to_string();
        assert!(refused.contains(action), "{refused}");
        assert_eq!(block.snapshot(), before);
        // Telling one is no action.
        block.wire(&names(&[action]), &names(&[])).unwrap();
    }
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
fn a_block_is_wired_once() {
    let mut block = wired_c172();
    block.hold_wired(&[Some(1.0)]).unwrap();
    run(&mut block, 3, cruise());
    let before = block.snapshot();
    let refused = block
        .wire(&names(&[FLAP_POSITION]), &names(&[MIXTURE]))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("wired already"), "{refused}");
    assert_eq!(block.snapshot(), before);
    assert_eq!(block.held_wired(), [Some(1.0)]);
    assert_eq!(block.wired().len(), 2);
}

#[test]
fn a_snapshot_from_before_the_wiring_is_refused() {
    let mut block = c172(0.0);
    run(&mut block, 5, cruise());
    let unwired = block.snapshot();
    block
        .wire(&names(&[FLAP_POSITION]), &names(&[FLAP_COMMAND]))
        .unwrap();
    block.hold_wired(&[Some(1.0)]).unwrap();
    run(&mut block, 5, cruise());
    let now = block.snapshot();

    let refused = block.try_restore(&unwired).unwrap_err().to_string();
    assert!(refused.contains("before the block was wired"), "{refused}");
    assert_eq!(block.snapshot(), now, "the block is where it was");
    assert_eq!(block.wired().len(), 1, "one value for the one name read");
    assert_eq!(block.held_wired(), [Some(1.0)]);
    // The trait's restore has no way to tell: it leaves the block alone.
    Block::restore(&mut block, &unwired);
    assert_eq!(block.snapshot(), now);
    run(&mut block, 5, cruise());
}

#[test]
fn a_snapshot_from_another_wiring_is_refused_and_one_from_the_same_is_taken() {
    let wire = |set: &str| {
        let mut block = c172(0.0);
        block
            .wire(&names(&[FLAP_POSITION]), &names(&[set]))
            .unwrap();
        block
    };
    let [mut flap, mut twin, mut other] = [wire(FLAP_COMMAND), wire(FLAP_COMMAND), wire(MIXTURE)];
    flap.hold_wired(&[Some(1.0)]).unwrap();
    run(&mut flap, 30, cruise());
    let held = flap.snapshot();

    // One value held for one name in both: only the names tell them apart. Taken
    // unchecked, the flap's 1.0 would be written to the mixture.
    let before = other.snapshot();
    assert!(other.try_restore(&held).is_err());
    assert_eq!(other.snapshot(), before);
    assert_eq!(other.held_wired(), [None]);

    // A second block of the same aircraft with the same wiring takes it.
    twin.try_restore(&held).unwrap();
    assert_eq!(twin.held_wired(), [Some(1.0)]);
    run(&mut flap, 30, cruise());
    run(&mut twin, 30, cruise());
    assert_eq!(bits(&twin.output()), bits(&flap.output()));
    assert_eq!(twin.wired(), flap.wired());
}

#[test]
fn a_property_the_model_only_tells_fails_the_step_that_writes_it() {
    let [mut plain, mut block] = [c172(0.0), c172(0.0)];
    // Finding the name is all the wiring can do: the model says "not writable" only to
    // a write.
    block.wire(&names(&[]), &names(&[AIRSPEED])).unwrap();
    run(&mut plain, 10, cruise());
    run(&mut block, 5, cruise());
    let before = block.snapshot();

    block.hold_wired(&[Some(100.0)]).unwrap();
    let input = KinematicInput { controls: cruise() };
    for _ in 0..2 {
        let refused = block.step(&input).unwrap_err().to_string();
        assert!(refused.contains(AIRSPEED), "{refused}");
        assert_eq!(bits(&block.output()), bits(&before.output));
    }

    block.hold_wired(&[None]).unwrap();
    run(&mut block, 5, cruise());
    assert_eq!(
        bits(&block.output()),
        bits(&plain.output()),
        "the failed steps left no trace"
    );
}

#[test]
fn holding_is_a_write_before_the_step_and_nothing_more() {
    let wired = names(&[STEERING, FLAP_POSITION, CENTRE_BRAKE]);
    let mut block = c172(0.0);
    block.wire(&wired, &wired).unwrap();
    block
        .hold_wired(&[Some(0.25), Some(1.0), Some(0.5)])
        .unwrap();
    run(&mut block, 1, cruise());
    let [steering, flaps, brake] = [block.wired()[0], block.wired()[1], block.wired()[2]];
    // The model works the steering command out from the pedals in a channel of its own.
    assert_eq!(steering, 0.0, "the channel's output replaces what was held");
    // The flap position is where the model's actuator has got to: the model takes what
    // was held as that state and runs on from it, here towards the flaps-up command.
    assert!((0.99..1.0).contains(&flaps), "{flaps}");
    // Neither the model nor the block writes the centre brake command.
    assert_eq!(brake, 0.5);

    block.hold_wired(&[None, None, None]).unwrap();
    run(&mut block, 60, cruise());
    assert_eq!(block.wired()[0], 0.0);
    assert!(block.wired()[1] < flaps, "the actuator runs on by itself");
    assert_eq!(
        block.wired()[2],
        0.5,
        "let go, an input keeps its last value"
    );
}

// Inspect the ordinary writer before the final held writes could hide an overwrite.
#[test]
fn claimed_primary_commands_have_only_one_writer() {
    let mut model = c172(0.);
    let keys = names(&[
        "fcs/throttle-cmd-norm",
        MIXTURE,
        "fcs/left-brake-cmd-norm",
        "fcs/right-brake-cmd-norm",
    ]);
    model.wire(&keys, &keys).unwrap();
    let sentinels = [0.31, 0.42, 0.53, 0.64];
    model.hold_wired(&sentinels.map(Some)).unwrap();
    model
        .wiring
        .write_held(&mut model.fdm, &model.latest.wired)
        .unwrap();
    let ordinary = model
        .nodes
        .system
        .unclaimed(|node| model.wiring.is_held(&model.latest.wired, node));
    ordinary
        .write_step(
            &mut model.fdm,
            0.81,
            model.latest.system,
            false,
            model.period.as_seconds(),
        )
        .unwrap();
    model
        .wiring
        .read_into(&mut model.fdm, &mut model.latest.wired)
        .unwrap();
    assert_eq!(model.wired(), sentinels);
    model.hold_wired(&[None; 4]).unwrap();
    model.write_controls(cruise()).unwrap();
    model
        .wiring
        .read_into(&mut model.fdm, &mut model.latest.wired)
        .unwrap();
    assert!(
        model
            .wired()
            .iter()
            .zip(sentinels)
            .all(|(live, held)| *live != held)
    );
}
