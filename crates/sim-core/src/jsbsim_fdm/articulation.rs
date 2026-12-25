mod channels;
mod cockpit;
mod nodes;

pub(super) use nodes::ArticulationNodes;

const METRES_PER_FOOT: f64 = 0.3048;
const KILOGRAMS_PER_POUND: f64 = 0.453_592_37;
const NEWTONS_PER_POUND_FORCE: f64 = 4.448_221_615_260_5;
const DEFAULT_MAX_FLAP_DEG: f64 = 30.0;
const NOSE_WHEEL_RADIUS_FT: f64 = 0.58;
const MAIN_WHEEL_RADIUS_FT: f64 = 0.68;

fn piston_mount_vibration(engine_rpm: f64, crank_phase: f64, active: bool) -> [f64; 3] {
    if !active || engine_rpm.abs() < 15.0 {
        return [0.0; 3];
    }
    let abs_rpm = engine_rpm.abs();
    // 4-cylinder 4-stroke flat-four fires twice per crank revolution; rough below 650 RPM.
    let cranking_gain = 1.0 - smoothstep(280.0, 950.0, abs_rpm);
    let amp_roll = 0.001_0 + 0.014 * cranking_gain;
    let firing = (2.0 * crank_phase).sin();
    let secondary = (4.0 * crank_phase + 0.7).cos() * 0.35;
    [
        amp_roll * (firing + secondary),
        amp_roll * 0.25 * (2.0 * crank_phase + 1.2).cos(),
        0.0,
    ]
}

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-9)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
