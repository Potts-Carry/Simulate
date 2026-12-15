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

// Four decks and the eyewall can each have two intervals. The two cell
// shafts extend to the ground, so a ray cannot re-enter a shaft below it.
struct CloudPath {
    ranges: array<vec2<f32>, 12>,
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
    (*path).count++;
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

fn volume_range(rd: vec3<f32>, t_end: f32) -> CloudPath {
    var path: CloudPath;
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        let s = shell_intervals(rd.z, layer.y, layer.z);
        add_range(&path, s.xy, t_end);
        if (s.z < t_end) { add_range(&path, s.zw, t_end); }
    }
    let storm = u_atmo.field.vortex;
    if (storm.x > 0.0) {
        let eye = u_atmo.field.cyclone;
        let outer = cylinder_range(rd.xy, eye.xy, eye.w);
        let shell = shell_intervals(rd.z, storm.w, storm.x);
        let clear = cylinder_range(rd.xy, eye.xy, CLEAR_EYE * eye.z);
        add_range(&path, wall_range(shell.xy, outer, clear), t_end);
        if (shell.z < t_end) { add_range(&path, wall_range(shell.zw, outer, clear), t_end); }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let cylinder = cylinder_range(rd.xy, cell.position.xy, cell.radii.y * 2.0);
        let s = intersect_range(shell_intervals(rd.z, 0.0, cell.position.w).xy, cylinder);
        if (s.x < s.y) { add_range(&path, s, t_end); }
    }
    return path;
}

// Rotate the existing spatial/temporal seed independently in each dimension.
// A phase is always a fraction of the current stratum, never a distance offset.
fn sample_phase(seed: f32, index: u32, stride: f32) -> f32 {
    return fract(seed + f32(index) * stride);
}

fn sun_offset(width: f32, seed: f32, i: u32) -> f32 {
    return width * sample_phase(seed, i, 0.5698403);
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
    if (u_atmo.field.east.w < 2.0 || u_atmo.field.north.w > 0.0 || u_atmo.field.vortex.x > 0.0) {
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

fn light_detail(near: bool, distance: f32) -> f32 {
    if (!near) { return 0.0; }
    return 1.0 - smoothstep(10500.0, 13000.0, distance);
}

struct SunGrid {
    width: f32,
    growth: f32,
    steps: u32,
    extra: f32, // fraction of one additional interval
    detail: f32,
    detailed_steps: u32,
};

// Resolve the first few tens of metres of self-shadow. Shorten the
// intervals inside a deck, fading out the last one before dropping it.
fn sun_grid(high: bool, deck: bool, distance: f32) -> SunGrid {
    let close = select(0.0, 1.0 - smoothstep(110.0, 780.0, distance), deck);
    if (high) {
        let detail = light_detail(distance < 13000.0, distance);
        return SunGrid(mix(36.0, 20.0, detail), mix(2.13, 1.6, close), 6u, detail, detail, 3u);
    }
    let detail = select(0.0, 1.0 - smoothstep(300.0, 700.0, distance), deck);
    return SunGrid(36.0, mix(2.85, 1.8, close), 4u, close, detail, 1u);
}

fn scatter_phase(jitter: vec2<f32>, group: u32) -> f32 {
    // A different rotation from either view lattice, still stratified
    // across the four pixels of a checkerboard block.
    return sample_phase(3.0 * jitter.x + 2.0 * jitter.y, group, 0.381966);
}

fn permute(id: u32) -> u32 {
    let state = id * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// Cranley-Patterson shifts for the ray lattice and the sample within it.
// Permute a pixel index with PCG, then split it into two 16-bit rotations.
fn pixel_shift(pixel: vec2<u32>) -> vec2<f32> {
    // Diagonals are traced together in interleaved mode. Give each pair
    // complementary positions and use a different scramble per 2x2 block.
    let id = (pixel.x >> 1u) + ((pixel.y >> 1u) << 16u);
    let bits = permute(id);
    let base = vec2<f32>(f32(bits & 65535u), f32(bits >> 16u)) / 65536.0;
    let cell = vec2<f32>(pixel & vec2<u32>(1u));
    return base + 0.5 * cell + 0.25 * abs(cell.x - cell.y);
}

fn ray_jitter(pixel: vec2<u32>, frame: f32, staggered: bool) -> vec2<f32> {
    // Complete all four strata of each 2x2 block before rotating again.
    // Frame zero traces both parities. Pair frames 1 and 2, 3 and 4, etc.
    let cycle = select(frame, ceil(0.5 * frame), staggered);
    return fract(pixel_shift(pixel) + cycle * vec2<f32>(0.75487767, 0.56984030));
}

// Coefficients of u, u², u³ and u⁴. Compute once per ray interval.
fn step_curve(entry: f32, length_m: f32, budget: f32, near: f32) -> vec4<f32> {
    // Long intervals seen from afar use u²(2-u) for a unit exit slope.
    let long_span = smoothstep(2000.0, 22000.0, length_m);
    let bias = mix(0.33, 0.91, long_span);
    let cubic = bias * smoothstep(750.0, 3000.0, entry) * long_span;
    let distant = vec4<f32>(1.0 - bias, bias + cubic, -cubic, 0.0);
    // Inside a deck keep samples near 16i + 1.15i² metres, independent
    // of the distance to the horizon. Fit the remainder into the tail.
    let linear = min(16.0 * budget / length_m, 1.0);
    let quadratic = min(1.15 * budget * budget / length_m, 1.0 - linear);
    let close = vec4<f32>(linear, quadratic, 0.0, max(0.0, 1.0 - linear - quadratic));
    return mix(distant, close, near);
}

fn step_fraction(u: f32, curve: vec4<f32>) -> f32 {
    return u * (curve.x + u * (curve.y + u * (curve.z + u * curve.w)));
}

// The surface of a dense cumulus extinguishes light in 33–40 m. Resolve
// nearby wisps more finely and relax the spacing as small features fade.
fn skin_step(t: f32, high: bool) -> f32 {
    let close = mix(17.0, select(54.0, 36.0, high), smoothstep(0.0, 850.0, t));
    let mid = mix(close, select(65.0, 52.0, high), smoothstep(3500.0, 13500.0, t));
    return mid + 145.0 * smoothstep(13000.0, 43000.0, t);
}

// Each interval has one fixed budget for both searches and integration.
// A fractional cell count lets the last cell grow continuously as the
// projected thickness changes. Storm volumes have a longer extinction length.
struct MarchGrid {
    span: vec2<f32>,
    curve: vec4<f32>,
    cells: f32,
    budget: f32,
    high: bool,
    storm_only: bool,
};

fn march_grid(span: vec2<f32>, high: bool, storm_only: bool) -> MarchGrid {
    let length_m = span.y - span.x;
    let budget = min(35.0 + sqrt(length_m * 0.060), 96.0) * select(0.53, 0.95, high);
    let cells = select(0.70, 0.40, storm_only) * budget;
    let near = 1.0 - smoothstep(75.0, 750.0, span.x);
    let curve = step_curve(span.x, length_m, cells, near);
    return MarchGrid(span, curve, cells, budget, high, storm_only);
}

struct MarchCursor {
    t: f32,          // current lower bound, in metres along the ray
    cell: f32,       // coordinate in the coarse grid
    clear: f32,      // never backtrack past the last clear probe or integrated step
    through: f32,    // stay in fine mode through the candidate surface
    scale: f32,      // wider first sample for a tenuous fringe
};

fn march_start(grid: MarchGrid, jitter: vec2<f32>) -> MarchCursor {
    // Shift only the interior boundaries. In a regular cell the effective
    // probe phase is x - 2y. The four pixel rotations then land in four
    // distinct quarters, even after adding the within-cell offset x.
    let shift = fract(-2.0 * jitter.y) - 0.5;
    return MarchCursor(grid.span.x, shift, grid.span.x, grid.span.x, 1.0);
}

struct MarchStep {
    distance: f32,
    end: f32,
    fine: f32,
    cell: f32,
    probe: bool,
    bisect: bool,
};

fn march_step(g: MarchGrid, c: MarchCursor, i: u32, jitter: vec2<f32>) -> MarchStep {
    // As refinement spends the budget, spread the remaining cells over
    // the tail. Even a long translucent shaft reaches the clipped exit.
    let left = max(1.0, g.budget - f32(i));
    let remaining = g.cells - c.cell;
    let stride = max(1.0, remaining / left);
    let f = min(1.0, (c.cell + stride) / g.cells);
    let boundary = mix(g.span.x, g.span.y, step_fraction(f, g.curve));
    // The peak extinction in towers and eyewalls is about a third of
    // that in a deck. Resolve the same optical distance there.
    let fine = skin_step(c.t, g.high) * select(1.0, 3.0, g.storm_only);
    let end = select(min(g.span.y, max(boundary, c.t + fine)), g.span.y, f >= 1.0 || left <= 1.0);
    let spare = left - max(1.0, remaining / 3.0);
    let bisect = c.through - c.t > 2.5 * fine && spare >= 4.0;
    // Even a short exit cell can follow a long gap since the last clear
    // probe. Search that gap before committing any part of the exit.
    let probe = bisect || (c.t >= c.through && end - c.clear > 1.5 * fine && spare >= 3.0);
    let refine = smoothstep(0.0, clamp(remaining, 1.0, 3.0), spare);
    let width = mix(end - c.t, min(c.scale * fine, end - c.t), refine);
    let next = select(min(c.t + width, end), end, probe || spare <= 0.0);
    // A uniformly shifted comb per ray keeps adjacent probes evenly
    // spaced. Use an independent full [0,1) phase for the fine integral.
    let phase = select(jitter.y, jitter.x, probe);
    let midpoint = 0.5 * (c.t + c.through - 0.55 * fine);
    let dist = select(mix(c.t, next, phase), midpoint, bisect);
    return MarchStep(dist, next, fine, select(c.cell, c.cell + stride, next >= end), probe, bisect);
}

fn march_advance(c: MarchCursor, s: MarchStep, sigma: f32) -> MarchCursor {
    if (!s.probe) {
        // Only a detailed sample commits distance. Follow the material
        // until a clear fine step lets the search resume.
        let through = select(c.through, max(c.through, s.end + s.fine), sigma > 0.0);
        return MarchCursor(s.end, s.cell, s.end, through, 1.0);
    }
    if (sigma > 0.0) {
        // Dense hits can be deep in a lobe. Bracket the front with cheap
        // bisections, never revisiting any already integrated material.
        let back = mix(1.0, 11.0, smoothstep(0.001, 0.012, sigma));
        let start = max(c.clear, s.distance - back * s.fine);
        // Target 0.35 optical depths until the first detailed sample.
        // A dense face always starts at the normal skin spacing.
        let scale = clamp(0.35 / max(sigma * s.fine, 0.01), 1.0, 2.75);
        return MarchCursor(start, c.cell, c.clear, s.distance + 0.55 * s.fine, scale);
    }
    if (s.bisect) {
        return MarchCursor(s.distance, c.cell, s.distance, c.through, c.scale);
    }
    return MarchCursor(s.end, s.cell, s.distance, s.end, 1.0);
}

// Sample lighting in visibility space. On Compact, close each bucket
// after a third of the incident light nearby, rising to half at distance.
// This limits distant flanks to two sun marches.
fn scatter_threshold(groups: u32, entry: f32) -> f32 {
    if (groups == 3u) { return mix(1.0 / 3.0, 0.5, smoothstep(90.0, 650.0, entry)); }
    return 1.0 / f32(groups);
}

struct Scatter {
    medium: vec4<f32>,
    distance: f32,
    weight: f32,
};

// Keep a thin, nearby wisp separate from the wall behind it. Do not
// place the representative sample in the clear gap between them.
fn separate_wisp(old: Scatter, d: f32) -> bool {
    return old.weight > 0.0 && old.distance < 420.0 && d - old.distance > 140.0;
}

fn accumulate(old: Scatter, m: vec4<f32>, d: f32, w: f32, phase: f32) -> Scatter {
    let sum = old.weight + w;
    let take = phase * sum < w;
    // A nearby cluster spans many pixels. Use its visibility centroid so
    // individual bright wisps cannot flash with the entire bucket's weight.
    // At distance transition to reservoir sampling of real cloud positions.
    if (d < 1020.0) {
        let share = w / max(sum, 1e-12);
        let f = mix(share, f32(take), smoothstep(440.0, 1020.0, d));
        return Scatter(mix(old.medium, m, f), mix(old.distance, d, f), sum);
    }
    return Scatter(select(old.medium, m, take), select(old.distance, d, take), sum);
}
