// Where a storm's discharges sit, how their light leaves the cloud, and the channel to the ground.

fn flash_hash(n: f32) -> f32 {
    return fract(sin(n * 12.9898) * 43758.547);
}

// Each flash starts at a new place in the charged lower half of the updraft.
fn discharge(cell: Cell, seed: f32) -> vec3<f32> {
    let angle = 6.2832 * flash_hash(seed + 1.3);
    let reach = 0.62 * cell.radii.x * sqrt(flash_hash(seed + 3.1));
    let height = mix(cell.position.z, cell.position.w, mix(0.14, 0.58, flash_hash(seed + 7.7)));
    return vec3<f32>(cell.position.xy + reach * vec2<f32>(cos(angle), sin(angle)), height);
}

fn flash_seed(index: u32) -> f32 {
    return u_atmo.eye.y + 17.0 * f32(index);
}

// Droplets scatter the light many times on its way out. The cloud glows brightly around the
// channel, and the glow dies away before it reaches the far side of the storm.
fn flash_glow(p: vec3<f32>, height: f32, cell: Cell, index: u32) -> f32 {
    if (cell.radii.w <= 0.0) { return 0.0; }
    let offset = vec3<f32>(p.xy, height) - discharge(cell, flash_seed(index));
    // Channels inside a cloud run farther sideways than up.
    let d = length(offset * vec3<f32>(0.72, 0.72, 1.25)) / max(cell.radii.x, 1.0);
    return cell.radii.w * (4.4 * exp(-2.2 * d) / (1.0 + 9.0 * d * d) + 0.16 * exp(-d));
}

// The brighter of the discharges in progress, seen from `p`.
fn flash_centre(p: vec3<f32>) -> vec3<f32> {
    let second = u32(u_atmo.field.north.w) > 1u
        && u_atmo.field.cells[1].radii.w > u_atmo.field.cells[0].radii.w;
    let i = select(0u, 1u, second);
    return discharge(u_atmo.field.cells[i], flash_seed(i)) + vec3<f32>(0.0, 0.0, 1.0);
}

// The same flash lights the ground and the smaller clouds around the storm.
fn flash_spill(p: vec3<f32>, height: f32) -> f32 {
    var light = 0.0;
    for (var i = 0u; i < min(2u, u32(u_atmo.field.north.w)); i++) {
        let cell = u_atmo.field.cells[i];
        if (cell.radii.w <= 0.0) { continue; }
        let d = distance(vec3<f32>(p.xy, height), discharge(cell, flash_seed(i)));
        light += 0.34 * cell.radii.w * exp(-d / 24000.0) / (1.0 + d * d / 3.6e7);
    }
    return light;
}

const BOLT_JOINTS: u32 = 11u;

// Joints wander more in the middle of the channel than at its two ends.
fn bolt_joint(start: vec3<f32>, seed: f32, k: u32) -> vec3<f32> {
    let s = f32(k) / f32(BOLT_JOINTS);
    let sway = vec2<f32>(flash_hash(seed + 31.0 + 2.0 * f32(k)), flash_hash(seed + 32.0 + 2.0 * f32(k)));
    let drift = vec2<f32>(flash_hash(seed + 21.0), flash_hash(seed + 23.0)) - vec2<f32>(0.5);
    let bend = (sway - vec2<f32>(0.5)) * start.z * 0.17 * smoothstep(0.0, 0.2, s);
    return vec3<f32>(start.xy + bend + drift * start.z * 0.9 * s, start.z * (1.0 - s));
}

// Light from a stroke to the ground along the view ray `rd`. `pixel` is the angle of one
// pixel and `limit` the distance of the first solid surface.
fn bolt_light(rd: vec3<f32>, pixel: f32, limit: f32) -> f32 {
    var light = 0.0;
    for (var i = 0u; i < min(2u, u32(u_atmo.field.north.w)); i++) {
        let cell = u_atmo.field.cells[i];
        let seed = flash_seed(i);
        // About one flash in three reaches the ground.
        if (cell.radii.w <= 0.0 || flash_hash(seed + 11.0) < 0.66) { continue; }
        let source = discharge(cell, seed);
        let start = vec3<f32>(source.xy, cell.position.z + 0.06 * (cell.position.w - cell.position.z));
        let range = max(length(start.xy), 1.0);
        if (range > limit) { continue; }
        // The ground falls away with the square of the distance.
        let drop = u_atmo.observer_and_time.x + range * range * (0.5 / u_atmo.observer_and_time.y);
        var nearest = 1.0;
        var a = normalize(bolt_joint(start, seed, 0u) - vec3<f32>(0.0, 0.0, drop));
        for (var k = 1u; k <= BOLT_JOINTS; k++) {
            let b = normalize(bolt_joint(start, seed, k) - vec3<f32>(0.0, 0.0, drop));
            let along = b - a;
            let t = clamp(dot(rd - a, along) / max(dot(along, along), 1e-9), 0.0, 1.0);
            nearest = min(nearest, distance(rd, a + along * t));
            a = b;
        }
        let x = nearest / pixel;
        let near = clamp(9000.0 / range, 0.25, 1.4);
        light += cell.radii.w * near * (14.0 * exp(-1.1 * x * x) + 0.55 / (1.0 + 0.10 * x * x));
    }
    return light;
}
