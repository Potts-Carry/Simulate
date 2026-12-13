// Sample the same globe-fixed low frequency volume for clouds and projected
// shadows. All texture periods divide the 65,536 metre CPU wrap exactly.
fn cloud_world(p: vec3<f32>) -> vec3<f32> {
    return u_atmo.field.origin.xyz + p.x * u_atmo.field.east.xyz
        + p.y * u_atmo.field.north.xyz + (p.z + u_atmo.observer_and_time.x) * u_atmo.field.up.xyz;
}

fn cloud_height(p: vec3<f32>) -> f32 {
    return u_atmo.observer_and_time.x + p.z + dot(p.xy, p.xy) * (0.5 / u_atmo.observer_and_time.y);
}

fn transport_en() -> vec2<f32> {
    let theta = u_atmo.wind_and_post.y;
    return -vec2<f32>(sin(theta), cos(theta)) * u_atmo.wind_and_post.x;
}

fn cloud_noise(q: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(base_3d, repeat_sampler, q, 0.0);
}

fn deck_coordinate(p: vec3<f32>, layer: vec4<f32>, h: f32) -> vec3<f32> {
    let wind = transport_en();
    let shear_s = (h - 0.25) * min(75.0, (layer.z - layer.y) * 0.035);
    let drift = wind * (u_atmo.observer_and_time.z + shear_s);
    let stretch = select(0.88, 0.42, layer.w > 1.5);
    let v = (layer.z - layer.y) * (stretch - 1.0);
    return cloud_world(p - vec3<f32>(drift, 0.0)) + u_atmo.field.up.xyz * ((h - 0.35) * v);
}

// Convex cells grow from a common condensation level. A slowly varying mask
// links groups of cells, and controls both the cap height and edge breakup.
fn deck_shape(q: vec3<f32>, p: vec3<f32>, layer: vec4<f32>, h: f32) -> f32 {
    let column = q - u_atmo.field.up.xyz * (h - 0.28) * (layer.z - layer.y) * 0.68;
    // Organize fair-weather cells into streets and larger groups. Both
    // scales follow the same advected column as the individual billows.
    let system = cloud_noise(column / 32768.0);
    let cluster = cloud_noise(column / 16384.0);
    let warped = q + (cluster.gba - vec3<f32>(0.48)) * 525.0;
    let billow = cloud_noise(warped / 8192.0);
    let regional_uv = (u_atmo.cam_vel_and_quality.xy + p.xy) / u_atmo.cam_vel_and_quality.z;
    let edge = max(abs(regional_uv.x - 0.5), abs(regional_uv.y - 0.5));
    let region = textureSampleLevel(weather_2d, repeat_sampler, regional_uv, 0.0);
    let regional = (region.r - u_atmo.cloud_params.x) * (1.0 - smoothstep(0.32, 0.5, edge));
    let cover = clamp(layer.x + regional * 0.24, 0.0, 1.0);
    let organized = dot(system.rg - vec2<f32>(0.35, 0.48), vec2<f32>(0.46, 0.22));
    let group = dot(cluster.rg - vec2<f32>(0.35, 0.48), vec2<f32>(0.72, 0.31)) + organized;
    let growth = dot(billow - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.26, 0.44, 0.23, 0.13));
    let flat = layer.w < 0.5;
    // Calibrate against projected column coverage, since even a slim
    // positive portion of a deep layer occludes the ground below it.
    let bias = (cover - 0.5) * 0.76 - 0.145 + 0.20 * smoothstep(0.61, 1.0, cover);
    let cap = select(0.54 * pow(max(h - 0.29, 0.0), 2.1), 0.31 * smoothstep(0.62, 1.0, h), flat);
    let foot = 0.36 * (1.0 - smoothstep(-0.06, 0.18, h));
    let profile = cap + foot + 0.24 * smoothstep(0.88, 1.02, h);
    return (group + growth) * select(1.0, 0.70, flat) + bias - profile;
}

// Rotating eyewall tilted outwards with height. A double spiral winds in
// toward the moving centre, breaking into individual cells in the outer bands.
fn cyclone_shape(p: vec3<f32>, height: f32) -> vec2<f32> {
    let eye = u_atmo.field.cyclone;
    let storm = u_atmo.field.vortex;
    let offset = p.xy - eye.xy;
    let r = length(offset);
    let h = height / max(storm.x, 1.0);
    let x = r / eye.z;
    if (h < 0.0 || h > 1.0 || x < 0.43 || r > eye.w) {
        return vec2<f32>(-1.0, 0.0);
    }
    let rotation = storm.z * u_atmo.field.cyclone_flow.w / eye.z * u_atmo.observer_and_time.z;
    let angle = rotation / max(1.0, x * x) + storm.z * h * 0.28;
    let cs = cos(angle);
    let sn = sin(angle);
    let q = vec3<f32>(dot(offset, vec2<f32>(cs, sn)), dot(offset, vec2<f32>(-sn, cs)), height * 0.63);
    // Shear and moisture vary across the circulation. Perturb entire
    // columns so the gaps in the outer cloud shield persist at altitude.
    let humidity = cloud_noise(vec3<f32>(q.xy, q.z * 0.18) / 65536.0);
    let moisture = dot(humidity.rg - vec2<f32>(0.34, 0.48), vec2<f32>(0.82, 0.50));
    let n = cloud_noise((q + 1250.0 * humidity.gba) / 16384.0);
    let billows = cloud_noise((q + 540.0 * n.gba) / 4096.0);
    let swirl = (atan2(offset.y, offset.x) - angle) * storm.z + 3.25 * log(max(0.5, x));
    let bend = (n.r - 0.32) * 1.62 + 0.49 * sin(swirl - 0.8) + 1.78 * moisture;
    let phase = 2.0 * swirl + bend;
    let bands = 0.5 + 0.5 * sin(phase);
    let streamers = 0.5 + 0.5 * sin(phase * 3.0 + n.b * 1.6);
    let rim = 0.67 + 0.53 * h * h + 0.21 * (n.g - 0.5) + 0.064 * sin(5.0 * swirl) - 0.19 * moisture;
    let wall = smoothstep(rim - 0.12, rim + 0.10, x) * (1.0 - smoothstep(1.25, 2.36, x));
    let outer = (1.0 - smoothstep(0.54 * eye.w, eye.w, r)) * smoothstep(1.0, 1.65, x);
    // Lower the tops between rainbands and taper the cloud shield before
    // the edge of the weather model. No hard, circular wall at the cutoff.
    let top = 0.56 + 0.41 * max(wall, bands * (1.0 - 0.30 * r / eye.w)) + 0.14 * (n.b - 0.46);
    let cap = 1.0 - smoothstep(top - 0.23, top + 0.06, h);
    let profile = smoothstep(0.0, 0.045, h) * cap;
    let cores = 0.57 * wall + outer * (0.06 + 0.43 * bands * bands + 0.15 * streamers + 0.40 * moisture);
    let texture_term = dot(n.rgb - vec3<f32>(0.32, 0.46, 0.46), vec3<f32>(0.23, 0.23, 0.13))
        + 0.24 * (billows.g - 0.47) + 0.14 * (billows.b - 0.47);
    let boundary = 0.65 * (1.0 - smoothstep(rim - 0.17, rim, x))
        + 0.38 * smoothstep(0.76 * eye.w, eye.w, r) + 0.36 * smoothstep(0.94, 1.0, h)
        + 0.062 * (1.0 - bands) * (1.0 - wall);
    return vec2<f32>(cores * profile + texture_term - 0.25 - boundary, h);
}

fn tower_shape(p: vec3<f32>, height: f32, cell: Cell) -> vec2<f32> {
    let h = (height - cell.position.z) / max(cell.position.w - cell.position.z, 1.0);
    let anvil = smoothstep(0.51, 0.86, h);
    let core = p.xy - cell.position.xy;
    let offset = core - cell.flow.xy * (anvil * cell.radii.y * 0.57);
    let r = length(offset);
    if (h > 1.0 || height < 0.0 || r > cell.radii.y * 1.38) {
        return vec2<f32>(-1.0, 0.0);
    }
    // Let the updraft overshoot the spreading, downwind anvil. Keep the
    // billows in the moving cell's coordinates even where the radius changes.
    let radius = mix(cell.radii.x, cell.radii.y, anvil);
    let q = vec3<f32>(core, height * 0.73);
    let n = cloud_noise(q / 8192.0);
    let lobes = cloud_noise((q + 380.0 * n.gba) / 3072.0);
    let rise = 1.0 - smoothstep(0.2, 1.45, length(core) / cell.radii.x);
    let ceiling = 0.85 + 0.14 * rise + 0.10 * (n.g - 0.47);
    let wall = 0.48 * (1.0 - r / radius) - 0.68 * smoothstep(ceiling - 0.12, ceiling + 0.07, h);
    let bumps = (n.g - 0.47) * 0.43 + (n.r - 0.31) * 0.34 + (lobes.g - 0.47) * 0.26;
    return vec2<f32>(wall + bumps, h);
}

fn field_shadow(p: vec3<f32>, direction: vec3<f32>) -> f32 {
    if (direction.z < 0.01 || u_atmo.field.up.w < 0.5) {
        return 1.0;
    }
    let h0 = cloud_height(p);
    var optical = 0.0;
    let slope = max(0.05, direction.z);
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        if (h0 >= layer.z) { continue; }
        for (var k = 0u; k < 3u; k++) {
            let h = 0.18 + f32(k) * 0.24;
            let range = (mix(layer.y, layer.z, h) - h0) / slope;
            if (range <= 0.0 || range > 90000.0) { continue; }
            let pos = p + direction * range;
            let q = deck_coordinate(pos, layer, h);
            let density = deck_shape(q, pos, layer, h);
            optical += 1.65 * smoothstep(-0.057, 0.115, density);
        }
    }
    if (u_atmo.field.vortex.w > 0.5) {
        for (var j = 0u; j < 3u; j++) {
            let z = (0.17 + 0.28 * f32(j)) * u_atmo.field.vortex.x;
            if (z <= h0) { continue; }
            let pos = p + direction * ((z - h0) / slope);
            optical += 2.0 * smoothstep(-0.12, 0.08, cyclone_shape(pos, z).x);
        }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let z = mix(cell.position.z, cell.position.w, 0.62);
        if (z <= h0) { continue; }
        let pos = p + direction * ((z - h0) / slope);
        optical += 4.0 * smoothstep(-0.15, 0.12, tower_shape(pos, z, cell).x);
    }
    return exp(-optical);
}
