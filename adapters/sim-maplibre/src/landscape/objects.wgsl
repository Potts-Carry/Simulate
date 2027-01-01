// Raw foliage albedo and depth. The ordinary terrain pass applies the
// same cloud shadows, atmospheric scattering and wetness as the ground.
@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var leaf_noise: texture_3d<f32>;
@group(0) @binding(2) var wrap_sampler: sampler;

struct Branch {
    @builtin(position) clip: vec4<f32>,
    @location(0) foliage: vec4<f32>,
    @location(1) grade: vec4<f32>,
    @location(2) shape: vec3<f32>,
};

fn branch_position(tip: vec4<f32>, root: vec4<f32>, traits: vec4<f32>) -> vec3<f32> {
    let fir = traits.x < 0.0;
    let a = traits.y;
    let meridian = vec2<f32>(cos(a), sin(a));
    let rotation = mat2x2<f32>(meridian, vec2<f32>(-meridian.y, meridian.x));
    let width = abs(traits.x) * mix(0.62, 1.0, traits.w);
    let height = root.w * mix(0.42, 1.0, traits.w);
    if (tip.w > 2.5) {
        let grain = sin(dot(tip.xyz, vec3<f32>(2.3, 1.7, 2.2)) + a);
        let xy = rotation * (tip.xy * vec2<f32>(1.15, 0.7 + 0.25 * traits.z)) * width;
        let rise = tip.z * (1.0 + 0.23 * grain) + 0.18 * tip.x * sin(a * 2.0);
        return vec3<f32>(xy, height * (rise - (1.0 - traits.w) * 1.53));
    }
    let time = u_atmo.observer_and_time.z;
    let theta = u_atmo.wind_and_post.y;
    let wind = -vec2<f32>(sin(theta), cos(theta));
    let gust = min(0.48, u_atmo.wind_and_post.x * 0.017) * tip.z * tip.z;
    let bend = gust * wind * (0.76 + 0.48 * sin(time * 2.19 + 7.0 * a + tip.z));
    let shape = sin(a * 5.0 + tip.z * 1.9 - rotation[0].x * 2.0);
    let skew = vec2<f32>(1.0 - 0.14 * shape, 1.0 + 0.19 * shape);
    let lean = meridian * tip.z * tip.z * (traits.z - 0.5) * (3.9 - f32(fir) * 2.4);
    let offset = vec3<f32>(rotation * (tip.xy * skew) * width + bend + lean, tip.z * height);
    return offset;
}

// The terrain is a coarser occluder than the rendered DEM. Bias it
// downwards to avoid shadow acne on the illuminated side of a slope.
@vertex
fn vs_relief(@location(0) local: vec3<f32>, @location(1) x: vec3<f32>,
             @location(2) y: vec3<f32>, @location(3) z: vec3<f32>,
             @location(4) offset: vec3<f32>) -> @builtin(position) vec4<f32> {
    let position = mat3x3<f32>(x, y, z) * local + offset;
    return sun_clip(position - vec3<f32>(0.0, 0.0, 1.8), u_atmo.sun_dir_and_vis.xyz);
}

@vertex
fn vs_shadow(@location(0) tip: vec4<f32>, @location(2) root: vec4<f32>,
             @location(3) traits: vec4<f32>) -> @builtin(position) vec4<f32> {
    return sun_clip(root.xyz + branch_position(tip, root, traits), u_atmo.sun_dir_and_vis.xyz);
}

@vertex
fn vs_tree(@location(0) tip: vec4<f32>, @location(1) axis: vec4<f32>,
           @location(2) root: vec4<f32>, @location(3) traits: vec4<f32>) -> Branch {
    let fir = traits.x < 0.0;
    let meridian = vec2<f32>(cos(traits.y), sin(traits.y));
    let rotation = mat2x2<f32>(meridian, vec2<f32>(-meridian.y, meridian.x));
    let offset = branch_position(tip, root, traits);
    let p = root.xyz + offset;
    let coord = offset + traits.z * vec3<f32>(29.3, 81.0, 9.5);
    let aspect = dot(rotation * axis.xy, u_atmo.sun_dir_and_vis.xy);
    return Branch(u_atmo.curr_clip_from_enu * vec4<f32>(p, 1.0),
        vec4<f32>(coord, tip.w), vec4<f32>(tip.z, traits.z, f32(fir), traits.w),
        vec3<f32>(axis.w, axis.z, aspect));
}

fn crown_green(variation: f32, fir: f32) -> vec3<f32> {
    let deciduous = mix(vec3<f32>(0.008,0.038,0.012), vec3<f32>(0.088,0.178,0.029), variation);
    let pine = mix(vec3<f32>(0.011,0.043,0.022),vec3<f32>(0.059,0.135,0.041),variation);
    return mix(deciduous, pine, fir);
}

// Solid, depth-writing geometry. At this scale the mesh carries the
// silhouette and the coarse field carries the variation between lobes.
@fragment
fn fs_distant(in: Branch) -> @location(0) vec4<f32> {
    let coarse = textureSampleLevel(leaf_noise, wrap_sampler, in.foliage.xyz / 10.0, 0.0);
    return vec4<f32>(crown_color(coarse, in.grade, in.shape), 0.0);
}

fn crown_color(coarse: vec4<f32>, grade: vec4<f32>, shape: vec3<f32>) -> vec3<f32> {
    let variation = clamp(grade.y * 0.65 + coarse.r * 0.80, 0.0, 1.0);
    let green = crown_green(variation, grade.z);
    let clump = dot(coarse.gba - vec3<f32>(0.48), vec3<f32>(0.51,0.45,0.28));
    let light = (0.26 + 1.02 * grade.x) * (0.83 + 0.39 * shape.y + 0.25 * shape.z);
    let color = green * clamp(0.76 + 1.55 * clump, 0.28, 1.88) * light;
    let srgb = 1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(srgb, color, TARGET_ENCODES);
}

// Place of a block of distant forest: axes of the globe at the eye, then the offset.
@group(1) @binding(0) var<uniform> block_place: mat4x4<f32>;

// A crown rises while the single trees sink, 1000 to 1580 m away. From 2400 to 3200 m
// three crowns in four sink and the fourth grows wider in their place.
@vertex
fn vs_woods(@location(0) tip: vec4<f32>, @location(1) axis: vec4<f32>,
            @location(2) root: vec4<f32>, @location(3) traits: vec4<f32>) -> Branch {
    let base = (block_place * vec4<f32>(root.xyz, 1.0)).xyz;
    let d = length(base);
    let rise = clamp((d - 1000.0) / 580.0, 0.0, 1.0);
    let thin = smoothstep(2400.0, 3200.0, d);
    let lasting = traits.w > 0.5;
    let size = rise * (2.0 - rise) * (1.0 - smoothstep(4900.0, 6200.0, d))
        * select(1.0 - thin, 1.0, lasting);
    if (size <= 0.0) {
        // Outside of the picture, all corners at one point.
        return Branch(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec4<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0));
    }
    let wide = select(1.0, 1.0 + 0.55 * thin, lasting);
    let grown = vec4<f32>(root.xyz, root.w * size);
    let shape = vec4<f32>(traits.x * size * wide, traits.y, traits.z, 1.0);
    let offset = branch_position(tip, grown, shape);
    let meridian = vec2<f32>(cos(traits.y), sin(traits.y));
    let rotation = mat2x2<f32>(meridian, vec2<f32>(-meridian.y, meridian.x));
    let aspect = dot(rotation * axis.xy, u_atmo.sun_dir_and_vis.xy);
    // Far off, the photograph below carries most of the colour.
    let own = mix(1.0, 0.45, smoothstep(1500.0, 5200.0, d));
    return Branch(u_atmo.curr_clip_from_enu * vec4<f32>(base + offset, 1.0),
        vec4<f32>(offset + traits.z * vec3<f32>(29.3, 81.0, 9.5), own),
        vec4<f32>(tip.z, traits.z, f32(traits.x < 0.0), 1.0),
        vec3<f32>(axis.w, axis.z, aspect));
}

@fragment
fn fs_woods(in: Branch) -> @location(0) vec4<f32> {
    let coarse = textureSampleLevel(leaf_noise, wrap_sampler, in.foliage.xyz / 10.0, 0.0);
    return vec4<f32>(crown_color(coarse, in.grade, in.shape), in.foliage.w);
}

@fragment
fn fs_tree(in: Branch) -> @location(0) vec4<f32> {
    let leaves = in.foliage.w > 0.5;
    let palm = in.foliage.w > 1.5;
    let uvw = in.foliage.xyz;
    let coarse = textureSampleLevel(leaf_noise, wrap_sampler, uvw / 10.0, 0.0);
    let detail = 1.0 - smoothstep(0.12, 0.72, 1.0 / max(in.clip.w * u_atmo.viewport_and_flags.y, 0.01));
    var leaf = 0.0;
    if (detail > 0.0) {
        let fine = textureSampleLevel(leaf_noise, wrap_sampler, uvw / 1.9, 0.0);
        leaf = dot(fine.gba - vec3<f32>(0.48), vec3<f32>(0.62,0.43,0.35)) * detail;
    }
    let clump = dot(coarse.gba - vec3<f32>(0.48), vec3<f32>(0.51,0.45,0.28));
    if (in.foliage.w > 2.5) {
        let hue = mix(vec3<f32>(0.065,0.060,0.059), vec3<f32>(0.29,0.246,0.19), in.grade.y);
        let brightness = (0.61 + 0.42 * in.grade.x) * (0.89 + 0.34 * in.shape.z);
        let stone = hue * max(0.45,1.14 + 1.36 * clump + 1.12 * leaf) * max(0.26,brightness);
        let albedo = 1.055 * pow(stone, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
        return vec4<f32>(select(albedo, stone, TARGET_ENCODES), 0.0);
    }
    let edge = max(0.0, in.shape.x - 0.65);
    var coverage = 0.26 + clump + leaf * 0.79 - edge * 0.69 + 0.10 * (1.0 - detail);
    if (palm) {
        let rachis = 1.0 - abs(in.shape.x);
        let blade = sin((in.shape.y + 0.054 * rachis) * 148.0);
        coverage = rachis - 0.26 + detail * (0.34 * blade + leaf * 0.42);
    }
    if (leaves && coverage < 0.68 * (1.0 - in.grade.w)) { discard; }
    let variation = clamp(in.grade.y * 0.65 + coarse.r * 0.80, 0.0, 1.0);
    let frond = mix(vec3<f32>(0.016,0.065,0.010), vec3<f32>(0.16,0.28,0.046), variation);
    let green = select(crown_green(variation, in.grade.z), frond, palm);
    let flecks = clamp(0.76 + 1.39 * leaf + 1.55 * clump,0.28,1.88);
    let light = (0.26 + 1.02 * in.grade.x) * (0.83 + 0.39 * in.shape.y + 0.25 * in.shape.z);
    let wood = vec3<f32>(0.084,0.056,0.034) * (0.7 + 0.25 * in.shape.z);
    let color = select(wood,green * flecks * light,leaves);
    let srgb = 1.055 * pow(color, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return vec4<f32>(select(srgb, color, TARGET_ENCODES), 0.0);
}
