// Globe-fixed surface detail below the resolution of the orthoimage.
// Keep the measured terrain, relief shadows and optical bed signal intact.
const MATERIAL_LIMIT_M: f32 = 26.0;

struct Ground {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    damp: f32,
};

// Fade the centred signal itself, including its use as a coordinate warp
// for the next octave. No volume fetch survives a fully unresolved band.
fn material_noise(q: vec3<f32>, weight: f32) -> vec3<f32> {
    if (weight <= 0.0) { return vec3<f32>(0.0); }
    return (cloud_noise(q).gba - vec3<f32>(0.48)) * weight;
}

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
    let near = 1.0 - smoothstep(0.65, 4.5, texel);
    let facet = 1.0 - smoothstep(4.2, 13.5, texel);
    let face = material_noise((q + tilt * 11.5) / 128.0, facet);
    let chips = material_noise((q + face * 3.1) / 32.0, near);
    let br = dot(tilt, vec3<f32>(0.76, 0.52, 0.29)) + dot(face, vec3<f32>(0.68, 0.41, 0.20));
    let fine = dot(chips, vec3<f32>(0.58, 0.37, 0.18));
    // A broken bedded face exposes alternating harder and softer seams.
    let ragged = material_noise((q + up * h * 2.0 + tilt * 19.0) / 128.0, facet);
    let line = abs(dot(ragged, vec3<f32>(0.92, 0.51, 0.27)) + 0.68 * face.y + 0.24 * fine);
    let seam = (1.0 - smoothstep(0.018, 0.096, line)) * near * smoothstep(-0.08, 0.23, face.x + fine);
    let cleft = smoothstep(0.035, 0.39, -br - 0.74 * fine - 0.33 * ragged.x);
    let snow = smoothstep(0.18, 0.68, min(base.r, base.b));
    let fold = q + tilt * 53.0 + 9.6 * face + 1.79 * chips;
    let faults = mat3x3<f32>(vec3<f32>(3.0, 1.0, -1.0),
        vec3<f32>(1.0, -3.0, 2.0), vec3<f32>(1.0, -1.0, 0.0));
    let across = fold * faults + vec3<f32>(0.0, 0.0, 2.6 * h);
    var joints = vec4<f32>(0.0);
    var small = vec4<f32>(0.0);
    if (facet > 0.0) {
        joints = fault_plane(across / 128.0 + face * 0.45, clamp(texel * 0.021, 0.008, 0.21));
    }
    if (near > 0.0) {
        small = fault_plane((across.zxy + q.yzx) / 32.0 + ragged * 0.61, clamp(texel * 0.073, 0.008, 0.21));
    }
    let shelf = (joints.w - 0.56) * facet + 0.58 * (small.w - 0.56) * near;
    let veins = clamp(1.10 + 0.93 * br + 0.86 * fine - 0.23 * seam - 0.47 * cleft + 0.48 * shelf,
        0.24, 1.85);
    let warm = vec3<f32>(1.32, 1.12, 0.94);
    let accumulation = pow(max(0.0, n.z), 3.0) * smoothstep(0.06, 0.87, face.x + joints.y * 0.35 * facet);
    let frost = smoothstep(2400.0, 3900.0, h) * (1.0 - snow) * 0.14 * accumulation;
    let stone = (base + vec3<f32>(frost)) * mix(warm, vec3<f32>(0.76, 0.85, 0.97), cleft) * veins;
    let relief = exposure * (1.0 - 0.74 * snow);
    let albedo = mix(base, stone, relief);
    // Transport the slopes of the two sets of faces into the camera's local basis.
    let slope = joints.xyz * (0.148 * facet) + small.yzx * (0.086 * near);
    let gradient = faults * slope + small.zxy * (0.086 * near);
    let slope_world = gradient + up * (2.6 * slope.z - 0.68 * dot(gradient, up));
    let basis = mat3x3<f32>(u_atmo.field.east.xyz, u_atmo.field.north.xyz, u_atmo.field.up.xyz);
    let split = tilt * 0.42 + 0.84 * face + 0.65 * chips - slope_world * basis;
    let chiselled = orient_surface(n, (split - vec3<f32>(0.0, 0.0, seam * 0.22)) * relief);
    return Ground(albedo, chiselled, 0.0);
}

// Contour bands across the fall line stretch into crevasses on a glacier.
// The image still defines the ice extent, dirty snow and exposed moraines.
fn snowfield(p: vec3<f32>, h: f32, n: vec3<f32>, base: vec3<f32>,
             texel: f32) -> Ground {
    let q = cloud_world(p);
    let broad = cloud_noise(q / 1024.0).gba - vec3<f32>(0.48);
    let grade = smoothstep(0.10, 0.54, length(n.xy));
    let near = 1.0 - smoothstep(1.7, 6.0, texel);
    let medium = 1.0 - smoothstep(4.0, 15.0, texel);
    let shelf = material_noise((q + broad * 48.0) / 256.0, medium);
    let seams = material_noise((q + shelf * 12.0) / 64.0, near);
    let zone = smoothstep(0.04, 0.38, broad.x - 0.5 * broad.z + shelf.y + 0.46 * seams.z);
    let stratum = material_noise((q + u_atmo.field.up.xyz * h * 1.46 + broad * 11.8) / 128.0, near);
    let scallop = dot(stratum, vec3<f32>(0.9, 0.64, 0.18))
        + 0.33 * seams.x + 0.67 * shelf.z;
    let fracture = (1.0 - smoothstep(0.005, 0.086, abs(scallop))) * near;
    let crack = fracture * zone * (0.12 + 0.88 * grade);
    let drift = dot(broad, vec3<f32>(0.18, 0.09, 0.04))
        + dot(shelf, vec3<f32>(0.17, 0.06, 0.04))
        + dot(seams, vec3<f32>(0.14, 0.08, 0.04));
    let sky = vec3<f32>(0.85, 0.93, 1.045);
    let blue = vec3<f32>(0.21, 0.44, 0.59);
    let albedo = base * mix(sky, blue, crack) * (1.005 + drift + 0.038 * scallop * zone * near);
    let slope = (0.13 + 0.34 * grade) * (broad + shelf + seams);
    let tilt = slope + vec3<f32>(n.xy, 0.0) * (scallop * zone * near * 0.36);
    return Ground(albedo, orient_surface(n, tilt), 0.0);
}

// Low vegetation on a mapped meadow or sloping, green coast. Vary
// reflectance across clumps and reduce blade detail as it falls below a pixel.
fn meadow(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>, amount: f32, texel: f32) -> Ground {
    let q = cloud_world(p);
    let clump = cloud_noise(q / 128.0).gba - vec3<f32>(0.48);
    let fine = 1.0 - smoothstep(0.13, 0.75, texel);
    let near = 1.0 - smoothstep(0.65, 3.6, texel);
    let blades = material_noise((q + clump * 1.38) / 16.0, near);
    let tuft = material_noise((q + blades * 0.38) / 4.0, fine);
    let detail = blades + tuft;
    let brightness = 1.10 + dot(clump, vec3<f32>(1.21, 0.69, 0.36))
        + dot(detail, vec3<f32>(0.90, 0.52, 0.34));
    let color = mix(vec3<f32>(0.88, 1.08, 0.82), vec3<f32>(1.26, 1.05, 0.82),
        clamp(0.47 + 1.6 * blades.x, 0.0, 1.0));
    let lit = base * color * clamp(brightness, 0.42, 1.87);
    return Ground(mix(base, lit, amount), orient_surface(n, (clump * 0.92 + 1.25 * detail) * amount), 0.0);
}

fn foreshore(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>, texel: f32,
             amount: f32, beach: f32, exposed: f32) -> Ground {
    let dist = textureSampleLevel(shore_map, clamp_sampler, shore_uv(p.xy), 0.0) * SHORE_REACH_M;
    let natural = (1.0 - smoothstep(12.0, 41.0, dist.x)) * smoothstep(10.0, 44.0, dist.w);
    let mapped = max(beach, 1.0 - smoothstep(16.0, 36.0, dist.z));
    let mapped_sand = max(mapped, natural) * (1.0 - smoothstep(42.0, 75.0, dist.x));
    let bar = exposed * smoothstep(10.0, 44.0, dist.w) * (1.0 - smoothstep(74.0, 80.0, dist.x));
    let sand = max(mapped_sand, bar) * amount;
    if (sand < 0.001) { return Ground(base, n, 0.0); }
    let q = cloud_world(p);
    let dune = cloud_noise(q / 64.0);
    let fine = 1.0 - smoothstep(0.12, 0.57, texel);
    let mid = 1.0 - smoothstep(0.5, 1.6, texel);
    let grain = material_noise((q + dune.gba * 2.0) / 8.0, mid) + material_noise(q / 2.0, fine);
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

// A steep slope alone could be forest, a roof or a shadowed snowfield.
// Require the dry rock plane, no competing land class and a dark, muted
// photograph with enough signal to preserve its channel ratios.
fn rock_lift(base: vec3<f32>, land: vec4<f32>, n: vec3<f32>, h: f32,
             sun: vec3<f32>, visibility: f32) -> f32 {
    if (land.r <= 0.82 || any(land.gba > vec3<f32>(0.0))) {
        return 0.0;
    }
    let lum = dot(base, vec3<f32>(0.2126, 0.7152, 0.0722));
    let range = max(base.r, max(base.g, base.b)) - min(base.r, min(base.g, base.b));
    let muted = 1.0 - smoothstep(0.22, 0.46, range / max(lum, 0.01));
    let bare = 1.0 - smoothstep(0.0, 0.001, base.g - base.r);
    let dark = smoothstep(0.006, 0.020, lum) * (1.0 - smoothstep(0.045, 0.105, lum));
    let rock = smoothstep(0.82, 0.99, land.r) * smoothstep(80.0, 160.0, h)
        * smoothstep(0.36, 0.63, length(n.xy)) * smoothstep(0.12, 0.30, n.z);
    let lit = smoothstep(0.40, 0.76, dot(n, sun)) * smoothstep(0.12, 0.32, sun.z)
        * smoothstep(0.88, 0.99, visibility);
    return 0.24 * dark * bare * muted * rock * lit;
}

// Reject lake banks as well as the ocean, beaches and ports.
fn rock_clearance(d: vec4<f32>) -> f32 {
    return smoothstep(40.0, 72.0, min(min(d.r, d.g), min(d.b, d.a)));
}

// Require mapped dry rock on all sides as the shore field runs out.
// A known shoreline vetoes recovery across the whole field. Fade out
// the clamped border sample only once the pixel is beyond the field.
fn inland_rock(p: vec3<f32>, grid: vec4<f32>) -> f32 {
    let radius = max(abs(p.x), abs(p.y));
    let border = 0.5 * SHORE_WIDTH_M;
    var margin = 1.0;
    var clearance = 1.0;
    if (textureDimensions(shore_map).x > 1u && radius < border + SHORE_REACH_M) {
        let d = textureSampleLevel(shore_map, clamp_sampler, shore_uv(p.xy), 0.0) * SHORE_REACH_M;
        clearance = mix(rock_clearance(d), 1.0, smoothstep(border, border + SHORE_REACH_M, radius));
        margin = smoothstep(0.36 * SHORE_WIDTH_M, border, radius);
        if (clearance <= 0.0 || margin <= 0.0) { return clearance; }
    }
    let uv = grid.xy + p.xy * grid.zw;
    let x = vec2<f32>(40.0 * grid.z, 0.0);
    let y = vec2<f32>(0.0, 40.0 * grid.w);
    let edge = min(min(textureSampleLevel(land_map, repeat_sampler, uv - x, 0.0).r,
                       textureSampleLevel(land_map, repeat_sampler, uv + x, 0.0).r),
                   min(textureSampleLevel(land_map, repeat_sampler, uv - y, 0.0).r,
                       textureSampleLevel(land_map, repeat_sampler, uv + y, 0.0).r));
    return clearance * mix(1.0, smoothstep(0.82, 0.99, edge), margin);
}

fn ground_material(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>, texel: f32,
                   sun: vec3<f32>, visibility: f32, foot: Footprint) -> Ground {
    let plain = Ground(base, n, 0.0);
    if (texel >= MATERIAL_LIMIT_M) { return plain; }
    let grid = u_atmo.surface_grid;
    let delta = p.xy * grid.zw;
    let local = 1.0 - smoothstep(0.17, 0.245, max(abs(delta.x), abs(delta.y)));
    var land = vec4<f32>(0.0);
    if (local > 0.0 && textureDimensions(land_map).x > 1u) {
        land = textureSampleLevel(land_map, repeat_sampler, grid.xy + delta, 0.0) * local;
    }
    if (u_atmo.cam_vel_and_quality.w < 0.5 && land.r <= 0.82) { return plain; }
    let h = cloud_height(p);
    let detail = 1.0 - smoothstep(9.0, MATERIAL_LIMIT_M, texel);
    let grass = smoothstep(0.05, 0.36, (base.g - base.r) / (0.028 + base.g));
    let warm = smoothstep(-0.035, 0.045, base.r - base.b) * smoothstep(0.11, 0.39, base.r);
    let coast = shore_coverage(p) * smoothstep(0.65, 0.91, n.z) * (1.0 - grass);
    let sand = coast * warm * (1.0 - land.r) * (1.0 - smoothstep(6.0, 16.0, h)) * detail * foot.cover;
    let bright = smoothstep(0.18, 0.58, min(base.r, base.b));
    let snow = max(land.g, (1.0 - land.r) * smoothstep(2150.0, 3400.0, h) * bright);
    var gain = 1.0;
    if (grass == 0.0 && snow == 0.0 && sand == 0.0) {
        let lift = rock_lift(base, land, n, h, sun, visibility);
        if (lift > 0.0) { gain += lift * detail * inland_rock(p, grid); }
    }
    if (u_atmo.cam_vel_and_quality.w < 0.5) { return Ground(base * gain, n, 0.0); }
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
    // The walls of a building are steep and are not rock.
    let exposure = max(land.r, foot.cover * (1.0 - grass) * max(steep * rising, bluff)) * detail;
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
        let exposed = smoothstep(0.4, 0.72, base.g)
            * smoothstep(0.025, 0.10, min(base.r, base.g) - base.b);
        ground = foreshore(p, ground.normal, ground.albedo, texel, sand, land.b, exposed);
    }
    let free = (1.0 - min(exposure, 1.0)) * (1.0 - ice) * (1.0 - sand) * (1.0 - 0.6 * pasture);
    ground = ground_detail(ground, base, p, grass, free, foot);
    // Classify from the original photograph throughout. Recovery only
    // scales the shaded material and cannot affect the packed bed signal.
    ground.albedo *= gain;
    return ground;
}
