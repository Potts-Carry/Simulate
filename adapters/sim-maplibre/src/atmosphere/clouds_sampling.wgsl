// Ordered cloud intervals, sampling phases and adaptive step placement.

// Solve t² + 2bt + c = 0 using the measured altitude directly. At Earth
// radius, reconstructing it from radius + altitude quantizes it to 0.5 m.
// Use the product of the roots for the short distance to a nearby surface.
fn ray_shell(alt: f32, rd_z: f32, radius: f32, height: f32) -> vec2<f32> {
    let b = (radius + alt) * rd_z;
    let c = (alt - height) * (2.0 * radius + alt + height);
    let d = b * b - c;
    if (d < 0.0) { return vec2<f32>(-1.0); }
    let s = sqrt(d);
    let far = -b - select(-s, s, b >= 0.0);
    let near = c / select(far, 1.0, far == 0.0);
    return vec2<f32>(min(near, far), max(near, far));
}

// The lower surface can split a ray into two visible intervals. When
// skimming the base, omitting the far one makes an entire row of clouds
// pop into view as the lower intersection passes behind the observer.
fn shell_intervals(rd_z: f32, base: f32, top: f32) -> vec4<f32> {
    let alt = u_atmo.observer_and_time.x;
    let radius = u_atmo.observer_and_time.y;
    let upper = ray_shell(alt, rd_z, radius, top);
    let miss = vec2<f32>(1e9, -1.0);
    if (upper.y < 0.0) { return vec4<f32>(miss, miss); }
    let lower = ray_shell(alt, rd_z, radius, base);
    if (alt < base) {
        return vec4<f32>(max(0.0, lower.y), upper.y, miss);
    }
    let entry = max(upper.x, 0.0);
    if (rd_z < 0.0 && lower.x >= 0.0) {
        return vec4<f32>(entry, lower.x, lower.y, upper.y);
    }
    return vec4<f32>(entry, upper.y, miss);
}

// Four decks, the eye layer and the wall can each have two intervals. Cell
// shafts extend to the ground, so a ray cannot re-enter a shaft below it.
struct CloudPath {
    ranges: array<vec2<f32>, 14>,
    count: u32,
};

fn add_range(path: ptr<function, CloudPath>, span: vec2<f32>, limit: f32) {
    let s = vec2<f32>(span.x, min(span.y, limit));
    if (s.x >= s.y) { return; }
    var i = (*path).count;
    while (i > 0u) {
        let prev = (*path).ranges[i - 1u];
        if (prev.x <= s.x) { break; }
        (*path).ranges[i] = prev;
        i -= 1u;
    }
    (*path).ranges[i] = s;
    (*path).count += 1u;
}

// Intersect the infinite line with a vertical cylinder before clipping
// against the forward height interval. If the observer is inside and
// looking away, the closest point lies behind it but the exit is ahead.
fn cylinder_range(dir: vec2<f32>, center: vec2<f32>, radius: f32) -> vec2<f32> {
    let horizontal_sq = dot(dir, dir);
    let miss = vec2<f32>(1e9, -1.0);
    if (horizontal_sq < 1e-6) {
        return select(miss, vec2<f32>(-1e9, 1e9), dot(center, center) <= radius * radius);
    }
    let t = dot(center, dir) / horizontal_sq;
    let delta = center - dir * t;
    let chord_sq = radius * radius - dot(delta, delta);
    if (chord_sq <= 0.0) { return miss; }
    let range = sqrt(chord_sq / horizontal_sq);
    return vec2<f32>(t - range, t + range);
}

fn intersect_range(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(max(a.x, b.x), min(a.y, b.y));
}

fn wall_range(shell: vec2<f32>, outer: vec2<f32>, clear: vec2<f32>) -> vec2<f32> {
    var s = intersect_range(shell, outer);
    // Skip the eye only when this segment starts inside it. A nearer
    // wall on a ray passing through the centre must remain visible.
    if (clear.x <= s.x) { s.x = max(s.x, clear.y); }
    return s;
}

// Storms reach high enough to stand above the horizon far beyond the last visible deck.
// The weather rig drops them before this distance.
const STORM_SIGHT_M: f32 = 480000.0;

// Distance to the sea along a ray. Without it, a ray below the horizon would leave the
// planet on the far side and meet the clouds there wherever no terrain is drawn.
fn sea_distance(rd_z: f32) -> f32 {
    let alt = u_atmo.observer_and_time.x;
    if (alt <= 1.0 || rd_z >= 0.0) { return 1e9; }
    let near = ray_shell(alt, rd_z, u_atmo.observer_and_time.y, 0.0).x;
    return select(1e9, near, near > 0.0);
}

// Decks fade into haze and end at `deck_end`. Storms continue to `t_end`.
fn volume_range(rd: vec3<f32>, t_end: f32, deck_end: f32) -> CloudPath {
    var path: CloudPath;
    let deck_limit = min(t_end, deck_end);
    for (var i = 0u; i < deck_count(); i++) {
        let layer = u_atmo.field.decks[i];
        let s = shell_intervals(rd.z, layer.y, layer.z);
        add_range(&path, s.xy, deck_limit);
        if (s.z < deck_limit) { add_range(&path, s.zw, deck_limit); }
    }
    if (SINGLE_DECK) { return path; }
    let storm = u_atmo.field.vortex;
    if (storm.x > 0.0) {
        let eye = u_atmo.field.cyclone;
        let low = u_atmo.field.eye_cloud;
        if (low.x > 0.0) {
            let core = cylinder_range(rd.xy, eye.xy, EYE_MIX_END * eye.z);
            let layer = shell_intervals(rd.z, low.y, low.z);
            add_range(&path, intersect_range(layer.xy, core), t_end);
            if (layer.z < t_end) { add_range(&path, intersect_range(layer.zw, core), t_end); }
        }
        let outer = cylinder_range(rd.xy, eye.xy, eye.w);
        let shell = shell_intervals(rd.z, storm.w, storm.x);
        let clear = cylinder_range(rd.xy, eye.xy, CLEAR_EYE * eye.z);
        add_range(&path, wall_range(shell.xy, outer, clear), t_end);
        if (shell.z < t_end) { add_range(&path, wall_range(shell.zw, outer, clear), t_end); }
    }
    for (var i = 0u; i < cell_count(); i++) {
        let cell = u_atmo.field.cells[i];
        let cylinder = cylinder_range(rd.xy, cell.position.xy, cell.radii.y * 2.0);
        let s = intersect_range(shell_intervals(rd.z, 0.0, cell.position.w).xy, cylinder);
        if (s.x < s.y) { add_range(&path, s, t_end); }
    }
    return path;
}

// Solve the quadratic in cloud_height along the sun ray. Only remove
// empty air, up to about one additional High light march.
fn clear_gap(dh: vec2<f32>, rise: f32, curvature: f32) -> vec2<f32> {
    if (dh.x >= dh.y || rise <= 0.0) { return vec2<f32>(0.0); }
    let t = 2.0 * dh / (rise + sqrt(rise * rise + curvature * dh));
    return vec2<f32>(t.x, min(3500.0, t.y - t.x));
}

// The last light sample above a low ceiling can otherwise land entirely
// between two decks. A shaft, tower or eyewall can occupy that gap.
fn sun_gap(p: vec3<f32>, sun: vec3<f32>) -> vec2<f32> {
    if (deck_count() < 2u || cell_count() > 0u || u_atmo.field.vortex.x > 0.0) {
        return vec2<f32>(0.0);
    }
    let h = cloud_height(p);
    var top = h;
    var base = 1e9;
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let deck = u_atmo.field.decks[i];
        if (deck.y <= h) { top = max(top, deck.z); }
        else { base = min(base, deck.y); }
    }
    if (base == 1e9) { return vec2<f32>(0.0); }
    let radius = u_atmo.observer_and_time.y;
    let rise = sun.z + dot(p.xy, sun.xy) / radius;
    let curvature = 2.0 * dot(sun.xy, sun.xy) / radius;
    return clear_gap(vec2<f32>(top, base) - h, rise, curvature);
}

// Rotate the existing spatial/temporal seed independently in each dimension.
// A phase is always a fraction of the current stratum, never a distance offset.
fn sample_phase(seed: f32, index: u32, stride: f32) -> f32 {
    return fract(seed + f32(index) * stride);
}

fn light_detail(near: bool, distance: f32) -> f32 {
    if (!near) { return 0.0; }
    return 1.0 - smoothstep(10500.0, 13000.0, distance);
}

// Coefficients of u, u², u³ and u⁶. Compute once per ray interval.
fn step_curve(entry: f32, length_m: f32, budget: f32, near: f32) -> vec4<f32> {
    // Long intervals seen from afar use u²(2-u) for a unit exit slope.
    let long_span = smoothstep(2000.0, 22000.0, length_m);
    let bias = mix(0.33, 0.91, long_span);
    let cubic = bias * smoothstep(750.0, 3000.0, entry) * long_span;
    let distant = vec4<f32>(1.0 - bias, bias + cubic, -cubic, 0.0);
    // Inside a deck keep samples near 16i + 1.15i² metres, independent
    // of the distance to the horizon. The sixth-power tail keeps changes
    // in the distant shell exit from sweeping bands through nearby wisps.
    let linear = min(16.0 * budget / length_m, 1.0);
    let quadratic = min(1.15 * budget * budget / length_m, 1.0 - linear);
    let close = vec4<f32>(linear, quadratic, 0.0, max(0.0, 1.0 - linear - quadratic));
    return mix(distant, close, near);
}

fn step_fraction(u: f32, curve: vec4<f32>) -> f32 {
    let cube = u * u * u;
    return u * (curve.x + u * (curve.y + u * curve.z)) + curve.w * cube * cube;
}

// Evaluate the derivative on the undithered grid to keep the detail cutoff
// independent of the stochastic segment boundaries.
fn step_slope(u: f32, curve: vec4<f32>) -> f32 {
    let square = u * u;
    return curve.x + u * (2.0 * curve.y + u * 3.0 * curve.z)
        + 6.0 * curve.w * square * square * u;
}

// Fade in after the first few shared near-eye samples. Fade back out
// over the fractional last step to keep both ends of the interval fixed.
fn shifted_boundary(f: f32, budget: f32, offset: f32, distance_m: f32) -> f32 {
    let tail = smoothstep(0.0, 1.0, (1.0 - f) * budget);
    return f + offset * tail * smoothstep(80.0, 490.0, distance_m);
}

// An odd multiplier keeps the four axial neighbours one quarter apart.
// Add the bit-reversed pair index so every pixel also visits all eight
// strata on its eight primary frames, regardless of checkerboard parity.
fn phase_index(pixel: vec2<u32>, cycle: u32) -> u32 {
    let multiplier = 1u + (cycle & 4u) + ((cycle & 8u) >> 2u);
    let stratum = ((cycle & 2u) << 1u) | ((cycle & 4u) >> 1u) | ((cycle & 8u) >> 3u);
    return ((pixel.x + 3u * pixel.y) * multiplier + stratum) & 7u;
}

// The first phase staggers the sub-step and light probes. The second
// translates the entire ray lattice. A shared PCG scramble per 2x2 block
// breaks up repetition without reintroducing independent noisy rays.
fn pixel_shift(pixel: vec2<u32>, interleaved: bool) -> vec2<f32> {
    let id = (pixel.x >> 1u) + ((pixel.y >> 1u) << 16u);
    let state = id * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    let bits = (word >> 22u) ^ word;
    let base = vec2<f32>(f32(bits & 65535u), f32(bits >> 16u)) / 65536.0;
    let cell = vec2<f32>(pixel & vec2<u32>(1u));
    let diagonal = 0.25 * abs(cell.x - cell.y);
    let residual = base.x + 0.5 * cell.x + diagonal;
    // With all four rays available (including on a camera cut), use
    // one stratum per pixel within the 2x2 block. Independently rotate
    // the blocks to avoid a visible repeating lattice in a single frame.
    if (!interleaved) {
        return vec2<f32>(residual, base.y + 0.5 * cell.y + diagonal);
    }
    // Rotate the offset within an eighth only after a full sweep.
    // Per-frame rotation would undo the balance between neighbours.
    let cycle = u32(u_atmo.field.origin.w);
    let eighth = phase_index(pixel, cycle);
    let fine = fract(base.y + f32(cycle >> 4u) * 0.61803399);
    return vec2<f32>(residual, 0.125 * (f32(eighth) + fine));
}

fn march_budget(span: vec2<f32>) -> f32 {
    let length_m = span.y - span.x;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    // A fractional budget grows a short final step continuously instead
    // of moving the entire sampling grid whenever the count changes.
    // The eyewall has a long, clear approach. Resolve its dense face
    // with optical substeps instead of filling that approach with probes.
    let isolated = !SINGLE_DECK && u_atmo.field.vortex.x > 0.0 && u_atmo.field.east.w == 0.0
        && u_atmo.field.north.w == 0.0;
    let rate = select(1.0, 1.0 - 0.24 * smoothstep(0.0, 2050.0, span.x), isolated && high);
    return min(35.0 + sqrt(length_m * 0.060), 96.0) * select(0.56, rate, high);
}

// Upper ice has a longer mean free path than liquid cloud. At range,
// fade out subdivision once the projected footprint exceeds the detail.
fn refinement_peak(p: vec3<f32>, pixel: f32, air: f32) -> f32 {
    let peaks = u_atmo.field.extinction;
    let deck = max(max(peaks.x, peaks.y), max(peaks.z, peaks.w));
    let clear = 1.0 - smoothstep(0.8, 2.1, air);
    if (SINGLE_DECK) { return deck * clear; }
    // A coarse step ends deep inside a distant tower, where it is dark. Keep looking for its
    // lit face until the whole tower is only a few pixels wide.
    var tower = 0.0;
    for (var i = 0u; i < cell_count(); i++) {
        let cell = u_atmo.field.cells[i];
        if (distance(p.xy, cell.position.xy) < 1.5 * cell.radii.y) {
            tower = CELL_EXTINCTION * (1.0 - smoothstep(110.0, 320.0, pixel))
                * (1.0 - smoothstep(1.6, 3.4, air));
        }
    }
    var storm = 0.0;
    let vortex = u_atmo.field.vortex;
    if (vortex.x > 0.0) {
        let z = cloud_height(p);
        let h = (z - vortex.w) / max(1.0, vortex.x - vortex.w);
        storm = max(storm, vortex.y * eyewall_extinction(h));
        let low = u_atmo.field.eye_cloud;
        let eye = u_atmo.field.cyclone;
        if (low.x > 0.0 && z > low.y && z < low.z && distance(eye.xy, p.xy) < EYE_MIX_END * eye.z) {
            storm = max(storm, low.w * condensate((z - low.y) / (low.z - low.y)));
        }
    }
    return max(tower, clear * max(deck, storm * (1.0 - smoothstep(30.0, 87.0, pixel))));
}
