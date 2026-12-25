// Compute probes appended to the in-flight ray marcher for GPU tests.
@group(0) @binding(12) var<storage, read_write> measured: array<vec4<f32>, 36>;

fn probe_optics() {
    // The noise volume contains ones, so removing unresolved bands
    // monotonically decreases the perturbation on the test boundary.
    let q = vec3<f32>(0.0);
    measured[15] = vec4<f32>(erode(q, 0.5, 0.0), erode(q, 0.5, 40.0),
        erode(q, 0.5, 120.0), erode(q, 0.5, 235.0));
    let dense = vec2<f32>(1.0, 0.5);
    let centre = volume_sample(vec3<f32>(0.0, 0.0, 2850.0), 0.0, 1.0);
    let band = density_band(0.0, true);
    measured[16] = vec4<f32>(centre.x,
        deck_extinction(0.05, 0.5, dense, band), deck_extinction(0.025, 0.5, dense, band),
        deck_extinction(0.05, 0.8, dense, band));
    measured[17] = vec4<f32>(deck_extinction(0.05, 0.0, vec2<f32>(1.0, 0.0), band),
        deck_extinction(0.05, 1.0, vec2<f32>(1.0, 1.0), band),
        deck_extinction(0.05, 0.5, vec2<f32>(-0.25, 0.5), density_band(130.0, true)),
        deck_extinction(0.0, 0.5, dense, band));
    let fog = vec4<f32>(0.0, 0.3, 3.912 / 400.0, 0.0);
    let bank = vec4<f32>(1.0, 35.0, 450.0, 0.0);
    let deep = vec4<f32>(1.0, 550.0, 2800.0, 0.0);
    measured[20] = vec4<f32>(eye_haze(25.0, bank, fog), eye_haze(850.0, bank, fog),
        eye_haze(850.0, bank, vec4<f32>(fog.xyz, 0.7)), eye_haze(3300.0, deep, fog));
    let curve = step_curve(0.0, 92000.0, 96.0, 1.0);
    let du = 0.0005;
    let x = 0.73;
    let slope = (step_fraction(x + du, curve) - step_fraction(x - du, curve)) / (2.0 * du);
    measured[21] = vec4<f32>(step_slope(x, curve), slope, step_slope(0.0, curve),
        92000.0 * step_fraction(12.0 / 96.0, curve));
    let zenith = vec3<f32>(0.0, 0.0, 1.0);
    let filled = CloudProbe(centre, 1.0, 0.0);
    let front = optical_step(zenith, 120.0, 2830.0, 2620.0, 420.0, filled, 21.0);
    let clear = optical_step(zenith, 120.0, 3650.0, 3500.0, 300.0, filled, 15.0);
    let thin = optical_step(zenith, 10.0, 2850.0, 2840.0, 20.0, filled, 1.0);
    measured[22] = vec4<f32>(front.opacity, front.distance_m, clear.opacity,
        thin.opacity - (1.0 - exp(-20.0 * centre.x)));
    let mid = optical_step(zenith, 40.0, 2850.0, 2785.0, 130.0, filled, 6.5);
    let blend = optical_step(zenith, 40.0, 2850.0, 2785.0, 130.0, filled, 2.3);
    measured[24] = vec4<f32>(thin.width_m, blend.width_m, front.width_m, blend.distance_m);
    measured[27] = vec4<f32>(mid.width_m, mid.distance_m, mid.opacity, blend.opacity);
    // A clear midpoint can straddle a dense tuft. The widened test
    // controls how much of the resolved integral reaches the camera.
    let boundary = density_band(4.0, true).x;
    for (var i = 0u; i < 3u; i++) {
        let support = refinement_support(boundary - 0.06 + 0.03 * f32(i), boundary, 0.06);
        let missed = CloudProbe(vec4<f32>(0.0), support, 0.0);
        measured[29][i] = optical_step(zenith, 40.0, 2850.0, 2785.0, 130.0, missed, 6.5).opacity;
    }
    measured[29].w = refinement_support(boundary, boundary, 0.0);
    let budget = 52.1;
    let last = 52.0 / budget;
    let shift = 0.5 / budget;
    measured[18] = vec4<f32>(shifted_boundary(0.5, budget, shift, 5.0),
        shifted_boundary(last, budget, shift, 3000.0),
        shifted_boundary(1.0, budget, -shift, 3000.0),
        shifted_boundary(0.5, budget, shift, 3000.0) - shifted_boundary(0.5, budget, -shift, 3000.0));
}

fn probe_eye() {
    // Stay inside the eye but clear of the neighbouring anvil. The
    // uniform overhead deck shadows both receivers by the same amount.
    let p = vec3<f32>(10000.0, 0.0, -6400.0);
    let sun = vec3<f32>(0.0, 0.0, 1.0);
    measured[25] = vec4<f32>(eye_cloud_sample(p, 1000.0, 8.0, 0.0).x,
        eye_cloud_sample(p, 2600.0, 8.0, 0.0).x,
        eye_cloud_sample(vec3<f32>(24000.0, 0.0, 0.0), 1000.0, 8.0, 0.0).x,
        field_shadow(p, sun) / field_shadow(p + 2600.0 * sun, sun));
    let rim = vec2<f32>(0.12, 0.6);
    let edge = vec2<f32>(0.016, 0.6);
    let convective = density_band(4.0, true);
    let sheet = density_band(4.0, false);
    measured[26] = vec4<f32>(deck_extinction(0.05, 0.6, rim, convective),
        deck_extinction(0.05, 0.6, rim, sheet),
        deck_extinction(0.05, 0.6, edge, convective),
        deck_extinction(0.05, 0.6, edge, sheet));
}

fn probe_eyewall() {
    let sun = vec3<f32>(0.8, 0.0, 0.6);
    let core = vec4<f32>(0.009, 0.54, 0.0, 1.0);
    let east = eye_lighting(sun, vec3<f32>(22500.0, 0.0, 1600.0), 8000.0, 22600.0, core, 0.5);
    let west = eye_lighting(sun, vec3<f32>(-22500.0, 0.0, 1600.0), 8000.0, 22600.0, core, 0.5);
    let ice = vec4<f32>(0.005, 0.94, 0.0, 1.0);
    let top = eye_lighting(sun, vec3<f32>(22500.0, 0.0, -49000.0), 13500.0, 54000.0, ice, 0.5);
    measured[31] = vec4<f32>(east.beam, west.beam, west.scatter - east.scatter, top.beam);
    let low = vec3<f32>(0.0, 0.0, -4700.0);
    measured[32] = vec4<f32>(eyewall_extinction(0.2), eyewall_extinction(0.94),
        refinement_peak(low, 4.0, 0.0), refinement_peak(low, 120.0, 0.0));
    measured[33] = vec4<f32>(mixing_fraction(-0.13, 1.0), mixing_fraction(-0.05, 1.0),
        mixing_fraction(-0.03, 0.0), top.scatter);
    let parcel = vec4<f32>(0.013, 0.75, 0.0, 0.0);
    let l = vec3<f32>(-9200.0, 0.0, -4900.0);
    let r = vec3<f32>(9200.0, 0.0, -4900.0);
    let flipped = vec3<f32>(-sun.x, sun.yz);
    measured[34] = vec4<f32>(
        eye_lighting(sun, l, 1500.0, length(l), parcel, 0.6).wall_bounce,
        eye_lighting(sun, r, 1500.0, length(r), parcel, 0.6).wall_bounce,
        eye_lighting(flipped, l, 1500.0, length(l), parcel, 0.6).wall_bounce,
        eye_lighting(flipped, r, 1500.0, length(r), parcel, 0.6).wall_bounce);
}

fn probe_sampling() {
    let short = step_curve(0.0, 5000.0, 52.33, 1.0);
    let long = step_curve(0.0, 92000.0, 96.0, 1.0);
    measured[11] = vec4<f32>(5000.0 * step_fraction(1.0 / 52.33, short),
        92000.0 * step_fraction(1.0 / 96.0, long), step_fraction(1.0, short), step_fraction(1.0, long));
    let px = vec2<u32>(44u, 120u);
    measured[12] = fract(vec4<f32>(pixel_shift(px, true) - pixel_shift(px + vec2<u32>(1u), true),
        pixel_shift(px + vec2<u32>(1u, 0u), true) - pixel_shift(px + vec2<u32>(0u, 1u), true)));
    let center = vec2<u32>(48u, 120u);
    let a = vec2<u32>(1u, 0u);
    let b = vec2<u32>(0u, 1u);
    measured[19] = vec4<f32>(pixel_shift(center + a, true).y, pixel_shift(center + b, true).y,
        pixel_shift(center - b, true).y, pixel_shift(center - a, true).y);
    // Rotate the scramble without losing a quarter on the other parity.
    for (var i = 0u; i < 4u; i++) {
        let cycle = 2u * i + 1u;
        let q = center + b;
        let mask = (1u << phase_index(q + a, cycle)) | (1u << phase_index(q - a, cycle))
            | (1u << phase_index(q + b, cycle)) | (1u << phase_index(q - b, cycle));
        measured[28][i] = f32(mask);
    }
    // Every primary pixel covers all eight strata over sixteen frames.
    for (var i = 0u; i < 4u; i++) {
        let pixel = center + vec2<u32>(i & 1u, i >> 1u);
        var sweep = 0u;
        for (var j = 0u; j < 8u; j++) {
            let cycle = 2u * j + ((pixel.x + pixel.y) & 1u);
            sweep |= 1u << phase_index(pixel, cycle);
        }
        measured[30][i] = f32(sweep);
    }
    let first = pixel_shift(px, false).y;
    measured[23] = fract(vec4<f32>(0.0, pixel_shift(px + a, false).y - first,
        pixel_shift(px + a + b, false).y - first, pixel_shift(px + b, false).y - first));
}

@compute @workgroup_size(1)
fn probe() {
    probe_optics();
    probe_eye();
    probe_eyewall();
    let away = volume_range(vec3<f32>(1.0, 0.0, 0.0), 11000.0, 92000.0);
    let up = volume_range(normalize(vec3<f32>(0.0, 0.0001, 1.0)), 20000.0, 92000.0);
    measured[0] = vec4<f32>(f32(away.count), away.ranges[0], f32(up.count));
    measured[1] = vec4<f32>(up.ranges[0], up.ranges[1]);
    let sun = vec3<f32>(0.0, 0.0, 1.0);
    let tower = vec3<f32>(-12500.0, 0.0, -6400.0);
    let wall = vec3<f32>(28000.0, 0.0, -6400.0);
    measured[2] = vec4<f32>(field_shadow(tower, sun), field_shadow(wall, sun),
        field_shadow(tower + sun * 15000.0, sun), field_shadow(wall + sun * 15000.0, sun));
    let light = Illumination(sun, sun, sun, vec3<f32>(0.2), vec3<f32>(0.05), sun, sun, sun,
        vec3<f32>(0.0), 1.0, 0.8, 0.6, 0.9, 1.0, 0.00005);
    let dark = cloud_radiance(light, 1.0, OpticalStep(vec4<f32>(0.009, 0.34, 0.0, 1.0), 5000.0, 1.0, 10.0, 0.0), tower);
    let lit = cloud_radiance(light, 1.0, OpticalStep(vec4<f32>(0.009, 0.34, 0.8, 1.0), 5000.0, 1.0, 10.0, 0.0), tower);
    measured[3] = vec4<f32>(abs(lit.rgb - dark.rgb), lit.a - dark.a);
    // The same cloud where detail swells out of its face, where it digs in, and in the sun.
    var face = OpticalStep(vec4<f32>(0.06, 0.6, 0.0, 0.0), 5000.0, 1.0, 10.0, 0.0);
    let flat_shade = cloud_radiance(light, 9.0, face, tower).g;
    let flat_lit = cloud_radiance(light, 0.0, face, tower).g;
    face.relief = 0.04;
    let bud = cloud_radiance(light, 9.0, face, tower).g / flat_shade;
    let lit_bud = cloud_radiance(light, 0.0, face, tower).g / flat_lit;
    face.relief = -0.04;
    let crease = cloud_radiance(light, 9.0, face, tower).g / flat_shade;
    // In a noise volume of ones the air rises at every height of the cloud, and no edge frays.
    // Compare the two distances far below it, where the edge evaporates.
    let stale = vec3<f32>(900.0, 700.0, 300.0);
    let damp = -2.0;
    measured[35] = vec4<f32>(bud, crease, lit_bud, fraying(stale, damp, 200.0) / fraying(stale, damp, 2000.0));
    let dir = vec2<f32>(1.0, 0.0);
    let offset = vec2<f32>(-3.0, 4.0);
    let vertical = cylinder_range(vec2<f32>(0.0), offset, 4.0);
    let miss = cylinder_range(dir, offset, 3.0);
    measured[4] = vec4<f32>(cylinder_range(dir, offset, 5.0),
        select(0.0, 1.0, vertical.x < vertical.y), select(0.0, 1.0, miss.x < miss.y));
    let rd = vec3<f32>(1.0, 0.0, 0.0);
    let fog = airlight(rd, sun, 1.0);
    let ground = ground_scattering(rd, sun, 0.0, vec3<f32>(0.0));
    var rain = light;
    rain.far_air = fog;
    rain.haze = u_atmo.weather_params.z;
    let distant = cloud_radiance(rain, 1.0, OpticalStep(vec4<f32>(0.009, 0.34, 0.0, 1.0), 50000.0, 1.0, 10.0, 0.0), wall);
    measured[5] = vec4<f32>(abs(ground - fog), length(distant.rgb - fog));
    // Compare the last Compact segment at close entry and at the horizon,
    // and check both ends of the physical deck.
    let u = 52.0 / 53.0;
    let adjacent = step_curve(750.0, 30000.0, 53.0, 0.0);
    let distant_curve = step_curve(3500.0, 30000.0, 53.0, 0.0);
    measured[6] = vec4<f32>(1.0 - step_fraction(u, adjacent),
        1.0 - step_fraction(u, distant_curve), column_height(0.0, 1.0), column_height(1.0, -1.0));
    measured[7] = vec4<f32>(light_detail(true, 11750.0), sample_phase(0.75, 1u, 0.75487767),
        cyclone_shape(vec3<f32>(0.0), 1000.0).x, column_height(0.93, 1.0));
    // The camera is less than a float ULP at Earth radius from the boundary.
    let radius = u_atmo.observer_and_time.y;
    let h = u_atmo.observer_and_time.x;
    let above = ray_shell(h + 0.125, -1.0, radius, h);
    let below = ray_shell(h - 0.125, 1.0, radius, h);
    measured[8] = vec4<f32>(above.x, below.y, ray_shell(h, 0.0, radius, h));
    measured[9] = vec4<f32>(shell_intervals(-1.0, h, h + 800.0).xy,
        shell_intervals(1.0, h, h + 800.0).xy);
    measured[10] = shell_intervals(-0.002, h - 1.0, h + 800.0);
    probe_sampling();
    // Looking out of the clear eye just above cloud base. The near
    // interval is empty, but the ray re-enters below the far eyewall.
    let outer = vec2<f32>(-50000.0, 50000.0);
    let clear = vec2<f32>(-13500.0, 13500.0);
    var path: CloudPath;
    add_range(&path, wall_range(measured[10].xy, outer, clear), 45000.0);
    let empty = f32(path.count);
    add_range(&path, wall_range(measured[10].zw, outer, clear), 45000.0);
    measured[13] = vec4<f32>(empty, f32(path.count), path.ranges[0]);
    let wisps = cloud_disparity(0.5, 300.0);
    let ice = cloud_disparity(0.2, 30000.0);
    measured[14] = vec4<f32>(cloud_distance(0.4, wisps + 0.5 * ice),
        cloud_distance(0.5, wisps), cloud_distance(1.0, 0.0),
        cloud_distance(0.0, cloud_disparity(1.0, 0.125)));
}
