// Globe-fixed surface detail below the resolution of the orthoimage.
// Keep the measured terrain, relief shadows and optical bed signal intact.
struct Ground {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    damp: f32,
};

fn orient_surface(n: vec3<f32>, perturb: vec3<f32>) -> vec3<f32> {
    return normalize(n + perturb - n * dot(perturb, n));
}

// Triangular folds have flat faces and steep recesses. Perturb each
// phase by a coarser octave before combining the three fault families.
// All frequencies divide the same ECEF wrap as the cloud volumes.
fn fault_plane(phase: vec3<f32>, width: f32) -> vec4<f32> {
    let d = fract(phase + 0.5) - 0.5;
    let crack = abs(d);
    let nearest = min(min(crack.x, crack.y), crack.z);
    let axis = smoothstep(vec3<f32>(-width), vec3<f32>(width), d) * 2.0 - 1.0;
    let edge = 1.0 - smoothstep(vec3<f32>(0.0), vec3<f32>(0.093 + width), crack - vec3<f32>(nearest));
    let cut = smoothstep(0.0, 0.16 + width, nearest);
    return vec4<f32>(axis * edge, cut);
}

// Long joints follow the plumb line. Scale in the radial direction before
// applying the periodic volume so the fractures continue across tile edges.
fn outcrop(p: vec3<f32>, h: f32, n: vec3<f32>, base: vec3<f32>,
           exposure: f32, texel: f32) -> Ground {
    let up = normalize(u_atmo.field.up.xyz * (u_atmo.observer_and_time.y + p.z)
        + p.x * u_atmo.field.east.xyz + p.y * u_atmo.field.north.xyz);
    let q = cloud_world(p) - up * (h * 0.68);
    let ledge = cloud_noise(q / 512.0);
    let tilt = ledge.gba - vec3<f32>(0.48);
    let fault = cloud_noise((q + tilt * 11.5) / 128.0);
    let face = fault.gba - vec3<f32>(0.48);
    let chips = cloud_noise((q + face * 3.1) / 32.0);
    let near = 1.0 - smoothstep(0.65, 4.5, texel);
    let facet = 1.0 - smoothstep(4.2, 13.5, texel);
    let br = dot(tilt, vec3<f32>(0.76, 0.52, 0.29)) + dot(face, vec3<f32>(0.68, 0.41, 0.20)) * facet;
    let fine = dot(chips.gba - vec3<f32>(0.48), vec3<f32>(0.58, 0.37, 0.18)) * near;
    // A broken bedded face exposes alternating harder and softer seams.
    let ragged = cloud_noise((q + up * h * 2.0 + tilt * 19.0) / 128.0).gba - vec3<f32>(0.48);
    let line = abs(dot(ragged, vec3<f32>(0.92, 0.51, 0.27)) + 0.68 * face.y + 0.24 * fine);
    let seam = (1.0 - smoothstep(0.018, 0.096, line)) * near * smoothstep(-0.08, 0.23, face.x + fine);
    let cleft = smoothstep(0.035, 0.39, -br - 0.74 * fine - 0.33 * ragged.x);
    let snow = smoothstep(0.18, 0.68, min(base.r, base.b));
    let fold = q + tilt * 53.0 + 9.6 * face + 1.79 * (chips.gba - vec3<f32>(0.48));
    let faults = mat3x3<f32>(vec3<f32>(3.0, 1.0, -1.0),
        vec3<f32>(1.0, -3.0, 2.0), vec3<f32>(1.0, -1.0, 0.0));
    let across = fold * faults + vec3<f32>(0.0, 0.0, 2.6 * h);
    let joints = fault_plane(across / 128.0 + face * 0.45, clamp(texel * 0.021, 0.008, 0.21));
    let small = fault_plane((across.zxy + q.yzx) / 32.0 + ragged * 0.61, clamp(texel * 0.073, 0.008, 0.21));
    let shelf = (joints.w - 0.56) * facet + 0.58 * (small.w - 0.56) * near;
    let veins = clamp(1.10 + 0.93 * br + 0.86 * fine - 0.23 * seam - 0.47 * cleft + 0.48 * shelf,
        0.24, 1.85);
    let warm = vec3<f32>(1.32, 1.12, 0.94);
    let accumulation = pow(max(0.0, n.z), 3.0) * smoothstep(0.06, 0.87, face.x + joints.y * 0.35);
    let frost = smoothstep(2400.0, 3900.0, h) * (1.0 - snow) * 0.14 * accumulation;
    let stone = (base + vec3<f32>(frost)) * mix(warm, vec3<f32>(0.76, 0.85, 0.97), cleft) * veins;
    let relief = exposure * (1.0 - 0.74 * snow);
    let albedo = mix(base, stone, relief);
    // Transport the slopes of the two sets of faces into the camera's local basis.
    let slope = joints.xyz * (0.148 * facet) + small.yzx * (0.086 * near);
    let gradient = faults * slope + small.zxy * (0.086 * near);
    let slope_world = gradient + up * (2.6 * slope.z - 0.68 * dot(gradient, up));
    let basis = mat3x3<f32>(u_atmo.field.east.xyz, u_atmo.field.north.xyz, u_atmo.field.up.xyz);
    let split = tilt * 0.42 + 0.84 * face * facet + 0.65 * (chips.gba - vec3<f32>(0.48)) * near
        - slope_world * basis;
    let chiselled = orient_surface(n, (split - vec3<f32>(0.0, 0.0, seam * 0.22)) * relief);
    return Ground(albedo, chiselled, 0.0);
}

// Contour bands across the fall line stretch into crevasses on a glacier.
// The image still defines the ice extent, dirty snow and exposed moraines.
fn snowfield(p: vec3<f32>, h: f32, n: vec3<f32>, base: vec3<f32>,
             texel: f32) -> Ground {
    let q = cloud_world(p);
    let broad = cloud_noise(q / 1024.0).gba - vec3<f32>(0.48);
    let shelf = cloud_noise((q + broad * 48.0) / 256.0).gba - vec3<f32>(0.48);
    let seams = cloud_noise((q + shelf * 12.0) / 64.0).gba - vec3<f32>(0.48);
    let grade = smoothstep(0.10, 0.54, length(n.xy));
    let near = 1.0 - smoothstep(1.7, 6.0, texel);
    let medium = 1.0 - smoothstep(4.0, 15.0, texel);
    let zone = smoothstep(0.04, 0.38, broad.x - 0.5 * broad.z + shelf.y + 0.46 * seams.z);
    let stratum = cloud_noise((q + u_atmo.field.up.xyz * h * 1.46 + broad * 11.8) / 128.0);
    let scallop = dot(stratum.gba - vec3<f32>(0.48), vec3<f32>(0.9, 0.64, 0.18))
        + 0.33 * seams.x + 0.67 * shelf.z;
    let fracture = (1.0 - smoothstep(0.005, 0.086, abs(scallop))) * near;
    let crack = fracture * zone * (0.12 + 0.88 * grade);
    let drift = dot(broad, vec3<f32>(0.18, 0.09, 0.04))
        + dot(shelf, vec3<f32>(0.17, 0.06, 0.04)) * medium
        + dot(seams, vec3<f32>(0.14, 0.08, 0.04)) * near;
    let sky = vec3<f32>(0.85, 0.93, 1.045);
    let blue = vec3<f32>(0.21, 0.44, 0.59);
    let albedo = base * mix(sky, blue, crack) * (1.005 + drift + 0.038 * scallop * zone * near);
    let slope = (0.13 + 0.34 * grade) * (broad + shelf * medium + seams * near);
    let tilt = slope + vec3<f32>(n.xy, 0.0) * (scallop * zone * near * 0.36);
    return Ground(albedo, orient_surface(n, tilt), 0.0);
}

// Low vegetation on a mapped meadow or sloping, green coast. Vary
// reflectance across clumps and reduce blade detail as it falls below a pixel.
fn meadow(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>, amount: f32, texel: f32) -> Ground {
    let q = cloud_world(p);
    let clump = cloud_noise(q / 128.0).gba - vec3<f32>(0.48);
    let blades = cloud_noise((q + clump * 1.38) / 16.0).gba - vec3<f32>(0.48);
    let tuft = cloud_noise((q + blades * 0.38) / 4.0).gba - vec3<f32>(0.48);
    let fine = 1.0 - smoothstep(0.13, 0.75, texel);
    let near = 1.0 - smoothstep(0.65, 3.6, texel);
    let detail = blades * near + tuft * fine;
    let brightness = 1.10 + dot(clump, vec3<f32>(1.21, 0.69, 0.36))
        + dot(detail, vec3<f32>(0.90, 0.52, 0.34));
    let color = mix(vec3<f32>(0.88, 1.08, 0.82), vec3<f32>(1.26, 1.05, 0.82),
        clamp(0.47 + 1.6 * blades.x * near, 0.0, 1.0));
    let lit = base * color * clamp(brightness, 0.42, 1.87);
    return Ground(mix(base, lit, amount), orient_surface(n, (clump * 0.92 + 1.25 * detail) * amount), 0.0);
}

fn foreshore(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>, texel: f32, amount: f32, beach: f32) -> Ground {
    let dist = textureSampleLevel(shore_map, clamp_sampler, shore_uv(p.xy), 0.0) * SHORE_REACH_M;
    let natural = (1.0 - smoothstep(12.0, 41.0, dist.x)) * smoothstep(10.0, 44.0, dist.w);
    let mapped = max(beach, 1.0 - smoothstep(16.0, 36.0, dist.z));
    let exposed = smoothstep(0.4, 0.72, base.g) * smoothstep(0.025, 0.10, min(base.r, base.g) - base.b);
    let mapped_sand = max(mapped, natural) * (1.0 - smoothstep(42.0, 75.0, dist.x));
    let bar = exposed * smoothstep(10.0, 44.0, dist.w) * (1.0 - smoothstep(74.0, 80.0, dist.x));
    let sand = max(mapped_sand, bar) * amount;
    if (sand < 0.001) { return Ground(base, n, 0.0); }
    let q = cloud_world(p);
    let dune = cloud_noise(q / 64.0);
    let coarse = cloud_noise((q + dune.gba * 2.0) / 8.0);
    let salt = cloud_noise(q / 2.0);
    let fine = 1.0 - smoothstep(0.12, 0.57, texel);
    let mid = 1.0 - smoothstep(0.5, 1.6, texel);
    let grain = (coarse.gba - vec3<f32>(0.48)) * mid + (salt.gba - vec3<f32>(0.48)) * fine;
    let sandline = dist.x + (dune.g - 0.45) * 4.6 + grain.y * 1.08;
    let tide = 1.6 * sin(u_atmo.observer_and_time.z * 0.98175 + 2.6 * dune.b);
    let damp = (1.0 - smoothstep(2.0 + tide, 11.8, sandline)) * sand;
    let ripple = sin(sandline * 4.7 + dune.b * 6.0) * fine;
    let light = clamp(1.08 + 0.27 * (dune.g - 0.48) + dot(grain, vec3<f32>(0.26, 0.18, 0.17))
        + 0.045 * ripple, 0.71, 1.46);
    let dry = base * vec3<f32>(1.10, 1.015, 0.87) * light;
    let albedo = mix(base, dry, sand) * (1.0 - 0.37 * damp);
    return Ground(albedo, orient_surface(n, grain * (0.075 * sand)), damp);
}

fn ground_material(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>) -> Ground {
    let texel = length(p) / max(u_atmo.viewport_and_flags.y, 1.0);
    let plain = Ground(base, n, 0.0);
    if (u_atmo.cam_vel_and_quality.w < 0.5 || texel > 26.0) { return plain; }
    let h = cloud_height(p);
    let grid = u_atmo.surface_grid;
    let delta = p.xy * grid.zw;
    let local = 1.0 - smoothstep(0.17, 0.245, max(abs(delta.x), abs(delta.y)));
    var land = vec4<f32>(0.0);
    if (local > 0.0 && textureDimensions(land_map).x > 1u) {
        land = textureSampleLevel(land_map, repeat_sampler, grid.xy + delta, 0.0) * local;
    }
    let grass = smoothstep(0.05, 0.36, (base.g - base.r) / (0.028 + base.g));
    let warm = smoothstep(-0.035, 0.045, base.r - base.b) * smoothstep(0.11, 0.39, base.r);
    let coast = shore_coverage(p) * smoothstep(0.65, 0.91, n.z) * (1.0 - grass);
    let sand = coast * warm * (1.0 - land.r) * (1.0 - smoothstep(6.0, 16.0, h));
    let detail = 1.0 - smoothstep(9.0, 26.0, texel);
    let bright = smoothstep(0.18, 0.58, min(base.r, base.b));
    let snow = max(land.g, (1.0 - land.r) * smoothstep(2150.0, 3400.0, h) * bright);
    let ice = snow * smoothstep(0.03, 0.22, base.b) * detail;
    let slope = length(n.xy);
    let steep = smoothstep(0.24, 0.64, slope);
    let rising = smoothstep(1.8, 13.0, h);
    // A dark rocky foreshore extends to the water. Distinguish the
    // exposed sand and engineered port edges before adding fractures.
    var bluff = 0.0;
    if (h < 58.0 && shore_coverage(p) > 0.0 && textureDimensions(shore_map).x > 1u) {
        let dist = textureSampleLevel(shore_map, clamp_sampler, shore_uv(p.xy), 0.0) * SHORE_REACH_M;
        let littoral = (1.0 - smoothstep(33.0, 77.0, dist.x)) * smoothstep(14.0, 52.0, dist.w);
        let natural = smoothstep(8.0, 21.0, dist.z) * (1.0 - land.b);
        let dark = (1.0 - smoothstep(0.18, 0.41, base.g)) * smoothstep(-0.02, 0.027, base.r - base.b);
        bluff = littoral * natural * dark * shore_coverage(p) * (1.0 - smoothstep(28.0, 58.0, h));
    }
    let exposure = max(land.r, (1.0 - grass) * max(steep * rising, bluff)) * detail;
    let pasture = grass * max(max(land.a, bluff), rising * smoothstep(0.07, 0.29, slope))
        * (1.0 - smoothstep(2.5, 8.0, texel));
    var ground = plain;
    if (exposure > 0.01 && ice < 0.99) {
        ground = outcrop(p, h, n, base, exposure, texel);
    }
    if (ice > 0.01) {
        let frost = snowfield(p, h, n, base, texel);
        ground = Ground(mix(ground.albedo, frost.albedo, ice),
            normalize(mix(ground.normal, frost.normal, ice)), 0.0);
    } else if (pasture > 0.01) {
        ground = meadow(p, ground.normal, ground.albedo, pasture, texel);
    }
    if (sand > 0.01 && textureDimensions(shore_map).x > 1u) {
        ground = foreshore(p, ground.normal, ground.albedo, texel, sand, land.b);
    }
    return ground;
}
