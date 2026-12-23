// 3D depth-tested aerial precipitation streaks & snowflakes in true camera-relative
// airflow with strict cabin interior exclusion.

struct PrecipVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) dist_cam: f32,
};

@vertex
fn vs_precip(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> PrecipVertexOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let quad = corners[vid % 6u];
    let f_id = f32(iid);
    let p_kind = u32(wu.precip_params.x + 0.5);
    let is_snow = p_kind == 3u;
    let is_hail = p_kind == 4u;
    let is_dust = p_kind == 6u;

    let is_rain = !(is_snow || is_hail || is_dust);
    // Rain has depth: every third streak belongs to a farther, fainter curtain.
    let is_curtain = is_rain && iid % 3u == 2u;
    let box_size = select(select(17.0, 29.0, is_snow), 38.0, is_curtain);
    let t = wu.camera_alt_time.y;
    // Seed a sparse 3D field in local horizontal coordinates. Turning the
    // camera then changes the projection, not the direction of gravity.
    // Short staggered lifetimes bound displacement when airspeed changes.
    let life = select(0.68, 1.45, is_snow);
    let clock = t / life + hash11(f_id + 0.33);
    let age = fract(clock);
    let id = vec2<f32>(f_id, floor(clock) % 257.0);
    let seed = vec3<f32>(hash21(id + 2.13), hash21(id + 8.29), hash21(id + 13.11));
    let size = 0.61 + 0.62 * hash21(id + 18.55);
    let fall = select(select(9.1, 1.65, is_snow), 17.5, is_hail) * size;
    let wind = (wu.enu_from_cam * vec4<f32>(wu.wind_cam.xyz, 0.0)).xyz;
    let vel = wind - vec3<f32>(0.0, 0.0, fall);
    var drift = vel * ((age - 0.5) * life);
    if (is_snow) {
        drift += vec3<f32>(sin(t * 2.1 + f_id), cos(t * 1.8 + f_id), 0.0) * 0.23;
    }
    let center = (fract(seed + drift / box_size) - 0.5) * box_size;
    let d_cam = max(length(center), 0.001);
    let ray = center / d_cam;
    let transverse = vel - dot(ray, vel) * ray;
    // Give falling streaks a visible width even edge-on and fast flakes
    // some motion blur. Looking into the flow foreshortens the streaks.
    let across = cross(ray, select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(ray.z) > 0.9));
    let axis = normalize(select(across, transverse, dot(transverse, transverse) > 0.0001));
    let side = cross(ray, axis);
    let solid_width = select(0.017, 0.012, is_hail) * size;
    // Drops are millimetres wide. Hold a soft line just over a pixel, or it breaks into
    // dashes across the pixel grid, and let it fade instead.
    let drop_width = 0.0019 * size;
    let line_width = max(drop_width, d_cam * 0.00115);
    let width = select(solid_width, line_width, is_rain);
    // An eye or a camera gathers light for about a sixtieth of a second, and a drop draws
    // a line as long as its flight in that time. At speed the lines grow into long needles
    // that stream from the point the aircraft flies toward.
    let rain_line = min(length(transverse) * 0.0085, 0.75);
    let blur = select(min(length(transverse) * 0.0009, 0.30), rain_line, is_rain || is_hail);
    let p_enu = center + side * (quad.x * width) + axis * (quad.y * (width + blur));

    let rate_norm = clamp(sqrt(wu.precip_params.y / 25.0), 0.14, 1.0);
    let end_fade = 1.0 - smoothstep(0.39, 0.50, abs(age - 0.5));
    // Keep the cabin dry and fade before a wrap at the edge of the box.
    let fade = end_fade * smoothstep(2.2, 4.5, d_cam)
        * (1.0 - smoothstep(box_size * 0.36, box_size * 0.5, d_cam));
    // The same water spread along a longer line covers less of what lies behind it.
    let line_alpha = 0.50 * size / sqrt(1.0 + rain_line * 5.0);
    let rain_alpha = select(line_alpha, line_alpha * 0.55, is_curtain);
    let base_alpha = select(select(rain_alpha, 0.77 * size, is_snow || is_dust), 0.48 * size, is_hail);

    var v_out: PrecipVertexOut;
    v_out.clip = wu.clip_from_enu * vec4<f32>(p_enu, 1.0);
    v_out.uv = quad;
    v_out.alpha = fade * rate_norm * base_alpha;
    v_out.dist_cam = d_cam;
    return v_out;
}

@fragment
fn fs_precip(v_in: PrecipVertexOut) -> @location(0) vec4<f32> {
    if (wu.precip_params.x < 0.5 || v_in.alpha <= 0.005 || v_in.dist_cam < 2.2) {
        discard;
    }
    if (USE_DEPTH_TEXTURE) {
        let dims = vec2<i32>(textureDimensions(depth_tex));
        let pix = clamp(vec2<i32>(floor(v_in.clip.xy)), vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
        if (v_in.clip.z < load_scene_depth(pix)) {
            discard;
        }
    }
    let r2 = dot(v_in.uv, v_in.uv);
    let p_kind = u32(wu.precip_params.x + 0.5);
    let is_snow = p_kind == 3u;
    if (is_snow && r2 > 1.0) {
        discard;
    }
    let crystal = mix(0.84, 1.0, abs(v_in.uv.x * v_in.uv.y) * 2.2);
    let taper = 1.0 - smoothstep(0.34, 1.0, abs(v_in.uv.y));
    let soft = (1.0 - smoothstep(0.12, 1.0, select(abs(v_in.uv.x), r2, is_snow)))
        * select(taper, crystal, is_snow);
    let daylight = max(wu.sun_dim_flash.w, 0.14);
    let night = wu.windshield_flags.w;
    // Taxi/landing lights illuminate forward snowflakes subtly in night flight.
    let headlight_cone = exp(-v_in.dist_cam * 0.11) * night * 0.42;
    let dust_col = vec3<f32>(0.76, 0.61, 0.42);
    let snow_col = mix(vec3<f32>(0.88, 0.92, 0.98) * daylight, vec3<f32>(0.72, 0.78, 0.86), headlight_cone);
    // A drop shows a small inverted picture of the whole sky, so it takes the tone of the
    // air around it, a little brighter.
    let air_tone = clamp(wu.fog_color_ext.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let rain_col = (air_tone * 1.05 + vec3<f32>(0.10, 0.11, 0.12)) * max(sqrt(daylight), 0.12 + 0.25 * headlight_cone);
    let col = select(select(rain_col, snow_col, is_snow), dust_col * daylight, p_kind == 6u);
    return vec4<f32>(encode_target(col), v_in.alpha * soft);
}
