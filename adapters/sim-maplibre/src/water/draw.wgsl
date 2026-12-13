// Shared by the near-shore distance pass and surface rendering.
struct WaterDraw {
    clip_from_tile: mat4x4<f32>,
    enu_from_tile: mat4x4<f32>,
    sun: vec4<f32>,
    moon: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    sun_color: vec4<f32>, // w = is_inland_lake (> 0.5)
    weather: vec4<f32>,
    water_opt: vec4<f32>,
    surface: vec4<f32>, // vector radius, 1/planet radius, mean level relative to eye, reserved
};

@group(0) @binding(0) var<uniform> draw: WaterDraw;
