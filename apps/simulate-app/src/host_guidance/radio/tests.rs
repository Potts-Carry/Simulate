use super::*;
use sim_geo::Geodetic;

fn at(lat: f64, lon: f64, msl: f64) -> Listener {
    Listener::new(Geodetic::from_degrees(lat, lon, msl), 0.)
}

#[test]
fn independent_radios_hold_frequency_and_obs_through_signal_loss() {
    let mut stack = Stack::default();
    let eno = at(39.278, -75.516, 570.);
    let [one, two] = stack.indications(eno, None);
    assert_eq!(two.ident, *b"ENO\0");
    assert_eq!(two.sense, Sense::To);
    assert_eq!(two.tuning, Tuning::Vhf(111400));
    stack.command(Command::Select);
    stack.command(Command::Course(180));
    let [other, reverse] = stack.indications(eno, None);
    assert_eq!(reverse.sense, Sense::From);
    assert_eq!(one.tuning, other.tuning);
    assert!(!other.selected && reverse.selected);
    let [_, lost] = stack.indications(at(0., 0., 400.), None);
    assert_eq!(lost.course_rad, reverse.course_rad);
    assert_eq!(lost.tuning, two.tuning);
    assert_eq!(lost.ident, [0; 4]);
    assert_eq!((lost.right, lost.up), (None, None));
    stack.command(Command::Direct);
    assert_eq!(
        stack.indications(eno, None).last().map(|s| s.sense),
        Some(Sense::To)
    );
}

#[test]
fn to_from_ambiguity_and_reciprocal_sensing() -> Result<(), &'static str> {
    let mut channel = Channel::new(false);
    let mut head = Receiver::default();
    for (radial, expected, deflection) in [
        (355., Sense::From, 0.5),
        (185., Sense::To, 0.5),
        (5., Sense::From, -0.5),
        (175., Sense::To, -0.5),
        (90., Sense::Off, -9.),
    ] {
        channel.detect(
            &mut head,
            Reception {
                khz: 113000,
                ident: *b"TEST",
                field: Field::Vor { radial_deg: radial },
            },
        );
        assert_eq!(head.sense, expected);
        assert!((head.right.ok_or("CDI")? - deflection).abs() < 1e-4);
    }
    channel.command(Command::Course(-1));
    assert_eq!(channel.course, 359);
    channel.command(Command::Course(10));
    assert_eq!(channel.course, 9);
    Ok(())
}

#[test]
fn newark_glide_and_localizer_are_independent_of_obs() -> Result<(), &'static str> {
    let mut channel = Channel::new(true);
    let approach = at(40.770, -74.115, 455.);
    channel.command(Command::Tune(-28));
    channel.command(Command::Direct);
    let first = channel.read(approach, None, true);
    assert_eq!(first.ident, *b"ILSQ");
    assert_eq!(first.sense, Sense::Localizer);
    assert!(first.up.ok_or("slope")? > 0.);
    assert_eq!(channel.course, 219);
    channel.command(Command::Course(-180));
    let back = channel.read(approach, None, true);
    assert_eq!(first.right, back.right);
    assert_eq!(first.up, back.up);
    let above = channel.read(at(40.770, -74.115, 1050.), None, true);
    assert!(above.right.is_some() && above.up.is_none());
    Ok(())
}

#[test]
fn tuning_wraps_and_trainer_never_appears_as_a_station() {
    let mut channel = Channel::new(true);
    channel.command(Command::Tune(-43));
    assert_eq!(channel.tuning, Tuning::Vhf(117950));
    channel.command(Command::Tune(1));
    assert_eq!(channel.tuning, Tuning::Vhf(108000));
    channel.command(Command::Training);
    let observed = channel.read(at(0., 0., 400.), None, true);
    assert_eq!(observed.tuning, Tuning::Runway);
    assert!(observed.right.is_none());
}

#[test]
fn failed_seek_keeps_tuning_lock_and_pilots_course() {
    let mut channel = Channel::new(true);
    let listener = at(40.770, -74.115, 455.);
    channel.command(Command::Tune(-28));
    channel.command(Command::Course(146));
    let expected = channel.read(listener, None, true);
    assert_eq!(channel.locked, Some(*b"ILSQ"));
    channel.command(Command::Vor);
    let _ = channel.read(at(0., 0., 500.), None, true);
    assert_eq!(channel.locked, Some(*b"ILSQ"));
    assert_eq!(channel.read(listener, None, true), expected);
}
