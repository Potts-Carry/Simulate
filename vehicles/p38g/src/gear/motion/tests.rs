use super::{Leg, P38GearPose};

#[test]
fn axle_and_scissor_pins_stay_seated_during_the_cycle() {
    for leg in [Leg::nose(), Leg::main(-1.0), Leg::main(1.0)] {
        for extension in [0.0, 0.08, 0.16, 0.36, 0.68, 0.93, 1.0] {
            let pose = P38GearPose {
                extension,
                compression_m: [0.115, 0.237, 0.196],
                phase_rad: [-0.3, 1.3, 0.02],
                steer_rad: 0.39,
            };
            let delta = |part: &str| pose.delta(&format!("/P38g/Gear/{part}")).unwrap();
            let member = |end: &str| delta(&format!("{}{end}", leg.name));
            let axle = (leg.axle - leg.pivot).as_dvec3();
            let centre = axle + delta(leg.wheel).transform_point3(glam::DVec3::ZERO);
            assert!(centre.distance(member("Truck").transform_point3(axle)) < 1e-6);
            let [a, k, b] = leg.pins();
            for (pin, first, second) in [
                (leg.shoe(), "Piston", "Truck"),
                (a, "Strut", "UpperLink"),
                (k, "UpperLink", "LowerLink"),
                (b, "Piston", "LowerLink"),
                (leg.drag()[1], "Strut", "DragRod"),
            ] {
                let p = member(first).transform_point3(pin.as_dvec3());
                let q = member(second).transform_point3(pin.as_dvec3());
                assert!(
                    p.distance(q) < 1e-6,
                    "{} {extension} {first} {second}",
                    leg.name
                );
            }
        }
    }
}
