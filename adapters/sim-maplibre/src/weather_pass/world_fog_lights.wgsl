// Depth-aware Beer-Lambert atmospheric extinction, cloud-base IFR breakout,
// volumetric world composition, and 3D physical runway/approach/PAPI lights.

// Reconstruct at the actual depth texel centre, including for a fractional
// lamp projection. At shallow angles even half a pixel spans metres of ground.
fn scene_hit_enu(clip_xy: vec2<f32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(depth_tex));
    let pix = clamp(vec2<i32>(floor(clip_xy)), vec2<i32>(0), dims - 1);
    let depth = load_scene_depth(pix);
    if (depth <= 1.0e-7) {
        return vec4<f32>(0.0);
    }
    let uv = (vec2<f32>(pix) + 0.5) / max(wu.viewport_meta.zw, vec2<f32>(1.0));
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let p = wu.inv_view_proj * ndc;
    return vec4<f32>(p.xyz / max(abs(p.w), 1.0e-6), 1.0);
}

fn scene_ground_dist_m(ray_dir: vec3<f32>, clip_xy: vec2<f32>) -> vec2<f32> {
    if (!USE_DEPTH_TEXTURE) {
        let horizon = earth_horizon_dist(ray_dir);
        return vec2<f32>(horizon, select(0.0, 1.0, ray_dir.z < -0.0005));
    }
    let hit = scene_hit_enu(clip_xy);
    return vec2<f32>(select(120000.0, clamp(length(hit.xyz), 0.05, 120000.0), hit.w > 0.0), hit.w);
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

// Drawn after the HDR atmosphere. Alpha holds the transmittance to the
// first opaque surface. Slots without a cloud pass bind a clear column.
@group(0) @binding(1) var light_sampler: sampler;
@group(2) @binding(3) var light_clouds: texture_2d<f32>;

struct LightInstanceIn {
    @location(0) pos_radius: vec4<f32>,      // camera-relative ENU and lens radius (m)
    @location(1) color_intensity: vec4<f32>, // linear RGB and optical intensity
    @location(2) spacing: vec4<f32>,         // across/along pitch, VGSI index and inboard gap
};

struct LightVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) center_px: vec3<f32>, // xy screen centre, z radians per pixel
    @location(1) @interpolate(flat) lamp: vec4<f32>, // ENU and range
    @location(2) @interpolate(flat) color: vec3<f32>,
    @location(3) @interpolate(flat) optics: vec4<f32>, // aperture, extent, energy, fog
    @location(4) uv: vec2<f32>,
};

// Differential of the perspective divide at the emitter, in pixels per metre.
fn projected_step(center: vec4<f32>, axis: vec3<f32>) -> vec2<f32> {
    let d = wu.clip_from_enu * vec4<f32>(axis, 0.0);
    return (d.xy - center.xy * (d.w / center.w)) * (0.5 * wu.viewport_meta.zw / center.w);
}

// Unresolved rows put several emitters into one pixel. Limit their combined
// brightness continuously as projected pitch shrinks below one pixel.
fn row_weight(step_px: f32, pitch_m: f32) -> f32 {
    return select(1.0, min(1.0, step_px * pitch_m * 0.80), pitch_m > 0.0);
}

fn lamp_layout(center: vec4<f32>, spacing: vec4<f32>, range_m: f32) -> vec3<f32> {
    let axis = wu.runway_axis;
    let across = projected_step(center, vec3<f32>(axis.y, -axis.x, 0.0));
    let across_px = length(across);
    if (spacing.w > 0.0) {
        // On the pilot display only, keep an unresolved indicator row readable.
        // Anchor at the inboard unit and expand outwards along the projected bar.
        // The physical centre always drives the beam and the line-of-sight test.
        let gap = max(0.0, 3.1 - across_px * spacing.w);
        let extra = max(0.0, 3.25 - across_px * abs(spacing.x)) * spacing.z;
        let pilot = axis.w * (1.0 - smoothstep(6000.0, 8500.0, range_m));
        let shift = (gap + extra) * pilot * sign(spacing.x);
        return vec3<f32>(across * (shift / max(across_px, 1e-5)), 1.0);
    }
    let along = projected_step(center, axis.xyz);
    let weight = row_weight(across_px, spacing.x) * row_weight(length(along), spacing.y);
    return vec3<f32>(0.0, 0.0, weight);
}

@vertex
fn vs_lights(@builtin(vertex_index) vid: u32, inst: LightInstanceIn) -> LightVertexOut {
    var out: LightVertexOut;
    out.clip = vec4<f32>(-2.0, -2.0, 0.0, 1.0);
    let intensity = inst.color_intensity.w;
    let pos = inst.pos_radius.xyz;
    let center = wu.clip_from_enu * vec4<f32>(pos, 1.0);
    let dist = length(pos);
    if (intensity <= 0.0 || center.w <= 0.0 || dist > 42000.0) {
        return out;
    }

    let quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    )[vid % 6u];
    let pattern = lamp_layout(center, inst.spacing, dist);
    let pixels_per_m = length(projected_step(center, wu.enu_from_cam[1].xyz));
    let hot = smoothstep(0.65, 2.0, intensity);
    let core_px = max(inst.pos_radius.w * pixels_per_m, 0.65 + 0.14 * hot);
    let night = wu.windshield_flags.w;
    let visibility = max(wu.fog_color_ext.w, 50.0);
    let immersion = clamp(wu.precip_params.z, 0.0, 1.0);
    let tau = dist * (3.912 / visibility);
    let fog = (1.0 - exp(-tau)) * max(immersion, 1.0 - smoothstep(1500.0, 16000.0, visibility));
    let extent = core_px + 2.5 + night * (1.0 + hot) + 8.0 * fog;
    let range_scale = dist / 4000.0;
    let energy = intensity * pattern.z * inverseSqrt(1.0 + range_scale * range_scale);

    // Rasterize in a small linear attachment. The centre and all depth lookups
    // stay in full viewport coordinates, even with an asymmetric projection.
    let screen = (center.xy / center.w * vec2<f32>(0.5, -0.5) + 0.5) * wu.viewport_meta.zw;
    let pixel = screen + (pattern.xy + quad * extent) * vec2<f32>(1.0, -1.0);
    let ndc = (pixel - wu.light_rect.xy) / wu.light_rect.zw * 2.0 - 1.0;
    out.clip = vec4<f32>(ndc.x * center.w, -ndc.y * center.w, center.zw);
    out.center_px = vec3<f32>(screen, 1.0 / max(1.0, pixels_per_m * dist));
    out.lamp = vec4<f32>(pos, dist);
    out.color = inst.color_intensity.rgb;
    out.optics = vec4<f32>(core_px, extent, energy, fog);
    out.uv = quad;
    return out;
}

// Compare relief above the graded plane through the lens, not the raw range
// difference. A lower halo pixel can hit perfectly level pavement 100 m early.
// Allow for terrain quantization and the nearest MSAA sub-sample. A cabin
// sample is always opaque, regardless of the slope or depth of the lamp.
fn lamp_visibility(lamp: vec4<f32>, pixel: vec2<f32>, angle: f32, center: bool) -> f32 {
    let hit = scene_hit_enu(pixel);
    if (hit.w == 0.0) { return 1.0; }
    let range = length(hit.xyz);
    if (range < 2.2) { return 0.0; }
    if (range >= lamp.w) { return 1.0; }
    // A blocked sightline can be nearly horizontal on the ground. This
    // range test is safe only at the physical centre, never across the halo.
    let fraction = range / lamp.w;
    if (center && fraction < 0.65) { return 0.0; }
    let axis = wu.runway_axis;
    let normal = vec3<f32>(-axis.xy * axis.z, 1.0);
    let delta = hit.xyz - lamp.xyz;
    let relief = dot(delta, normal);
    let footprint = range * angle;
    let near = smoothstep(8.0, 60.0, range);
    var margin = mix(0.04, 0.45, near) + min(4.0, 0.48 * footprint);
    if (!center) {
        // Allow the pavement to change grade and the shoulder to rise across
        // the footprint. This allowance vanishes for intervening objects.
        let along = abs(dot(delta.xy, axis.xy));
        let across = abs(dot(delta.xy, vec2<f32>(axis.y, -axis.x)));
        margin += min(2.0, 0.02 * along + 0.12 * across) * smoothstep(0.50, 0.90, fraction);
    }
    return 1.0 - smoothstep(margin, margin + mix(0.15, 0.45, near), relief);
}

// Unit-radius support with zero value and slope at the boundary. Only the
// glare grows in poor visibility. The focused image keeps its lens diameter.
fn light_radiance(uv: vec2<f32>, color: vec3<f32>, optics: vec4<f32>) -> vec3<f32> {
    let px = uv * optics.y;
    let r = length(px);
    let core = 1.0 - smoothstep(optics.x - 0.52, optics.x + 0.52, r);
    let window = 1.0 - smoothstep(max(optics.x, 0.36 * optics.y), optics.y, r);
    let night = wu.windshield_flags.w;
    let fog = optics.w;
    let d = max(0.0, r - optics.x + 0.65) / (0.70 + fog * 1.60);
    let corona = (0.043 + 0.022 * night + 0.19 * fog) / (1.0 + d * d);
    let peak = smoothstep(0.85, 2.35, optics.z);
    let axis = min(abs(px.x), abs(px.y));
    let glare = 0.020 * night * peak / ((1.0 + 12.0 * axis * axis) * (1.0 + r * r));
    let warm = vec3<f32>(1.0, 0.93, 0.80);
    let lens = mix(color, warm, 0.032 * peak * core * core);
    return optics.z * window * (lens * core + color * (corona + glare));
}

// Foreground holes carry an out-of-range history tag. The full
// resolution depth test has already established line of sight.
// Surface haze attenuates the remaining beam once, without a halo floor.
fn light_transmittance(column: f32, distance_m: f32, visibility_m: f32) -> f32 {
    let sigma = 3.912 / max(visibility_m, 65.0);
    return min(1.0, column) * exp(-distance_m * sigma);
}

@fragment
fn fs_lights(v_in: LightVertexOut) -> @location(0) vec4<f32> {
    if (v_in.optics.z <= 0.0 || dot(v_in.uv, v_in.uv) >= 1.0) {
        discard;
    }
    var visibility = 1.0;
    if (USE_DEPTH_TEXTURE) {
        let angle = v_in.center_px.z;
        let center = lamp_visibility(v_in.lamp, v_in.center_px.xy, angle, true);
        if (center <= 0.0) { discard; }
        let foreground = lamp_visibility(v_in.lamp, v_in.clip.xy + wu.light_rect.xy, angle, false);
        if (foreground <= 0.0) { discard; }
        visibility = min(center, foreground);
    }
    // Follow the physical emitter, even when a PAPI cue is widened or
    // the halo crosses into a clear neighbouring column.
    let uv = v_in.center_px.xy / max(wu.viewport_meta.zw, vec2<f32>(1.0));
    let column = textureSampleLevel(light_clouds, light_sampler, uv, 0.0).a;
    let trans = light_transmittance(column, v_in.lamp.w, wu.fog_color_ext.w);
    let light = light_radiance(v_in.uv, v_in.color, v_in.optics);
    return vec4<f32>(light * visibility * trans, 0.0);
}
