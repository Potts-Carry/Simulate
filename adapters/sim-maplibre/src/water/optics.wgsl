// First-order area ratio of a bundle of refracted solar rays. The
// Laplacian in the ripple map is analytic in wave space, avoiding the
// 2x2 blocks and view-dependent flicker of screen-space derivatives.
fn focusing(curvature: f32, sun: vec3<f32>, bottom: f32, footprint: f32) -> f32 {
    let depth = mix(3.6, 0.75, smoothstep(0.13, 0.8, bottom)) * draw.water_opt.w;
    let bending = 1.0 - 0.751 * sun.z / sqrt(0.436 + 0.564 * sun.z * sun.z);
    let spread = 1.0 + curvature * depth * bending;
    let gain = 1.0 / max(0.43, spread) - 1.0;
    let resolved = 1.0 - smoothstep(0.09, 0.79, footprint);
    let clear = smoothstep(0.05, 0.29, bottom) * (1.0 - draw.water_opt.x);
    return gain * resolved * clear * smoothstep(0.1, 0.61, sun.z);
}

// Use the return from the drape as an optical depth proxy. A map of the
// water surface cannot supply a charted depth. Keep these estimates out
// of the navigation, terrain and flight-model queries.
fn bed_texture(p: vec3<f32>, ray: vec3<f32>, depth: f32, footprint: f32) -> f32 {
    let floor_p = p + ray * (depth / max(-ray.z, 0.48));
    let q = cloud_world(floor_p);
    let cluster = cloud_noise(q / 128.0);
    let fine = 1.0 - smoothstep(0.20, 1.7, footprint);
    let coarse = 1.0 - smoothstep(1.3, 5.0, footprint);
    var shoal = vec4<f32>(0.0);
    var chip = vec4<f32>(0.0);
    if (coarse > 0.0) {
        shoal = cloud_noise((q + (cluster.gba - vec3<f32>(0.47)) * 6.7) / 32.0);
        if (fine > 0.0) {
            chip = cloud_noise((q + (shoal.gba - vec3<f32>(0.47)) * 1.5) / 8.0);
        }
    }
    let variation = dot(cluster.gb - vec2<f32>(0.47), vec2<f32>(0.68, 0.40))
        + dot(shoal.gba - vec3<f32>(0.47), vec3<f32>(0.49, 0.32, 0.19)) * coarse
        + dot(chip.gba - vec3<f32>(0.47), vec3<f32>(0.25, 0.16, 0.15)) * fine;
    return variation - 0.40 * smoothstep(0.085, 0.36, -variation);
}

fn water_body(p: vec3<f32>, bottom: f32, bank: Shore, sea: Sea, footprint: f32, lake: bool) -> vec3<f32> {
    let shore = bank.distance_m;
    let turbidity = mix(draw.water_opt.x, 1.0, bank.port);
    let ocean = mix(vec3<f32>(0.001, 0.013, 0.052), vec3<f32>(0.007, 0.045, 0.074), turbidity);
    let deep = select(ocean, vec3<f32>(0.004, 0.063, 0.089), lake);
    let green = 1.0 - exp(-max(bottom * select(2.75, 0.85, lake) - 0.117, 0.0));
    let detail = 1.0 - smoothstep(1.0, 7.8, footprint);
    let belt = (1.0 - smoothstep(2.0, 43.0, shore)) * detail;
    let shallow = max(smoothstep(0.017, 0.097, bottom), bank.beach);
    let shoal = mix(select(0.065, 0.22, lake), select(0.90, 0.39, lake), shallow);
    let beach = belt * shoal * (1.0 - bank.port);
    let transmission = mix(green, 1.0, beach);
    if (transmission < 0.001) { return deep; }
    // Red disappears first. Where the image sees through the column,
    // add small-scale floor relief along the refracted view direction.
    let depth = -log(max(transmission, 0.015)) * 3.3 + 0.38;
    var variation = 0.0;
    if (detail > 0.0 && u_atmo.viewport_and_flags.w > 0.5) {
        let ray = refract(normalize(p), sea.normal, 0.751);
        variation = bed_texture(p, ray, depth, footprint) * detail;
    }
    let dark = mix(1.0, 0.43, beach);
    let t = clamp(transmission * (0.75 + 0.12 * sea.texture + 0.77 * variation * dark + 0.19 * beach), 0.0, 1.0);
    let red = pow(t, 5.4);
    let blue = sqrt(t);
    let bed = vec3<f32>(0.30 * red + 0.003 * t, 0.52 * t, 0.233 * blue + 0.105 * red);
    var filtered = deep + bed;
    if (lake) {
        // Silty margins absorb blue. Preserve the clear colour in places
        // where the imagery already shows a bright bed through the water.
        let sediment = belt * (1.0 - smoothstep(0.04, 0.24, bottom));
        let stones = smoothstep(-0.16, 0.24, variation + sea.texture * 0.17);
        let ochre = mix(vec3<f32>(0.021, 0.04, 0.01), vec3<f32>(0.28, 0.25, 0.065), stones);
        let silt = mix(vec3<f32>(0.047, 0.27, 0.24), ochre, sediment);
        let attenuation = vec3<f32>(1.0, 1.0, exp(-sediment * t * 2.3));
        filtered = deep * attenuation + silt * t;
    }
    let clear = select(vec3<f32>(0.021, 0.45, 0.53), vec3<f32>(0.048, 0.30, 0.32), lake);
    let distant = mix(deep, clear, green * (0.9 + 0.20 * sea.texture));
    return mix(distant, filtered, detail);
}

// A narrow fringe of submerged ground softens the straight segments
// of a mapped inland bank. Taper it to zero inside the water polygon.
fn inland_cover(p: vec3<f32>, shore: f32, footprint: f32, sky: bool) -> f32 {
    let bank = smoothstep(0.4, 7.0, shore);
    if (!sky || shore >= 17.0 || footprint >= 3.0) { return bank; }
    let q = cloud_world(p);
    let broad = cloud_noise(q / 128.0);
    let small = cloud_noise(q / 16.0);
    let edge = 18.0 * (broad.g - 0.5) + 7.0 * (small.b - 0.49) + 0.90;
    let cover = smoothstep(0.4, 9.0, shore + clamp(edge, -8.0, 5.0));
    return mix(cover, bank, smoothstep(0.75, 3.0, footprint));
}
