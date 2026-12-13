// Six overlapping groups of droplets rise from each short stretch of
// coast. Integrate the flight analytically so pause, replay and stereo views
// need neither a particle buffer update nor a second simulation clock.
struct Spray {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec3<f32>,
    @location(2) @interpolate(flat) visibility: vec3<f32>, // shore, bed, fog
    @location(3) @interpolate(flat) particle: vec3<f32>, // alpha, normalized age, seed
};

@vertex
fn vs_spray(@builtin(vertex_index) k: u32, @location(0) origin: vec4<f32>) -> Spray {
    let p = (draw.enu_from_tile * vec4<f32>(origin.xyz, 1.0)).xyz;
    var out: Spray;
    out.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    let fade = 1.0 - smoothstep(190.0, 350.0, length(p));
    if (fade <= 0.0 || u_atmo.cam_vel_and_quality.w < 0.5 || u_atmo.viewport_and_flags.w < 0.5) {
        return out;
    }
    let wind = min(surface_wind(p.xy, draw.weather.x), 42.0);
    let energy = smoothstep(2.0, 18.0, wind);
    let dir = vec2<f32>(cos(origin.w), sin(origin.w));
    let flow = surface_flow(p.xy);
    let onshore = smoothstep(-0.58, 0.77, dot(-flow, dir));
    let strength = (0.24 + 0.76 * energy) * (0.31 + 0.69 * onshore);
    let key = vec2<i32>(floor(origin.xy * 0.5));
    let group = hash2(key);
    let phase = shore_wave(3.6 + 3.8 * group, draw.sky_zenith.w).y;
    let sample_id = i32(k / 6u);
    let seed = key + vec2<i32>(137, 53) * sample_id;
    let delay = hash2(seed + vec2<i32>(51));
    let cycle = phase / (2.0 * PI) + (0.38 - delay * 0.72) / 6.4;
    let age = fract(cycle) * 6.4;
    let event = seed + vec2<i32>(27, 13) * i32(floor(cycle));
    let a = hash2(event + vec2<i32>(103, 67));
    let b = hash2(event + vec2<i32>(32, 11));
    let burst = hash2(key + vec2<i32>(68, 83) + vec2<i32>(31, 73) * i32(floor(cycle)));
    let rise = (2.9 + 7.1 * strength) * (0.45 + 0.55 * a) * (0.76 + 0.42 * burst);
    let life = age * (4.905 / rise);
    if (life >= 1.0 || burst <= 0.15) { return out; }
    // Every corner of a puff has the same launch site and lighting.
    let coast = local_shore(p, 0.0, false);
    let fetch = open_water(p.xy, dir);
    let shore = fetch * (1.0 - coast.port) * (1.0 - 0.92 * coast.beach);
    if (shore <= 0.0) { return out; }
    // Exposed sand inside a mapped high-water boundary cannot throw spray.
    let clip = u_atmo.curr_clip_from_enu * vec4<f32>(p + vec3<f32>(dir * 3.2, 0.0), 1.0);
    let bed_uv = vec2<f32>(0.5) + vec2<f32>(0.5, -0.5) * clip.xy / max(0.1, clip.w);
    let bed = textureSampleLevel(scene_pre_water, skyview_sampler, bed_uv, 0.0);
    let pale = 1.0 - smoothstep(0.44, 1.44, bed.a);
    if (pale <= 0.0) { return out; }
    let sun = normalize(draw.sun.xyz);
    let shade = local_visibility(p, sun) * field_shadow(p, sun);
    let white = draw.sky_horizon.rgb * 0.63 + draw.sun_color.rgb * shade * 0.89;
    let fog = exp(-length(p) * u_atmo.weather_params.z);
    let height = age * (rise - 4.905 * age);
    let shoreward = dir * ((1.4 + 2.6 * group) - age * 1.3);
    let drift = flow * (wind * age * (0.065 + 0.12 * life));
    let across = vec2<f32>(-dir.y, dir.x) * ((b - 0.5) * (3.7 + age * 2.2));
    let center = p + vec3<f32>(shoreward + drift + across, height);
    // Unit square in the camera plane. Gravity, launch and wind are all
    // in local metres before projection.
    let i = k % 6u;
    let uv = vec2<f32>(select(-1.0, 1.0, i == 1u || i == 4u || i == 5u),
        select(-1.0, 1.0, i == 2u || i == 3u || i == 5u));
    let axes = transpose(u_atmo.curr_clip_from_enu);
    let size = (0.39 + 0.90 * strength) * (0.76 + 1.42 * life);
    let disp = (normalize(axes[0].xyz) * uv.x + normalize(axes[1].xyz) * uv.y) * size;
    let envelope = smoothstep(0.0, 0.1, life) * (1.0 - smoothstep(0.4, 1.0, life));
    out.clip = u_atmo.curr_clip_from_enu * vec4<f32>(center + disp, 1.0);
    out.uv = uv;
    out.color = encode_output(gentle_shoulder(white));
    out.visibility = vec3<f32>(shore, pale, fog);
    out.particle = vec3<f32>(envelope * fade * strength * smoothstep(0.15, 0.79, burst), life, b);
    return out;
}

@fragment
fn fs_spray(in: Spray) -> @location(0) vec4<f32> {
    let body = 1.0 - smoothstep(0.0, 1.0, dot(in.uv, in.uv));
    if (body <= 0.0) { return vec4<f32>(in.color, 0.0); }
    let q = vec3<f32>(in.uv * 0.127, in.particle.y * 0.096 + in.particle.z);
    let mist = cloud_noise(q);
    let drop = cloud_noise(3.0 * q + 0.07 * mist.gba);
    let lace = 0.52 * mist.g + 0.31 * mist.b + 0.51 * drop.a;
    let fizz = smoothstep(0.58, 0.92, lace);
    let alpha = body * in.visibility.x * in.visibility.y * in.particle.x * (0.18 + 0.73 * fizz);
    return vec4<f32>(in.color, min(alpha * in.visibility.z, 0.94));
}
