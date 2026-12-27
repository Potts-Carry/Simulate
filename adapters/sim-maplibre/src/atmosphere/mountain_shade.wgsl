// Sunlight past the mountains around, from tables that hold how high the shade reaches.

// Cells along a side of a table.
const SHADE_CELLS: f32 = 512.0;

// Place in a table. The map's scale grows to the north and its meridians draw together.
fn shade_place(east_north: vec2<f32>, table: vec4<f32>) -> vec2<f32> {
    let k = u_atmo.shade_map.x;
    let e = east_north.x;
    let n = east_north.y;
    let on_map = vec2<f32>(e * (1.0 + k * n), n + 0.5 * k * (n * n - e * e));
    return table.xy + vec2<f32>(on_map.x, -on_map.y) * table.z;
}

// 1 well inside of a table, 0 at its edge and outside.
fn shade_reach(place: vec2<f32>) -> f32 {
    let off = max(abs(place.x - 0.5), abs(place.y - 0.5));
    return 1.0 - smoothstep(0.44, 0.49, off);
}

fn shade_light(place: vec2<f32>, layer: i32, table: vec4<f32>, height: f32) -> f32 {
    let tops = textureSampleLevel(mountain_tops, skyview_sampler, place, layer, 0.0).xy + table.w;
    // The drawn ground is finer than the table. Let a small difference cast no shadow.
    let rough = 0.1 / (SHADE_CELLS * table.z);
    return smoothstep(tops.x - rough, tops.y - 0.25 * rough, height);
}

// Share of the sun that the mountains leave, and how far that answer holds.
fn mountain_light(p: vec3<f32>) -> vec2<f32> {
    if (u_atmo.shade_map.y < 0.5) { return vec2<f32>(1.0, 0.0); }
    let wide_table = u_atmo.shade_tables[0];
    let wide = shade_place(p.xy, wide_table);
    let reach = shade_reach(wide);
    if (reach <= 0.0) { return vec2<f32>(1.0, 0.0); }
    let near_table = u_atmo.shade_tables[1];
    let near = shade_place(p.xy, near_table);
    let share = shade_reach(near);
    let height = u_atmo.observer_and_time.x + p.z
        + dot(p.xy, p.xy) * (0.5 / u_atmo.observer_and_time.y);
    var light = 1.0;
    if (share < 1.0) { light = shade_light(wide, 0, wide_table, height); }
    if (share > 0.0) { light = mix(light, shade_light(near, 1, near_table, height), share); }
    return vec2<f32>(mix(1.0, light, reach), reach);
}
