// Instanced minimalist biological silhouettes (AvianChevron, AquaticFusiform, PredatorDelta).
// Compatible with WebGPU and WebGL2 (GLSL ES 3.00): vertex + instance buffers + uniform buffer only.

struct FlockUniforms {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_forward: vec4<f32>,
    sun_dir: vec4<f32>,
    fog_color: vec4<f32>,
    style_params: vec4<f32>,
    ambient_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: FlockUniforms;

struct VsIn {
    @location(0) local_pos: vec3<f32>,
    @location(1) local_normal: vec3<f32>,
    // x = lateral span (-1..1), y = axial coord (-1..1), z = countershade hint (-1 belly .. +1 dorsal).
    @location(2) part: vec3<f32>,
    @location(3) inst_pos_scale: vec4<f32>,
    @location(4) inst_fwd_bank: vec4<f32>,
    @location(5) inst_up_phase: vec4<f32>,
    @location(6) inst_color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) color_rgba: vec4<f32>,
    @location(3) part: vec3<f32>,
    @location(4) bank_rad: f32,
};

fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let len_sq = dot(v, v);
    if (len_sq > 1e-8) {
        return v * inverseSqrt(len_sq);
    }
    return fallback;
}

fn aces_approx(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_flock(in: VsIn) -> VsOut {
    let body_kind = u.style_params.x;
    let flap_amp = u.style_params.y;
    let phase = in.inst_up_phase.w;
    let bank_rad = in.inst_fwd_bank.w;

    var pos = in.local_pos;
    var nrm = in.local_normal;

    if (body_kind < 0.5) {
        // AvianChevron: curved dihedral wing flap + gentle aerodynamic sweep.
        let abs_span = abs(in.part.x);
        let flap = sin(phase);
        pos.y = pos.y + flap_amp * flap * abs_span * abs_span;
        pos.z = pos.z - 0.07 * flap_amp * max(0.0, -flap) * abs_span;
        let tilt = -flap_amp * flap * 0.9 * in.part.x;
        nrm = safe_normalize(vec3<f32>(nrm.x + tilt * nrm.y, nrm.y, nrm.z), vec3<f32>(0.0, 1.0, 0.0));
    } else if (body_kind < 1.5) {
        // AquaticFusiform: smooth travelling lateral S-wave toward forked caudal fin.
        let tail_env = pow(clamp((0.55 - in.local_pos.z) / 1.72, 0.0, 1.0), 1.75);
        let wave = sin(phase - in.local_pos.z * 4.0);
        let sway = flap_amp * 0.26 * tail_env * wave;
        pos.x = pos.x + sway;
        pos.x = pos.x - 0.025 * flap_amp * sin(phase) * max(in.local_pos.z, 0.0);
        let slope = flap_amp * 0.26 * tail_env * cos(phase - in.local_pos.z * 4.0) * 4.0;
        nrm = safe_normalize(vec3<f32>(nrm.x, nrm.y, nrm.z + slope * nrm.x * 0.5), vec3<f32>(0.0, 1.0, 0.0));
    } else {
        // PredatorDelta: tight poised raptor/pelagic sweep with subtle wingtip flex.
        let abs_span = abs(in.part.x);
        pos.y = pos.y + flap_amp * 0.28 * sin(phase) * abs_span * abs_span;
    }

    let fwd = safe_normalize(in.inst_fwd_bank.xyz, vec3<f32>(0.0, 0.0, 1.0));
    var ref_up = safe_normalize(in.inst_up_phase.xyz, vec3<f32>(0.0, 1.0, 0.0));
    if (abs(dot(fwd, ref_up)) > 0.98) {
        ref_up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(fwd.y) < 0.9);
    }
    let right0 = safe_normalize(cross(ref_up, fwd), vec3<f32>(1.0, 0.0, 0.0));
    let up0 = cross(fwd, right0);

    // Optional explicit roll around forward axis (`bank_rad = 0` when `up` already encodes bank).
    let cb = cos(bank_rad);
    let sb = sin(bank_rad);
    let right = right0 * cb + up0 * sb;
    let up = -right0 * sb + up0 * cb;

    let scale = in.inst_pos_scale.w;
    let world_offset = (right * pos.x + up * pos.y + fwd * pos.z) * scale;
    let world_pos = in.inst_pos_scale.xyz + world_offset;
    let world_normal = safe_normalize(right * nrm.x + up * nrm.y + fwd * nrm.z, up);

    var out: VsOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = world_normal;
    out.world_pos = world_pos;
    out.color_rgba = in.inst_color;
    out.part = in.part;
    out.bank_rad = bank_rad;
    return out;
}

@fragment
fn fs_flock(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    let body_kind = u.style_params.x;
    let rim_strength = u.style_params.z;
    let exposure = u.style_params.w;
    let fog_density = u.sun_dir.w;
    let sun_intensity = u.ambient_color.w;
    let backdrop_mode = u.fog_color.w;

    let n = safe_normalize(
        select(-in.world_normal, in.world_normal, front_facing),
        vec3<f32>(0.0, 1.0, 0.0),
    );
    let dist = length(in.world_pos);
    let view_dir = safe_normalize(-in.world_pos, vec3<f32>(0.0, 0.0, -1.0));
    let sun = safe_normalize(u.sun_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
    let half_vec = safe_normalize(sun + view_dir, vec3<f32>(0.0, 1.0, 0.0));

    let ndotl = max(dot(n, sun), 0.0);
    let ndotv = clamp(abs(dot(n, view_dir)), 0.0, 1.0);
    let fresnel = pow(1.0 - ndotv, 2.4);
    let hemi = n.y * 0.5 + 0.5;
    let back_scatter = pow(max(dot(-view_dir, sun), 0.0), 3.0);

    var lit: vec3<f32>;
    if (body_kind < 0.5) {
        // AvianChevron: dramatic ink-charcoal silhouette with warm sunset sheen and banking shimmer.
        let base = in.color_rgba.rgb * mix(0.65, 1.15, in.part.z * 0.5 + 0.5);
        let diff = base * (u.ambient_color.rgb * mix(0.32, 0.78, hemi) + sun_intensity * vec3<f32>(1.0, 0.72, 0.52) * ndotl * 0.45);
        let spec = pow(max(dot(n, half_vec), 0.0), 32.0) * vec3<f32>(1.0, 0.74, 0.56) * 0.34 * sun_intensity;
        let rim_col = select(
            vec3<f32>(0.55, 0.72, 0.96),
            vec3<f32>(1.0, 0.68, 0.44),
            backdrop_mode < 0.5,
        );
        // Grazing dusk rim lighting + translucent backlit feather glow.
        let rim = rim_col * fresnel * rim_strength * (0.20 + 0.45 * back_scatter + 0.22 * ndotl);
        // Flat wing broadside vs edge-on banking shimmer modulation.
        let shimmer = mix(1.0, 0.76, ndotv) + 0.14 * sin(in.bank_rad * 2.0);
        lit = (diff + spec) * shimmer + rim;
    } else if (body_kind < 1.5) {
        // AquaticFusiform: countershaded teal dorsal + anisotropic liquid-silver flanks.
        let dorsal = in.color_rgba.rgb * vec3<f32>(0.24, 0.55, 0.72);
        let flank = mix(in.color_rgba.rgb, vec3<f32>(0.90, 0.97, 1.0), 0.62);
        let counter_t = smoothstep(-0.35, 0.55, in.part.z);
        let base = mix(flank, dorsal, counter_t);

        let ocean_fill = u.ambient_color.rgb * mix(0.45, 1.25, hemi);
        let sun_col = vec3<f32>(0.68, 0.96, 1.0) * sun_intensity;
        let diff = base * (ocean_fill + sun_col * (ndotl * 0.75 + 0.18 * pow(max(n.y, 0.0), 2.0)));
        // Crisp metallic scale flash catching overhead god-rays.
        let spec_sharp = pow(max(dot(n, half_vec), 0.0), 42.0) * sun_col * 1.45;
        let spec_broad = pow(max(dot(n, half_vec), 0.0), 9.0) * flank * sun_col * 0.42;
        let rim = vec3<f32>(0.42, 0.88, 0.98) * fresnel * rim_strength * (0.35 + 0.65 * max(n.y, 0.0));
        lit = diff + spec_sharp + spec_broad + rim;
    } else {
        // PredatorDelta: commanding obsidian-crimson silhouette with hot ember rim.
        let base = in.color_rgba.rgb;
        let rim_col = select(
            vec3<f32>(1.0, 0.36, 0.22),
            vec3<f32>(1.0, 0.46, 0.24),
            backdrop_mode < 0.5,
        );
        let diff = base * (u.ambient_color.rgb * 0.75 + sun_intensity * vec3<f32>(1.0, 0.72, 0.58) * ndotl * 0.85);
        let spec = pow(max(dot(n, half_vec), 0.0), 24.0) * vec3<f32>(1.0, 0.66, 0.48) * 0.65;
        let rim = rim_col * fresnel * (rim_strength * 1.45);
        lit = diff + spec + rim;
    }

    // Exponential atmospheric / pelagic Beer-Lambert depth fog.
    let fog_t = clamp(1.0 - exp(-dist * fog_density), 0.0, 0.88);
    var fog_col = u.fog_color.rgb;
    if (backdrop_mode > 0.5 && backdrop_mode < 1.5) {
        // Red attenuates faster underwater, leaving distant silhouettes crisp turquoise-navy.
        let absorb = exp(-dist * fog_density * vec3<f32>(1.85, 0.85, 0.55));
        lit = lit * mix(vec3<f32>(1.0), absorb, 0.68);
        fog_col = fog_col * mix(0.65, 1.25, clamp(in.world_pos.y * 0.015 + 0.5, 0.0, 1.0));
    }
    let final_rgb = aces_approx(mix(lit, fog_col, fog_t) * exposure);
    return vec4<f32>(final_rgb, in.color_rgba.a);
}
