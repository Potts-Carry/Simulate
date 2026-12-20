use glam::Vec3;
use naga::back::glsl;

use super::geometry::{
    FlockVertex, build_aquatic_fusiform, build_avian_chevron, build_predator_delta,
};
use super::pipelines::FlockUniforms;
use super::{FlockFrameParams, FlockInstance, FlockTrailVertex, build_camera_basis};

const BACKDROP_WGSL: &str = include_str!("../shaders/flock_backdrop.wgsl");
const BODY_WGSL: &str = include_str!("../shaders/flock_body.wgsl");
const TRAIL_WGSL: &str = include_str!("../shaders/flock_trail.wgsl");

fn validate_webgl2(source: &str, entry_points: &[(naga::ShaderStage, &str)]) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{e:?}"));
    for &(stage, entry_point) in entry_points {
        let options = glsl::Options {
            version: glsl::Version::new_gles(300),
            ..Default::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: stage,
            entry_point: entry_point.to_owned(),
            multiview: None,
        };
        let mut output = String::new();
        let mut writer = glsl::Writer::new(
            &mut output,
            &module,
            &info,
            &options,
            &pipeline,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .unwrap_or_else(|e| panic!("{entry_point}: {e:?}"));
        writer
            .write()
            .unwrap_or_else(|e| panic!("{entry_point}: {e:?}"));
    }
}

#[test]
fn flock_shaders_compile_to_webgl2_glsl() {
    validate_webgl2(
        BACKDROP_WGSL,
        &[
            (naga::ShaderStage::Vertex, "vs_backdrop"),
            (naga::ShaderStage::Fragment, "fs_backdrop"),
        ],
    );
    validate_webgl2(
        BODY_WGSL,
        &[
            (naga::ShaderStage::Vertex, "vs_flock"),
            (naga::ShaderStage::Fragment, "fs_flock"),
        ],
    );
    validate_webgl2(
        TRAIL_WGSL,
        &[
            (naga::ShaderStage::Vertex, "vs_trail"),
            (naga::ShaderStage::Fragment, "fs_trail"),
        ],
    );
}

#[test]
fn flock_pod_layouts_are_aligned() {
    assert_eq!(std::mem::size_of::<FlockInstance>(), 64);
    assert_eq!(std::mem::size_of::<FlockTrailVertex>(), 28);
    assert_eq!(std::mem::size_of::<FlockUniforms>(), 176);
    assert_eq!(std::mem::size_of::<FlockVertex>(), 36);
}

fn check_mesh(name: &str, verts: &[FlockVertex], min_tris: usize, max_tris: usize) {
    assert_eq!(verts.len() % 3, 0, "{name}: not a triangle list");
    let tris = verts.len() / 3;
    assert!(
        (min_tris..=max_tris).contains(&tris),
        "{name}: expected {min_tris}..={max_tris} tris, got {tris}"
    );
    for v in verts {
        let n = Vec3::from_array(v.normal);
        assert!(n.is_finite(), "{name}: non-finite normal");
        assert!(
            (n.length() - 1.0).abs() < 1e-4,
            "{name}: non-unit normal {n:?}"
        );
        assert!(
            Vec3::from_array(v.pos).is_finite(),
            "{name}: non-finite pos"
        );
    }
}

#[test]
fn minimalist_silhouette_meshes_are_valid() {
    check_mesh("avian", &build_avian_chevron(), 12, 24);
    check_mesh("aquatic", &build_aquatic_fusiform(), 14, 28);
    check_mesh("predator", &build_predator_delta(), 12, 24);
}

#[test]
fn camera_basis_uses_infinite_reversed_z() {
    let params = FlockFrameParams {
        eye_m: Vec3::new(0.0, 0.0, 50.0),
        target_m: Vec3::ZERO,
        z_near_m: 0.5,
        ..Default::default()
    };
    let basis = build_camera_basis(&params, 16.0 / 9.0);
    let near = basis.view_proj * (basis.forward * 0.5).extend(1.0);
    let mid = basis.view_proj * (basis.forward * 10.0).extend(1.0);
    let far = basis.view_proj * (basis.forward * 100.0).extend(1.0);
    assert!(((near.z / near.w) - 1.0).abs() < 1e-5);
    assert!(mid.z / mid.w > far.z / far.w);
    assert!(far.z / far.w > 0.0);
}

#[test]
fn headless_gpu_flock_smoke_diagnostics() {
    use super::{FLOCK_COLOUR_FORMAT, FlockBackdropMode, FlockBodyKind, FlockPass};
    use crate::HeadlessGpu;

    let Ok(gpu) = pollster::block_on(HeadlessGpu::new()) else {
        return;
    };
    let pass = pollster::block_on(FlockPass::new(&gpu.device, FLOCK_COLOUR_FORMAT, 4))
        .unwrap_or_else(|e| panic!("FlockPass::new: {e}"));
    let mut target = pass
        .create_target(&gpu.device, [320, 180])
        .unwrap_or_else(|e| panic!("create_target: {e}"));
    let params = FlockFrameParams {
        eye_m: Vec3::new(0.0, 8.0, 48.0),
        target_m: Vec3::ZERO,
        backdrop: FlockBackdropMode::AvianDuskSky,
        body_kind: FlockBodyKind::AvianChevron,
        ..Default::default()
    };
    let bg = pass
        .render_offscreen(&gpu.device, &gpu.queue, &mut target, &params, &[], &[], &[])
        .unwrap_or_else(|e| panic!("bg: {e}"));
    let one = [FlockInstance {
        pos_rel: (-params.eye_m).to_array(),
        scale: 3.0,
        forward: [1.0, 0.0, 0.0],
        bank_rad: 0.0,
        up: [0.0, 1.0, 0.0],
        phase: 0.0,
        color_rgba: [0.045, 0.04, 0.055, 1.0],
    }];
    let img1 = pass
        .render_offscreen(
            &gpu.device,
            &gpu.queue,
            &mut target,
            &params,
            &one,
            &[],
            &[],
        )
        .unwrap_or_else(|e| panic!("one: {e}"));
    let diff_count = bg
        .as_chunks::<4>()
        .0
        .iter()
        .zip(img1.as_chunks::<4>().0.iter())
        .filter(|([ar, ag, ab, _], [br, bg_, bb, _])| (ar, ag, ab) != (br, bg_, bb))
        .count();
    assert!(
        diff_count > 10 && diff_count < 15_000,
        "unexpected coverage {diff_count}"
    );
    let many = sample_10k_grid(params.eye_m);
    let mut big_target = pass
        .create_target(&gpu.device, [1920, 1080])
        .unwrap_or_else(|e| panic!("big target: {e}"));
    let img_big = pass
        .render_offscreen(
            &gpu.device,
            &gpu.queue,
            &mut big_target,
            &params,
            &many,
            &[],
            &[],
        )
        .unwrap_or_else(|e| panic!("10k: {e}"));
    let [r, g, b] = mean_rgb(&img_big);
    assert!(r < 220 && g < 220 && b < 220, "whiteout avg=[{r},{g},{b}]");
}

fn sample_10k_grid(eye_m: Vec3) -> Vec<FlockInstance> {
    (0..10_000_u32)
        .map(|i| {
            let fx = ((i % 100) as f32 - 50.0) * 0.5;
            let fy = (((i / 100) % 20) as f32 - 10.0) * 0.5;
            let fz = ((i / 2000) as f32 - 2.5) * 4.0;
            FlockInstance {
                pos_rel: [fx - eye_m.x, fy - eye_m.y, fz - eye_m.z],
                scale: 0.4,
                forward: [1.0, 0.0, 0.0],
                bank_rad: 0.0,
                up: [0.0, 1.0, 0.0],
                phase: (i as f32) * 0.1,
                color_rgba: [0.045, 0.04, 0.055, 1.0],
            }
        })
        .collect()
}

fn mean_rgb(img: &[u8]) -> [u32; 3] {
    let mut s = [0_u64; 3];
    let n = (img.len() / 4).max(1) as u64;
    for [r, g, b, _] in img.as_chunks::<4>().0 {
        s[0] += u64::from(*r);
        s[1] += u64::from(*g);
        s[2] += u64::from(*b);
    }
    [(s[0] / n) as u32, (s[1] / n) as u32, (s[2] / n) as u32]
}
