//! Projected wave filters under roll, at grazing and at the cascade cutoff.

use super::super::SHADER;
use wgpu::naga::Statement;

#[test]
fn cloud_reflection_footprint_tracks_slope_variance_and_incidence()
-> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        SHADER,
        r"
        let overhead = cloud_footprint_radius(1000.0, 1.0, 0.05);
        if (abs(overhead - 100.0) > 0.001) { return 1u; }
        let low = cloud_footprint_radius(1000.0, 0.25, 0.05);
        if (abs(low - 8.0 * overhead) > 0.001) { return 2u; }
        if (cloud_footprint_radius(1000.0, 0.25, 0.10) != 2.0 * low) { return 3u; }
        if (cloud_footprint_radius(1000.0, 0.0, 0.05) > 13000.0) { return 4u; }
        if (cloud_footprint_radius(-500.0, 0.7, 0.05) != 0.0) { return 5u; }
        if (cloud_footprint_radius(1200.0, 0.0, 0.0) != 0.0) { return 6u; }
        ",
    )
}

#[test]
fn projected_axes_and_variance_survive_banking_and_the_fine_cutoff()
-> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::check(
        SHADER,
        r"
        let x = vec2<f32>(1.0, 0.0);
        let y = vec2<f32>(0.0, 1.0);
        let zero = water_footprint(x * 0.0, y * 0.0);
        if (zero.major != 0.0 || zero.minor != 0.0 || zero.directional != 0.0) { return 1u; }
        let round = water_footprint(x, y * 1.01);
        let oval = water_footprint(x, y * 1.25);
        if (round.directional != 0.0 || oval.directional <= 0.0 || oval.directional >= 1.0) { return 2u; }
        // The same 4 by 1 ellipse, rotated in both screen and wave space.
        let a = vec2<f32>(0.8, 0.6) * 4.0;
        let b = vec2<f32>(-0.6, 0.8);
        for (var i = 0u; i < 64u; i++) {
            let roll = 0.09817477 * f32(i);
            let f = water_footprint(a * cos(roll) + b * sin(roll), b * cos(roll) - a * sin(roll));
            if (abs(f.major - 4.0) > 0.001 || abs(f.minor - 1.0) > 0.001) { return 3u; }
            if (min(length(f.axis - a), length(f.axis + a)) > 0.001 || f.directional != 1.0) { return 4u; }
        }
        let grazing = water_footprint(x * 10000.0, x * 9999.0 + y);
        if (abs(grazing.minor - 0.70714) > 0.001) { return 5u; }
        let cutoff = resolved_weights(3.2);
        if (resolved_weights(3.15).fine <= 0.0 || cutoff.fine != 0.0 || resolved_weights(30.0).fine != 0.0) { return 6u; }
        let full = WaveWeights(cutoff.coarse, cutoff.medium, 1.0);
        let rough = unresolved_roughness(cutoff, 8.0, 0.0, 0.0, false);
        if (rough <= unresolved_roughness(full, 8.0, 0.0, 0.0, false) + 0.01) { return 7u; }
    ",
    )
}

#[test]
fn both_fine_trains_follow_the_early_return() -> Result<(), String> {
    let source = format!("const TARGET_ENCODES: bool = false;\n{SHADER}");
    let (module, _) = crate::tests::validate_shader(&source)?;
    let (_, sample) = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("sample_spectra"))
        .ok_or("missing spectrum filter")?;
    let mut guarded = false;
    let mut samplers = Vec::new();
    for statement in sample.body.iter() {
        match statement {
            _ if crate::tests::shader_math::returns_at_zero(sample, statement, 2) => {
                guarded = true;
            }
            Statement::Call { arguments, .. } => {
                let Some(&arg) = arguments.first() else {
                    continue;
                };
                if let wgpu::naga::Expression::GlobalVariable(handle) =
                    sample.expressions.try_get(arg).map_err(|e| e.to_string())?
                {
                    let texture = module
                        .global_variables
                        .try_get(*handle)
                        .map_err(|e| e.to_string())?;
                    samplers.push((texture.name.as_deref(), guarded));
                }
            }
            _ => {}
        }
    }
    assert_eq!(
        samplers,
        [
            (Some("wave_c0"), false),
            (Some("wave_c1"), false),
            (Some("wave_c2"), true),
            (Some("wave_c2"), true),
        ]
    );
    Ok(())
}
