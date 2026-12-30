//! The dimmers of the lights: the end of one knob and the skirt about it.

use super::*;

/// That of the lights in the avionics, and that of the lights in the instruments.
pub(super) const NAMES: [&str; 2] = ["elec.lighting.radio", "elec.lighting.panel"];
const PARTS: [&str; 2] = [
    "/C172/Cabin/InstrumentPanel/Surround/RadioDimmer",
    "/C172/Cabin/InstrumentPanel/Surround/PanelDimmer",
];
/// Per cent of the turn that one notch of the wheel and one pixel of a drag make.
const NOTCH: f64 = 5.0;
const PIXEL: f64 = 0.625;

/// How far up each dimmer is, in per cent.
fn up(flight: &Flight) -> [f64; 2] {
    let stands = NAMES.map(|name| {
        let id = flight.control_called(name).unwrap();
        match flight.standing(id).unwrap().at {
            Place::At(percent) => percent,
            other => panic!("{name} stands at {other:?}"),
        }
    });
    let switches = flight.system_controls().unwrap().auxiliary;
    let of_the_plant = [switches.radio_light_percent, switches.panel_light_percent];
    assert_eq!(of_the_plant, stands);
    stands
}

/// Tells the hand of `event`, and how far up each dimmer is after the aircraft's next steps.
fn after(flight: &mut Flight, hand: &mut PointerSession, event: PointerEvent) -> [f64; 2] {
    hands_on(flight, hand, event);
    wait(flight, 0.1);
    up(flight)
}

/// How each dimmer is drawn now, against how the model has it.
fn drawn(flight: &Flight) -> [DMat4; 2] {
    let (scene, poses) = (flight.cockpit_3d_scene().unwrap(), poses(flight));
    PARTS.map(|part| {
        let prim = scene.prim_index(part).unwrap();
        poses.prim_transform(prim).unwrap()
    })
}

/// Every corner of a part of `model` as it stands at rest, in the frame of the aircraft.
fn corners(model: &UsdAircraftAsset, path: &str) -> Vec<DVec3> {
    let part = model.parts().iter().find(|part| part.prim_path == path);
    let part = part.unwrap();
    let place = |at: [f32; 3]| {
        part.rest_to_aircraft
            .transform_point3(Vec3::from(at).as_dvec3())
    };
    let vertices = part.vertices.iter();
    vertices.map(|vertex| place(vertex.position)).collect()
}

/// The lines of sight of a pilot who looks at the panel, through the uppermost and the lowest
/// place at which the round of a dimmer is seen, a tenth inside of its rim.
fn on_the_round(flight: &Flight, model: &UsdAircraftAsset, place: usize) -> [Ray; 2] {
    let mut look = LookOffset::default();
    look.nudge(0.0, -20_f64.to_radians());
    let camera = flight.cockpit_camera(&look).unwrap();
    let corners = corners(model, PARTS[place]);
    let pixel = |at: DVec3| sim_cockpit_3d::screen_from_point(&camera, at, WINDOW).unwrap();
    let [low, high] = extent(corners.iter().copied());
    let middle = pixel((low + high) / 2.0);
    let scene = flight.cockpit_3d_scene().unwrap();
    let (cockpit, positions) = flight.cockpit_3d_state().unwrap();
    let (wanted, poses) = (cockpit.find(NAMES[place]), poses(flight));
    let seen = corners.iter().filter_map(|&corner| {
        let rim = pixel(corner);
        let at = [0, 1].map(|axis| middle[axis] + 0.9 * (rim[axis] - middle[axis]));
        let ray = flight.cockpit_ray(&look, at, WINDOW)?;
        let hit = scene.pick(ray, &positions, &poses)?;
        (Some(hit.control) == wanted).then_some((at[1], ray))
    });
    let mut seen: Vec<_> = seen.collect();
    seen.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    [seen[0].1, seen[seen.len() - 1].1]
}

/// The least and the greatest of `points` each way.
fn extent(points: impl Iterator<Item = DVec3>) -> [DVec3; 2] {
    points.fold([DVec3::INFINITY, DVec3::NEG_INFINITY], |[low, high], at| {
        [low.min(at), high.max(at)]
    })
}

#[test]
fn a_hand_and_the_wheel_turn_each_dimmer_of_either_172s_with_avionics_or_without() {
    let models = [BuiltinAirframe::N642sp, BuiltinAirframe::N172sp]
        .map(|tail| UsdAircraftAsset::builtin(tail).unwrap());
    let installed = TAILS.into_iter().zip(&models);
    for ((tail, model), equipped) in installed.flat_map(|t| [(t, false), (t, true)]) {
        let mut flight = flying(tail, equipped);
        let mut hand = PointerSession::default();
        let hand = &mut hand;
        assert_eq!(up(&flight), [0.0; 2], "{tail}: a flight begins dark");
        let rays = [0, 1].map(|place| on_the_round(&flight, model, place).map(|ray| (place, ray)));
        for (place, ray) in rays.into_iter().flatten() {
            let only = |percent| {
                let mut both = [0.0; 2];
                both[place] = percent;
                both
            };
            let wheel = |steps| PointerEvent::Wheel { ray, steps };
            assert_eq!(after(&mut flight, hand, wheel(4)), only(4.0 * NOTCH));
            assert_eq!(after(&mut flight, hand, wheel(-1)), only(3.0 * NOTCH));

            // A slow hand, whose every pixel the aircraft answers before the next.
            let drag = |right, down| PointerEvent::Drag {
                hand: 0,
                delta_px: [right, down],
            };
            hands_on(&mut flight, hand, PointerEvent::Press { hand: 0, ray });
            for pixels in 1..=8 {
                let turned = only(3.0 * NOTCH + f64::from(pixels) * PIXEL);
                assert_eq!(after(&mut flight, hand, drag(0.0, -1.0)), turned);
            }
            assert_eq!(after(&mut flight, hand, drag(500.0, 0.0)), only(100.0));
            assert_eq!(after(&mut flight, hand, drag(-900.0, 0.0)), only(0.0));
            hands_on(&mut flight, hand, PointerEvent::Release { hand: 0 });
            wait(&mut flight, 0.1);
        }
        assert_eq!(drawn(&flight), [DMat4::IDENTITY; 2], "as the model has it");
    }
}

/// Clockwise gives more light: 172SPHUS05 section 7, interior lighting.
#[test]
fn a_dimmer_turns_clockwise_for_the_crew_about_its_own_axle() {
    let mut flight = flying("n642sp", false);
    let model = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp).unwrap();
    for (place, path) in PARTS.into_iter().enumerate() {
        let corners = corners(&model, path);
        let [low, high] = extent(corners.iter().copied());
        let id = flight.control_called(NAMES[place]).unwrap();
        // Where the top of the knob has gone after thirds of its three quarters of a turn.
        for (percent, top) in [
            (100.0 / 3.0, DVec3::X),
            (200.0 / 3.0, DVec3::NEG_Z),
            (100.0, DVec3::NEG_X),
        ] {
            assert!(flight.work(sim_core::CrewAction::WorkControl {
                panel_id: id.panel,
                control_id: id.control,
                work: sim_core::ControlWork::To(percent),
            }));
            wait(&mut flight, 0.1);
            let turned = drawn(&flight)[place];
            let went = turned.transform_vector3(DVec3::Z);
            assert!(went.dot(top) > 0.95, "{path} at {percent}: {went}");
            // It leans with the panel, and stays where it is as it turns.
            let now = extent(corners.iter().map(|at| turned.transform_point3(*at)));
            for (now, rest) in now.into_iter().zip([low, high]) {
                assert!(now.abs_diff_eq(rest, 3e-4), "{path}: {now} {rest}");
            }
        }
        assert_eq!(up(&flight)[place], 100.0);
    }
}

#[test]
fn a_flight_taken_back_has_the_dimmers_as_they_were() {
    let mut flight = flying("n642sp", true);
    wait(&mut flight, 3.0);
    let ray = sight(&flight, NAMES[1], Upper);
    let mut hand = PointerSession::default();
    let wheel = PointerEvent::Wheel { ray, steps: 2 };
    assert_eq!(after(&mut flight, &mut hand, wheel), [0.0, 2.0 * NOTCH]);
    wait(&mut flight, 1.0);
    let back_s = flight.rewind_by_seconds(2.0).unwrap();
    assert!(back_s > 1.2, "{back_s}");
    assert_eq!(up(&flight), [0.0; 2]);
}
