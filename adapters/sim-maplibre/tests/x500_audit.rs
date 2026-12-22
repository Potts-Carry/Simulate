//! Multi-angle 3-light PBR & neutral-clay fidelity audit for the Holybro X500 V2.
//!
//! Renders through `shading.wgsl` (ACES RRT+ODT, GGX specular, Fresnel, multi-bounce AO,
//! and baked `SkinTextures` normal/albedo/ORM) plus `HangarPreviewPass` studio verification,
//! saving PNGs into `$SIMULATE_VERIFY_OUT`.

#[path = "x500_audit/gpu.rs"]
mod gpu;

use std::path::PathBuf;

use sim_core::AirframeArticulation;
use sim_maplibre::{HangarOrbit, HangarPreviewPass, UsdAircraftAsset};

use gpu::{Regime, Shot, create_device, read_texture_png, render_shot};

const SIZE: [u32; 2] = [960, 640];

const STUDIO: Regime = Regime {
    key_dir: [0.65, 0.55, 0.78],
    key_col: [3.2, 3.0, 2.75],
    rim_dir: [-0.80, -0.55, 0.45],
    rim_col: [1.35, 1.65, 2.20],
    fill_col: [0.55, 0.62, 0.74],
    sky_top: [0.22, 0.25, 0.30],
    sky_hor: [0.46, 0.49, 0.54],
};

const MIDDAY_SUN: Regime = Regime {
    key_dir: [-0.41, 0.29, 0.87],
    key_col: [3.5, 3.45, 3.3],
    rim_dir: [0.65, -0.55, 0.35],
    rim_col: [0.65, 0.88, 1.30],
    fill_col: [0.75, 0.82, 0.90],
    sky_top: [0.30, 0.48, 0.95],
    sky_hor: [0.74, 0.82, 0.96],
};

const GOLDEN_HOUR: Regime = Regime {
    key_dir: [0.92, 0.26, 0.24],
    key_col: [3.8, 2.15, 0.98],
    rim_dir: [-0.75, -0.45, 0.38],
    rim_col: [0.72, 0.95, 1.55],
    fill_col: [0.45, 0.42, 0.52],
    sky_top: [0.18, 0.28, 0.58],
    sky_hor: [0.85, 0.52, 0.34],
};

const OVERCAST_SHADE: Regime = Regime {
    key_dir: [-0.30, 0.70, 0.62],
    key_col: [0.85, 0.90, 0.98],
    rim_dir: [0.60, -0.60, 0.48],
    rim_col: [0.75, 0.82, 0.92],
    fill_col: [0.82, 0.86, 0.92],
    sky_top: [0.58, 0.63, 0.70],
    sky_hor: [0.70, 0.74, 0.78],
};

#[test]
#[ignore = "renders X500 multi-angle 3-light PBR audit PNGs into $SIMULATE_VERIFY_OUT"]
fn render_x500_pbr_audit() -> Result<(), Box<dyn std::error::Error>> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir)?;
    let Some((device, queue)) = create_device() else {
        return Ok(());
    };
    let asset = UsdAircraftAsset::x500_quadrotor()?;
    let neutral = AirframeArticulation {
        propeller_phase_rad: 0.35,
        ..Default::default()
    };
    let slewed = AirframeArticulation {
        propeller_phase_rad: 1.05,
        gimbal_pan_rad: 45.0_f64.to_radians(),
        gimbal_tilt_rad: (-50.0_f64).to_radians(),
        gimbal_roll_rad: 22.0_f64.to_radians(),
        ..Default::default()
    };

    let shots = build_shots(neutral, slewed);
    let rig = gpu::AuditRig::new(&device, &queue, &asset);
    for s in &shots {
        render_shot(&device, &queue, &rig, &asset, s, SIZE, &dir)?;
    }

    let mut hangar = HangarPreviewPass::new(&device, SIZE)?;
    hangar.set_asset(&device, &queue, &asset)?;
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let orbit = HangarOrbit {
        azimuth_rad: 0.72,
        elevation_rad: 0.34,
        zoom: 1.05,
        auto_rotate: false,
    };
    hangar.render(&device, &queue, &mut enc, &neutral, &orbit)?;
    queue.submit([enc.finish()]);
    read_texture_png(
        &device,
        &queue,
        hangar.texture(),
        SIZE,
        &dir.join("x500_hangar_studio.png"),
    )?;
    Ok(())
}

fn build_shots(neutral: AirframeArticulation, slewed: AirframeArticulation) -> Vec<Shot<'static>> {
    vec![
        Shot {
            name: "x500_front_34",
            eye: [0.56, 0.62, 0.24],
            target: [0.0, 0.01, -0.02],
            fov_deg: 36.0,
            regime: STUDIO,
            art: neutral,
        },
        Shot {
            name: "x500_rear_34",
            eye: [-0.54, -0.60, 0.28],
            target: [0.0, -0.01, -0.01],
            fov_deg: 36.0,
            regime: STUDIO,
            art: neutral,
        },
        Shot {
            name: "x500_side",
            eye: [0.96, 0.0, -0.02],
            target: [0.0, 0.0, -0.02],
            fov_deg: 36.0,
            regime: STUDIO,
            art: neutral,
        },
        Shot {
            name: "x500_top",
            eye: [0.0, -0.03, 0.88],
            target: [0.0, 0.0, 0.02],
            fov_deg: 40.0,
            regime: STUDIO,
            art: neutral,
        },
        Shot {
            name: "x500_underside_gimbal",
            eye: [0.16, 0.28, -0.18],
            target: [0.0, 0.105, -0.090],
            fov_deg: 36.0,
            regime: MIDDAY_SUN,
            art: neutral,
        },
        Shot {
            name: "x500_gimbal_slewed",
            eye: [0.22, 0.26, -0.15],
            target: [0.0, 0.105, -0.092],
            fov_deg: 36.0,
            regime: STUDIO,
            art: slewed,
        },
        Shot {
            name: "x500_midday_sun",
            eye: [0.56, 0.62, 0.24],
            target: [0.0, 0.01, -0.02],
            fov_deg: 36.0,
            regime: MIDDAY_SUN,
            art: neutral,
        },
        Shot {
            name: "x500_golden_hour",
            eye: [0.56, 0.62, 0.24],
            target: [0.0, 0.01, -0.02],
            fov_deg: 36.0,
            regime: GOLDEN_HOUR,
            art: neutral,
        },
        Shot {
            name: "x500_overcast_shade",
            eye: [0.56, 0.62, 0.24],
            target: [0.0, 0.01, -0.02],
            fov_deg: 36.0,
            regime: OVERCAST_SHADE,
            art: neutral,
        },
    ]
}
