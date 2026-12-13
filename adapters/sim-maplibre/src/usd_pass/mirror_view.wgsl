// Shared by the capture and water surface passes. All positions are
// relative to the real eye, including the reflecting plane's elevation.
struct MirrorView {
    clip_from_enu: mat4x4<f32>,
    bounds: vec4<f32>,
    axis_level: vec4<f32>,
};
