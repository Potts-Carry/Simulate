use sim_atmosphere::StandardAtmosphere;
use sim_core::{TICKS_PER_SECOND, TickSpan};
use sim_geo::{Geodetic, UtcTime};
use sim_rf::{RadarSurface, SurfaceKind, SurfacePatch};
use sim_scenery::SceneryError;

use super::*;

/// Land a few metres above the sea, as around Newark and Smyrna.
struct Lowland;

impl RadarSurface for Lowland {
    fn patch(&self, _: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        Ok(Some(SurfacePatch {
            height_m: 4.0,
            kind: SurfaceKind::Land,
        }))
    }
}

/// An aircraft heading north with its wings level in still air.
pub(super) fn at(lat: f64, lon: f64, msl: f64) -> Ether<'static> {
    Ether {
        listener: Listener {
            at: SimInstant::default(),
            position: Geodetic::from_degrees(lat, lon, msl),
            velocity_ecef_m_s: glam::DVec3::ZERO,
            geoid_m: 0.0,
            heading_rad: 0.0,
            pitch_rad: 0.0,
            roll_rad: 0.0,
            runway: None,
        },
        scene: RfScene {
            air: &StandardAtmosphere,
            surface: &Lowland,
            emitters: &[],
            utc: UtcTime::from_unix_seconds(1_780_000_000.0),
        },
        pressure_altitude_m: Some(msl),
    }
}

/// `ether` a while later, by which the aircraft has turned left through `turn_deg`.
pub(super) fn turned(mut ether: Ether<'static>, after_s: f64, turn_deg: f64) -> Ether<'static> {
    let wait = TickSpan::from_ticks((after_s * TICKS_PER_SECOND as f64) as u64);
    ether.listener.at = ether.listener.at.advanced(wait);
    ether.listener.heading_rad -= turn_deg.to_radians();
    ether
}

/// On final to Newark's runway 22L, which is in use.
fn final_22l(msl: f64) -> Ether<'static> {
    let mut ether = at(40.770, -74.115, msl);
    ether.listener.runway = Some(sim_navaids::RunwayInUse {
        threshold: Geodetic::from_degrees(40.704, -74.158, 0.0),
        true_course_rad: 205.8_f64.to_radians(),
    });
    ether
}

fn indications(stack: &mut Stack, ether: Ether<'_>) -> Panel {
    let mut panel = Panel::default();
    stack.read(&mut panel, ether, None).unwrap();
    panel
}

fn heard(channel: &mut Channel, ether: Ether<'_>) -> Receiver {
    channel.read(ether, None, true).unwrap()
}

#[test]
fn independent_radios_hold_frequency_and_obs_through_signal_loss() {
    let mut stack = Stack::default();
    let eno = at(39.278, -75.516, 570.);
    let [one, two] = indications(&mut stack, eno).receivers;
    assert_eq!(two.ident, *b"ENO\0");
    assert_eq!(two.sense, Sense::To);
    assert_eq!(two.tuning, Tuning::Vhf(111400));
    stack.command(Command::Select);
    stack.command(Command::Course(180));
    let [other, reverse] = indications(&mut stack, eno).receivers;
    assert_eq!(reverse.sense, Sense::From);
    assert_eq!(one.tuning, other.tuning);
    assert!(!other.selected && reverse.selected);
    let [_, lost] = indications(&mut stack, at(0., 0., 400.)).receivers;
    assert_eq!(lost.course_rad, reverse.course_rad);
    assert_eq!(lost.tuning, two.tuning);
    assert_eq!(lost.ident, [0; 4]);
    assert_eq!((lost.right, lost.up), (None, None));
    stack.command(Command::Direct);
    let [_, direct] = indications(&mut stack, eno).receivers;
    assert_eq!(direct.sense, Sense::To);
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
    let approach = final_22l(455.);
    channel.command(Command::Tune(-28));
    channel.command(Command::Direct);
    let first = heard(&mut channel, approach);
    assert_eq!(first.ident, *b"ILSQ");
    assert_eq!(first.sense, Sense::Localizer);
    assert!(first.up.ok_or("slope")? > 0.);
    assert_eq!(channel.course, 219);
    channel.command(Command::Course(-180));
    let back = heard(&mut channel, approach);
    assert_eq!(first.right, back.right);
    assert_eq!(first.up, back.up);
    // At twice the glide angle its carrier is gone.
    let above = heard(&mut channel, final_22l(970.));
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
    let observed = heard(&mut channel, at(0., 0., 400.));
    assert_eq!(observed.tuning, Tuning::Runway);
    assert!(observed.right.is_none());
}

/// The runway's course number changes where meridians meet, by 180 degrees across a pole.
#[test]
fn the_training_course_follows_the_runway_until_the_pilot_turns_it() {
    let mut channel = Channel::new(false);
    let place = at(0., 0., 400.);
    let course_deg = |channel: &mut Channel, runway_deg: f32| {
        let head = Receiver {
            tuning: Tuning::Runway,
            course_rad: runway_deg.to_radians(),
            ..Receiver::default()
        };
        let read = channel.read(place, Some(head), true).unwrap();
        read.course_rad.to_degrees().round()
    };
    channel.command(Command::Training);
    assert_eq!(course_deg(&mut channel, 179.), 179.);
    assert_eq!(course_deg(&mut channel, 359.), 359.);
    // A search that finds nothing here changes nothing.
    channel.command(Command::Vor);
    assert_eq!(course_deg(&mut channel, 1.), 1.);
    assert_eq!(course_deg(&mut channel, 359.), 359.);
    channel.command(Command::Course(5));
    assert_eq!(course_deg(&mut channel, 359.), 4.);
    assert_eq!(course_deg(&mut channel, 90.), 4.);
    channel.command(Command::Direct);
    assert_eq!(course_deg(&mut channel, 90.), 90.);
}

#[test]
fn failed_seek_keeps_tuning_and_pilots_course() {
    let mut channel = Channel::new(true);
    let approach = final_22l(455.);
    channel.command(Command::Tune(-28));
    channel.command(Command::Course(146));
    let expected = heard(&mut channel, approach);
    channel.command(Command::Vor);
    let nowhere = heard(&mut channel, at(0., 0., 500.));
    assert_eq!(nowhere.ident, [0; 4]);
    assert_eq!(heard(&mut channel, approach), expected);
}

#[test]
fn the_distance_follows_nav1_and_no_other_set() {
    let mut stack = Stack::default();
    let eno = at(39.278, -75.516, 570.);
    stack.command(Command::Vor);
    let near = indications(&mut stack, eno).dme.unwrap();
    assert!((4_000.0..8_000.0).contains(&near.slant_m), "{near:?}");
    stack.command(Command::Select);
    stack.command(Command::Tune(3));
    assert_eq!(indications(&mut stack, eno).dme, Some(near));
    for _ in 0..3 {
        stack.command(Command::Select);
    }
    stack.command(Command::Tune(3));
    assert_ne!(indications(&mut stack, eno).dme, Some(near));
}

#[test]
fn the_direction_finder_has_its_own_tuning_and_points_to_a_beacon() {
    let mut stack = Stack::default();
    let ether = at(39.278, -75.516, 570.);
    let found = indications(&mut stack, ether).adf;
    assert!(found.bearing_rad.is_some() && found.ident != [0; 4]);
    stack.command(Command::Select);
    stack.command(Command::Select);
    stack.command(Command::Tune(20));
    stack.command(Command::Tune(-1));
    let tuned = indications(&mut stack, ether);
    assert_eq!(tuned.adf.khz, found.khz + 9);
    assert!(tuned.adf.selected && !tuned.receivers.iter().any(|set| set.selected));
    stack.command(Command::Vor);
    assert_eq!(indications(&mut stack, ether).adf.khz, found.khz);
    let mut finder = Finder {
        khz: 200,
        seek: false,
        pointer: None,
    };
    finder.command(Command::Tune(-1));
    assert_eq!(finder.khz, 1_799);
}

#[test]
fn the_bearing_pointer_takes_time_to_swing() {
    let mut stack = Stack::default();
    let start = at(39.278, -75.516, 570.);
    let mut pointer = |ether| {
        let bearing = indications(&mut stack, ether).adf.bearing_rad.unwrap();
        f64::from(bearing).to_degrees()
    };
    let first = pointer(start);
    let swung = |now: f64| (now - first + 180.0).rem_euclid(360.0) - 180.0;
    let at_once = swung(pointer(turned(start, 0.01, 60.0)));
    assert!((0.0..3.0).contains(&at_once), "{at_once:.1} deg at once");
    let part = swung(pointer(turned(start, 0.4, 60.0)));
    assert!((20.0..50.0).contains(&part), "{part:.1} deg after 0.4 s");
    let settled = swung(pointer(turned(start, 6.0, 60.0)));
    assert!((settled - 60.0).abs() < 6.0, "{settled:.1} deg after 6 s");
}

/// What the glass HSI of a flight at `[latitude, longitude, height]` is told to show.
fn glass([lat, lon, height_m]: [f64; 3], host: &mut StandInPilotageHost) -> ReceiverNavGuidance {
    let mut flight = crate::flight::Flight::new().unwrap();
    flight.spawn_airborne_at(lat, lon, height_m, 205.8).unwrap();
    let in_use = final_22l(height_m).listener.runway;
    let state = flight.display_vehicle_state();
    host.observe_flight(&flight);
    let mut panel = Panel::default();
    flight
        .hear(&state, in_use, |ether| {
            host.sample_radios(&mut panel, ether, None)
        })
        .unwrap();
    let sim_indicate::HostNavGuidance::Receiver(shown) = host.publish(&flight, None, 0.0).nav
    else {
        panic!("the HSI follows NAV1");
    };
    assert_eq!(shown.receiver, panel.receivers[0]);
    shown
}

#[test]
fn the_glass_hsi_shows_what_nav1_hears_and_no_more() {
    let near = glass([40.770, -74.115, 455.0], &mut StandInPilotageHost::new());
    assert_eq!(near.receiver.ident, *b"ILSQ");
    assert!(near.receiver.right.is_some() && near.distance.is_some());
    let far = glass([39.0, -60.0, 900.0], &mut StandInPilotageHost::new());
    assert_eq!((far.receiver.right, far.receiver.up), (None, None));
    assert_eq!(far.distance, None);
}

#[test]
fn before_the_radios_listen_the_glass_hsi_shows_no_course() {
    let flight = crate::flight::Flight::new().unwrap();
    let nav = StandInPilotageHost::new().publish(&flight, None, 0.0).nav;
    assert_eq!(nav, sim_indicate::HostNavGuidance::None);
}
