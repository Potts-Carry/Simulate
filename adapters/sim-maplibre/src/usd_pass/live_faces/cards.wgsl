// Draws the part of a screen's picture that one live face shows over that face's square of
// the atlas. The target encodes sRGB, so what leaves here is light.

// The face shows this many pixels of the picture, inside a border of so many more.
override TILE_PX: i32;
override BORDER_PX: i32;

@group(0) @binding(0) var picture: texture_2d<f32>;

struct Face {
    @builtin(position) at: vec4<f32>,
    // Column and row on the screen, how often the atlas halves the face, and whether the
    // picture is read as bytes instead of light.
    @location(0) @interpolate(flat) part: vec4<i32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, @builtin(instance_index) part: u32) -> Face {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    let bytes = vec4<u32>(part, part >> 8u, part >> 16u, part >> 24u) & vec4<u32>(0xffu);
    return Face(vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0), vec4<i32>(bytes));
}

fn light_of(encoded: vec3<f32>) -> vec3<f32> {
    let steep = pow((encoded + 0.055) / 1.055, vec3<f32>(2.4));
    return select(steep, encoded / 12.92, encoded <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(face: Face) -> @location(0) vec4<f32> {
    let finer = 1 << u32(face.part.z);
    let side = (TILE_PX + 2 * BORDER_PX) / finer;
    // A face lies on a whole multiple of its side.
    let within = (vec2<i32>(face.at.xy) % side) * finer;
    let first = face.part.xy * TILE_PX + within - BORDER_PX;
    let last = vec2<i32>(textureDimensions(picture)) - 1;
    var light = vec3<f32>(0.0);
    for (var y = 0; y < finer; y++) {
        for (var x = 0; x < finer; x++) {
            // Past the picture's edge its outermost pixels go on.
            let pixel = clamp(first + vec2<i32>(x, y), vec2<i32>(0), last);
            let texel = textureLoad(picture, pixel, 0).rgb;
            if face.part.w == 1 {
                light += light_of(texel);
            } else {
                light += texel;
            }
        }
    }
    return vec4<f32>(light / f32(finer * finer), 1.0);
}
