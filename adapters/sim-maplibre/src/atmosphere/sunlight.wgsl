// Rotate the camera-relative frame onto the sun's tangent plane. This
// basis is continuous through the zenith and only needed above the horizon.
// The local depth map spans 768 metres, with reversed depth along the sun.
fn sun_clip(p: vec3<f32>, sun: vec3<f32>) -> vec4<f32> {
    let xy = p.xy - sun.xy * (p.z + dot(sun.xy, p.xy) / max(1.0 + sun.z, 0.01));
    return vec4<f32>(xy / 384.0, 0.5 + dot(p, sun) / 4000.0, 1.0);
}
