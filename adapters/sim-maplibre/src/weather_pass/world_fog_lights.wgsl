// Depth-aware Beer-Lambert atmospheric extinction, cloud-base IFR breakout,
// volumetric world composition, and 3D physical runway/approach/PAPI lights.

fn scene_ground_dist_m(ray_dir: vec3<f32>, clip_xy: vec2<f32>) -> vec2<f32> {
    if (!USE_DEPTH_TEXTURE) {
        let horizon = earth_horizon_dist(ray_dir);
        let hit = select(0.0, 1.0, ray_dir.z < -0.0005);
        return vec2<f32>(horizon, hit);
    }
    let dims = vec2<i32>(textureDimensions(depth_tex));
    let pix = clamp(vec2<i32>(floor(clip_xy)), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    let d_val = load_scene_depth(pix);
    if (d_val <= 1.0e-7) {
        return vec2<f32>(120000.0, 0.0);
    }
    let uv = clip_xy / max(wu.viewport_meta.zw, vec2<f32>(1.0, 1.0));
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d_val, 1.0);
    let p_h = wu.inv_view_proj * ndc;
    let t_hit = length(p_h.xyz / max(abs(p_h.w), 1.0e-6));
    return vec2<f32>(clamp(t_hit, 0.05, 120000.0), 1.0);
}

struct WorldVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_world(@builtin(vertex_index) vid: u32) -> WorldVertexOut {
    let pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = pos[vid % 3u];
    var v_out: WorldVertexOut;
    v_out.clip = vec4<f32>(p, 0.5, 1.0);
    v_out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return v_out;
}

fn fog_extinction_and_color(ray_dir: vec3<f32>, dist_m: f32, hit_terrain: f32) -> vec4<f32> {
    let vis = max(wu.fog_color_ext.w, 65.0);
    let sigma_vis = 3.0 / vis;
    let cam_msl = wu.camera_alt_time.x;
    let p_end = ray_dir * min(dist_m, 45000.0);
    let end_msl = local_msl_at(p_end);
    let mid_msl = 0.5 * (cam_msl + end_msl);

    // Surface fog/snow concentrates below ~1,400 m (or cloud base) and clears rapidly aloft.
    let fog_scale_h = max(1400.0, cam_msl + 300.0);
    let alt_atten = mix(exp(-max(mid_msl, 0.0) / fog_scale_h), 1.0, 0.25);
    let clear_sky_fade = select(1.0, smoothstep(-0.08, 0.14, -ray_dir.z), hit_terrain < 0.5 && vis > 25000.0);
    let path_len = select(min(dist_m, 28000.0), dist_m, hit_terrain > 0.5);
    var tau_vis = path_len * sigma_vis * alt_atten * clear_sky_fade;

    // Cloud-base IMC immersion surges cleanly inside the deck and clears sharply below base_m.
    let imc = clamp(wu.precip_params.z, 0.0, 1.0);
    if (imc > 0.01) {
        let sigma_cloud = 0.0065 * imc;
        tau_vis += min(path_len, 1800.0) * sigma_cloud;
    }
    let aod_haze = clamp(wu.windshield_aod.z * 0.000018, 0.0, 0.0003) * min(path_len, 35000.0);
    tau_vis += aod_haze;

    let alpha = clamp(1.0 - exp(-tau_vis), 0.0, 0.96);
    let daylight = clamp(wu.sun_dim_flash.w, 0.0, 1.2);
    let night = wu.windshield_flags.w;
    let sun_dir = normalize(wu.sun_dim_flash.xyz + vec3<f32>(0.0, 0.0, 0.001));
    let sun_glow = pow(max(dot(ray_dir, sun_dir), 0.0), 4.0) * 0.18 * daylight;

    let day_fog = wu.fog_color_ext.rgb * max(daylight, 0.14) + vec3<f32>(sun_glow);
    let night_base = vec3<f32>(0.014, 0.019, 0.030);
    var col = mix(day_fog, night_base, night);

    // Warm airport/runway light bounce on overcast base and nearby night snow fog.
    if (wu.runway_glow.w > 0.01 && night > 0.15) {
        let horiz_d = length(wu.runway_glow.xy);
        let prox = exp(-horiz_d / 3200.0);
        let sky_glow = wu.runway_glow.w * night * prox * 0.065;
        col += vec3<f32>(1.0, 0.72, 0.42) * sky_glow;
    }

    col += vec3<f32>(0.52, 0.66, 0.95) * (wu.wind_cam.w * 0.40);
    return vec4<f32>(col, alpha);
}

@fragment
fn fs_world(v_in: WorldVertexOut) -> @location(0) vec4<f32> {
    let ray_dir = ray_dir_from_uv(v_in.uv);
    let gd = scene_ground_dist_m(ray_dir, v_in.clip.xy);
    let t_ground = gd.x;
    let hit_terrain = gd.y;
    // Strict cabin interior exclusion: never draw world fog/clouds over cockpit geometry (< 2.2 m).
    if (hit_terrain > 0.5 && t_ground < 2.2) {
        discard;
    }

    let clouds = eval_cloud_layers(ray_dir, t_ground, v_in.clip.xy);
    let storms = eval_storm_cells(ray_dir, t_ground, v_in.clip.xy);
    let cane = eval_hurricane_eyewall(ray_dir, t_ground, v_in.clip.xy);

    // Premultiplied front-to-back over composition of clouds -> storms -> hurricane -> Beer-Lambert fog.
    let sc_rgb = storms.rgb + clouds.rgb * (1.0 - storms.a);
    let sc_a = storms.a + clouds.a * (1.0 - storms.a);
    let vol_premul = cane.rgb + sc_rgb * (1.0 - cane.a);
    let vol_a = cane.a + sc_a * (1.0 - cane.a);

    let fog = fog_extinction_and_color(ray_dir, t_ground, hit_terrain);
    let final_premul = fog.rgb * fog.a + vol_premul * (1.0 - fog.a);
    let final_a = clamp(fog.a + vol_a * (1.0 - fog.a), 0.0, 0.99);
    if (final_a <= 0.003) {
        discard;
    }
    let out_rgb = tone_compress(final_premul / max(final_a, 1.0e-4));
    return vec4<f32>(encode_target(out_rgb), final_a);
}

// -----------------------------------------------------------------------------
// Instanced Physical 3D Runway, Approach, REIL, RCLL, TDZL & VGSI Lights
// -----------------------------------------------------------------------------

struct LightInstanceIn {
    @location(0) pos_radius: vec4<f32>,      // xyz=camera-relative ENU (m), w=radius_scale
    @location(1) color_intensity: vec4<f32>, // rgb=linear emission color, w=optical intensity
};

struct LightVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) dist_m: f32,
    @location(3) halo_boost: f32,
    @location(4) intensity: f32,
};

@vertex
fn vs_lights(@builtin(vertex_index) vid: u32, inst: LightInstanceIn) -> LightVertexOut {
    var v_out: LightVertexOut;
    v_out.clip = vec4<f32>(-2.0, -2.0, 0.0, 1.0);
    v_out.uv = vec2<f32>(0.0);
    v_out.color = vec3<f32>(0.0);
    v_out.dist_m = 99999.0;
    v_out.halo_boost = 0.0;
    v_out.intensity = 0.0;

    let intensity = inst.color_intensity.w;
    if (intensity <= 0.0005) {
        return v_out;
    }

    let pos_enu = inst.pos_radius.xyz;
    let radius_scale = max(inst.pos_radius.w, 0.1);
    let dist_m = length(pos_enu);
    if (dist_m > 42000.0) {
        return v_out;
    }

    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let quad = corners[vid % 6u];
    let cam_right = normalize((wu.enu_from_cam * vec4<f32>(1.0, 0.0, 0.0, 0.0)).xyz);
    let cam_up = normalize((wu.enu_from_cam * vec4<f32>(0.0, 1.0, 0.0, 0.0)).xyz);

    let fog_strength = clamp(2500.0 / max(wu.fog_color_ext.w, 150.0) + wu.precip_params.z * 0.8, 0.0, 1.5);
    let world_rad = clamp(dist_m * 0.0085, 0.45, 22.0) * radius_scale * (1.0 + 0.80 * fog_strength);
    let bill_pos = pos_enu + (cam_right * quad.x + cam_up * quad.y) * world_rad;

    v_out.clip = wu.clip_from_enu * vec4<f32>(bill_pos, 1.0);
    v_out.uv = quad;
    v_out.color = inst.color_intensity.rgb;
    v_out.dist_m = dist_m;
    v_out.halo_boost = fog_strength;
    v_out.intensity = intensity;
    return v_out;
}

@fragment
fn fs_lights(v_in: LightVertexOut) -> @location(0) vec4<f32> {
    if (v_in.intensity <= 0.0005) {
        discard;
    }
    let ray_dir = ray_dir_from_uv(v_in.clip.xy / max(wu.viewport_meta.zw, vec2<f32>(1.0, 1.0)));
    let gd = scene_ground_dist_m(ray_dir, v_in.clip.xy);
    // Do not draw ground runway lights over interior cabin pixels (< 2.2 m) or occluded terrain.
    if (gd.y > 0.5 && (gd.x < 2.2 || v_in.dist_m > gd.x + 18.0)) {
        discard;
    }
    let r2 = dot(v_in.uv, v_in.uv);
    if (r2 > 1.0) {
        discard;
    }
    let sigma = 1.9 / max(wu.fog_color_ext.w, 90.0) + 0.0022 * clamp(wu.precip_params.z, 0.0, 1.0);
    let trans = exp(-v_in.dist_m * sigma * 0.55);
    let core = exp(-r2 * 15.0) * (0.50 + 0.50 * trans);
    let halo = exp(-r2 * 2.6) * (0.16 + 0.42 * min(v_in.halo_boost, 1.25)) * (0.35 + 0.65 * trans);
    // Zero hard floor: intensity == 0.0 yields strictly 0.0 alpha and zero visible halo.
    let alpha = clamp((core + halo) * v_in.intensity, 0.0, 0.98);
    if (alpha <= 0.003) {
        discard;
    }
    let col = tone_compress(v_in.color * (0.95 + 1.10 * core * min(v_in.intensity, 1.5)));
    return vec4<f32>(encode_target(col), alpha);
}
