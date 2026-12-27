// Air and water share a view LUT, extinction along the eye ray, and
// unresolved surface reflectance through the far field transition.
const PI: f32 = 3.14159265359;
const ATMO_HEIGHT_KM: f32 = 100.0;
const RAYLEIGH_SCATTER_KM: vec3<f32> = vec3<f32>(5.802e-3, 13.558e-3, 33.1e-3);
const RAYLEIGH_SCALE_KM: f32 = 8.0;
const MIE_SCALE_KM: f32 = 1.2;
const OZONE_ABSORB_KM: vec3<f32> = vec3<f32>(0.650e-3, 1.881e-3, 0.085e-3);

fn cloud_domain_m() -> f32 {
    return max(u_atmo.cam_vel_and_quality.z, 16384.0);
}

fn horizon_elevation(h_km: f32, rg_km: f32) -> f32 {
    let r = rg_km + clamp(h_km, 0.001, ATMO_HEIGHT_KM - 0.1);
    let horizon_sin = -sqrt(max(r * r - rg_km * rg_km, 0.0)) / r;
    return asin(clamp(horizon_sin, -1.0, 0.0));
}

// Radiance of the clear sky as integrated, before any display grading.
fn clear_sky(rd: vec3<f32>, sun_dir: vec3<f32>, horizon_el: f32) -> vec3<f32> {
    let el = asin(clamp(rd.z, -1.0, 1.0));
    var v = 0.5;
    if (el >= horizon_el) {
        let span = max(0.5 * PI - horizon_el, 1e-4);
        let coord = sqrt(clamp((el - horizon_el) / span, 0.0, 1.0));
        v = 0.5 - 0.5 * coord;
    } else {
        let span = max(0.5 * PI + horizon_el, 1e-4);
        let coord = sqrt(clamp((horizon_el - el) / span, 0.0, 1.0));
        v = 0.5 + 0.5 * coord;
    }
    let sun_horiz = vec2<f32>(sun_dir.x, sun_dir.y);
    let sun_len = length(sun_horiz);
    var az = 0.0;
    if (sun_len > 1e-5) {
        let sx = sun_horiz / sun_len;
        let sy = vec2<f32>(-sx.y, sx.x);
        let rd_xy = vec2<f32>(rd.x, rd.y);
        az = atan2(dot(rd_xy, sy), dot(rd_xy, sx));
    } else {
        az = atan2(rd.y, rd.x);
    }
    // The angle has no value straight up or down.
    if (dot(rd.xy, rd.xy) < 1e-10) { az = 0.0; }
    let u = az / (2.0 * PI) + 0.5;
    return textureSampleLevel(skyview_lut, skyview_sampler, vec2<f32>(u, v), 0.0).rgb;
}

// The table takes a white card in the sun for 0.8, and the clouds are lit as if it were 1.2 to
// 1.4. Light paths traced through the same air put the horizon at a quarter to a third of the
// brightness of a white card in the sun.
const SKY_GAIN: f32 = 1.5;

fn sample_skyview(rd: vec3<f32>, sun_dir: vec3<f32>, h_km: f32, rg_km: f32) -> vec3<f32> {
    let horizon_el = horizon_elevation(h_km, rg_km);
    let el = asin(clamp(rd.z, -1.0, 1.0));
    let radiance = clear_sky(rd, sun_dir, horizon_el);
    let horizon = 1.0 - smoothstep(0.005, 0.34, abs(el - horizon_el));
    // Deepen the zenith a little, as film does. Keep it close to the integral.
    let blue = vec3<f32>(0.64, 1.00, 1.32);
    let scattering = mix(blue, vec3<f32>(1.42, 1.40, 1.42), horizon);
    let lit = radiance * mix(vec3<f32>(1.0), SKY_GAIN * scattering, smoothstep(-0.11, 0.14, sun_dir.z));
    // Warm forward scattering near the solar horizon also colours the
    // path to distant terrain and the reflected low sky in the sea.
    let twilight = smoothstep(-0.11, 0.035, sun_dir.z) * (1.0 - smoothstep(0.055, 0.24, sun_dir.z));
    let lobe = pow(max(dot(rd, sun_dir), 0.0), 3.0);
    let glow = horizon * twilight * lobe * u_atmo.sun_dir_and_vis.w;
    return lit * mix(vec3<f32>(1.0), vec3<f32>(1.38, 0.89, 0.66), glow)
        + glow * vec3<f32>(0.10, 0.028, 0.006);
}

// The same diffuse incident sky lights low clouds, reflects at the water
// surface and supplies the airlight between the eye and a terrain hit.
fn cloud_ceiling() -> f32 {
    let h = u_atmo.observer_and_time.x;
    return smoothstep(0.63, 0.98, u_atmo.cloud_params.x)
        * (1.0 - smoothstep(u_atmo.cloud_params.y, u_atmo.cloud_params.z, h));
}

// Rain falls from a cloud that is still overhead. Its extinction, taken over
// the wet column above and below the eye, closes the sky at every angle.
const WET_COLUMN_M: f32 = 3200.0;

fn rain_veil(rd: vec3<f32>) -> f32 {
    let falling = smoothstep(0.015, 0.09, u_atmo.weather_params.w);
    let depth = fog_at_eye() * WET_COLUMN_M / max(abs(rd.z), 0.03);
    return falling * (1.0 - exp(-depth));
}

fn weather_sky(rd: vec3<f32>, clear: vec3<f32>) -> vec3<f32> {
    let storm = smoothstep(0.18, 0.95, u_atmo.weather_params.w);
    let day = max(u_atmo.observer_and_time.w * u_atmo.sun_dir_and_vis.w, 0.042);
    let grade = mix(vec3<f32>(0.26, 0.30, 0.38), vec3<f32>(0.095, 0.125, 0.17), storm);
    // From above a rainy deck the diffuse light comes from its sunlit
    // tops. Keep the horizon veil continuous across the gap to the next deck.
    let alt = u_atmo.observer_and_time.x;
    let lid = clamp(u_atmo.cloud_params.z, 1200.0, 4400.0);
    let mist = mist_weight();
    let above = smoothstep(0.45 * lid, lid + 750.0, alt);
    let diffuse = mix(grade, vec3<f32>(0.38, 0.46, 0.54), above * mist);
    let overcast = diffuse * day * mix(1.0, 0.66, smoothstep(-0.02, 0.78, rd.z));
    // At short reported visibilities the same airlight must close both
    // sides of the horizon, even in the gaps between distinct clouds.
    let fog = mist
        * (1.0 - smoothstep(0.04, 0.36, abs(rd.z)))
        * (1.0 - smoothstep(lid + 800.0, lid + 2700.0, alt));
    let sky = mix(clear, overcast, max(max(fog, rain_veil(rd)), cloud_ceiling()));
    let imc = overcast * mix(0.89, 1.18, smoothstep(-0.65, 0.88, rd.z));
    return mix(sky, imc, in_cloud_factor(u_atmo.observer_and_time.x));
}

// Just below the horizon the sky table holds the dark, blue light of the ground. Far land
// and sea fade into the lowest strip of sky instead. From very high up the ground shows
// through the air, and rays keep their own direction.
fn above_horizon(rd: vec3<f32>) -> vec3<f32> {
    let height = max(u_atmo.observer_and_time.x * 0.001, 0.0);
    let low = sin(horizon_elevation(height, u_atmo.observer_and_time.y * 0.001)) + 0.006;
    let lift = smoothstep(low - 0.12, low - 0.06, rd.z) * (1.0 - smoothstep(12.0, 20.0, height));
    return normalize(vec3<f32>(rd.xy, mix(rd.z, max(rd.z, low), lift)));
}

// Air along a sightline so long that nothing shows through it. Its colour is that of the
// lowest strip of sky, which lies below eye level when seen from a height.
fn far_airlight(rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let height = max(u_atmo.observer_and_time.x * 0.001, 0.0);
    let radius = u_atmo.observer_and_time.y * 0.001;
    let low = sin(horizon_elevation(height, radius)) + 0.006;
    let dir = normalize(vec3<f32>(rd.xy, max(rd.z, low)));
    return weather_sky(dir, sample_skyview(dir, sun, height, radius));
}

fn airlight(rd: vec3<f32>, sun: vec3<f32>, shadow: f32) -> vec3<f32> {
    let height = u_atmo.observer_and_time.x * 0.001;
    let radius = u_atmo.observer_and_time.y * 0.001;
    // A ray into the ground integrates almost no sky in the lookup table.
    // Sample the low sky instead, attenuating its contribution at nadir.
    let dir = normalize(vec3<f32>(rd.xy, max(rd.z, 0.017)));
    let sky = weather_sky(dir, sample_skyview(dir, sun, height, radius));
    let mist = mist_weight();
    let grade = mix(0.40, 1.0, smoothstep(-0.68, -0.01, rd.z));
    let light = mix(0.78, 1.0, max(mist, max(shadow, cloud_ceiling())));
    return sky * (mix(grade, 1.0, mist) * light);
}

// Above the aerosol layer the sky above the aircraft is nearly black.
// Looking down, the sky-view LUT integrates to the planet's surface and
// already includes the optical depth of the whole atmospheric column.
fn ground_scattering(rd: vec3<f32>, sun: vec3<f32>, shadow: f32, trans: vec3<f32>) -> vec3<f32> {
    let height = u_atmo.observer_and_time.x * 0.001;
    // Over a long path the air takes the colour of the sky at the horizon, so that far land,
    // sea and cloud all fade into the same haze.
    let near = smoothstep(0.03, 0.62, trans.g);
    let light = mix(1.0, 0.78, near * (1.0 - max(mist_weight(), max(shadow, cloud_ceiling()))));
    var air = airlight(rd, sun, shadow);
    if (near < 1.0) { air = mix(far_airlight(rd, sun) * light, air, near); }
    let ground = air * (vec3<f32>(1.0) - trans);
    if (height < 7.0) { return ground; }
    let radius = u_atmo.observer_and_time.y * 0.001;
    // The sky's zenith tint would otherwise be applied twice to the
    // land colour. Keep the low-horizon glow on long, grazing paths.
    let tint = mix(vec3<f32>(1.0, 0.82, 0.53), vec3<f32>(1.0), smoothstep(-0.65, -0.11, rd.z));
    let column = sample_skyview(rd, sun, height, radius) * tint;
    return mix(ground, column, smoothstep(7.0, 26.0, height));
}

// Mean of an exponential density over the segment, stable at the horizon.
fn density_column(h0: f32, h1: f32, scale: f32) -> f32 {
    let span = abs(h1 - h0) / scale;
    if (span < 0.001) { return exp(-0.5 * (h0 + h1) / scale); }
    return exp(-min(h0, h1) / scale) * (1.0 - exp(-span)) / span;
}

fn aerial_transmittance(dist_m: f32, rd: vec3<f32>, h_obs_m: f32, world_enu: vec3<f32>) -> vec3<f32> {
    let dist_km = dist_m * 0.001;
    let h0 = max(h_obs_m * 0.001, 0.0);
    let h1 = max(cloud_height(world_enu) * 0.001, 0.0);
    let h_mid = 0.5 * (h0 + h1);
    let rho_r = density_column(h0, h1, RAYLEIGH_SCALE_KM);
    let rho_m = density_column(h0, h1, MIE_SCALE_KM);
    let rho_o = max(0.0, 1.0 - abs(h_mid - 25.0) / 15.0);
    let turb = mix(0.65, 3.2, clamp(u_atmo.weather_params.y, 0.0, 1.0));
    let mie_ext = (3.996e-3 + 2.20e-3) * turb;
    // A slant path at ridge height still crosses the elevated aerosol
    // layer. Fade it out with altitude and preserve the surface visibility.
    let aerosol = mix(rho_m, density_column(h0, h1, 3.2), 0.56);
    let atmo_ext = RAYLEIGH_SCATTER_KM * rho_r + vec3<f32>(mie_ext * aerosol) + OZONE_ABSORB_KM * rho_o;

    let base_fog_km = max(u_atmo.weather_params.z, 0.0) * 1000.0;
    let base_km = max(u_atmo.cloud_params.y * 0.001, 0.15);
    let valley_prof = 0.38 * density_column(h0, h1, 0.28) + 0.62 * density_column(h0, h1, 2.8);
    let col_prof = 1.0 - smoothstep(base_km, base_km + 0.38, h_mid);
    let rain_mode = max(
        smoothstep(0.08, 0.65, u_atmo.weather_params.w),
        smoothstep(0.75, 0.95, u_atmo.cloud_params.x) * 0.78,
    );
    // Integrate the clipped column across a shallow fog bank. Skyward
    // rays and mountain slopes above the lid should be in clear air.
    let lid = u_atmo.cloud_params.z * 0.001;
    let edge = 0.03;
    let fog_depth = clamp((lid + edge - min(h0, h1)) / (abs(h1 - h0) + 2.0 * edge), 0.0, 1.0);
    let bank = fog_bank(u_atmo.cloud_params, u_atmo.weather_params);
    // Visibility already includes the background molecular and aerosol losses.
    var precip_ext_km = max(base_fog_km - (RAYLEIGH_SCATTER_KM.g + mie_ext), 0.0)
        * mix(mix(valley_prof, col_prof, rain_mode), fog_depth, bank);

    let precip = clamp(u_atmo.weather_params.w, 0.0, 1.0);
    if (precip > 0.04) {
        let dom = cloud_domain_m();
        let origin = u_atmo.cam_vel_and_quality.xy;
        let clamped_xy = world_enu.xy * min(18000.0 / max(dist_m, 1.0), 1.0);
        let s0 = textureSampleLevel(weather_2d, repeat_sampler, (origin + clamped_xy * 0.22) / dom, 0.0).b;
        let s1 = textureSampleLevel(weather_2d, repeat_sampler, (origin + clamped_xy * 0.52) / dom, 0.0).b;
        let s2 = textureSampleLevel(weather_2d, repeat_sampler, (origin + clamped_xy * 0.82) / dom, 0.0).b;
        let shaft = (s0 + s1 + s2) / 3.0;
        precip_ext_km += shaft * precip * 0.32 * col_prof;
    }

    let in_cloud = in_cloud_factor(h_obs_m);
    let imc_ext_km = in_cloud * 2.0;
    return exp(-(atmo_ext + vec3<f32>(precip_ext_km + imc_ext_km)) * dist_km);
}

// How far a view has turned from the normal of a surface towards grazing it, from 0 to 1.
// Rounding can make the cosine of two equal directions a little larger than one. A power of
// the negative rest is not a number, and the bloom would spread it into a black patch.
fn grazing(cosine: f32) -> f32 {
    return clamp(1.0 - cosine, 0.0, 1.0);
}

// Beckmann distribution of unresolved facet slopes. Integrate the
// Fresnel term and grazing-angle masking before exposing the glints.
fn glint(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, sigma: f32) -> f32 {
    let nl = dot(n, l);
    if (nl <= 0.0 || dot(n, v) <= 0.0) { return 0.0; }
    let h = normalize(l + v);
    let nh2 = max(pow(max(dot(n, h), 0.0), 2.0), 0.01);
    let nv = max(dot(n, v), 0.025);
    let a2 = sigma * sigma;
    let density = exp((nh2 - 1.0) / (nh2 * a2)) / (PI * a2 * nh2 * nh2);
    let fresnel = 0.0204 + 0.9796 * pow(grazing(dot(v, h)), 5.0);
    let mask = (nv / mix(nv, 1.0, 0.5 * sigma)) * (nl / mix(nl, 1.0, 0.5 * sigma));
    return (density * fresnel * mask) / (4.0 * nv);
}

fn solar_glitter(n: vec3<f32>, v: vec3<f32>, sun: vec3<f32>, sigma: f32, light: vec3<f32>) -> vec3<f32> {
    let glare = glint(n, v, sun, sigma) * smoothstep(-0.01, 0.08, sun.z);
    let weight = mix(0.36, 0.26, smoothstep(0.04, 0.27, sun.z));
    let energy = light * vec3<f32>(1.0, 0.92, 0.78) * (weight * glare);
    let tint = mix(vec3<f32>(1.75, 1.29, 0.84), vec3<f32>(1.16, 1.04, 0.95), smoothstep(0.04, 0.29, sun.z));
    return (vec3<f32>(1.0) - exp(-energy)) * tint;
}

fn surface_wind(p: vec2<f32>, base: f32) -> f32 {
    let storm = u_atmo.field.vortex;
    if (storm.x <= 0.0) { return base; }
    let eye = u_atmo.field.cyclone;
    let r = length(p - eye.xy);
    let flow = u_atmo.field.cyclone_flow;
    let ratio = pow(eye.z / max(100.0, r), flow.z);
    // As in sim-weather, the 10 m wind also includes radial inflow.
    let inflow = 0.25 * (1.0 - 10.0 / 1500.0);
    let holland = flow.w * sqrt(max(ratio * exp(1.0 - ratio) * (1.0 + inflow * inflow), 0.0));
    return mix(holland, base, smoothstep(0.81 * eye.w, eye.w, r));
}
