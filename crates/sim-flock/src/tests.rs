//! Quantitative validation tests for `sim-flock`.

use std::io::Write;

use glam::Vec3;
use sim_core::Block;
use sim_geo::Geodetic;

use crate::{
    DEFAULT_AGENT_COUNT, FlockBlock, FlockBlockInput, FlockPreset, FlockWorld, GeodeticPlacement,
    SpatialGrid, run_scaling_benchmark,
};

#[test]
fn spatial_grid_matches_bruteforce_k7() {
    let n = 320usize;
    let mut px = Vec::with_capacity(n);
    let mut py = Vec::with_capacity(n);
    let mut pz = Vec::with_capacity(n);
    let mut state: u64 = 0x1234_5678_9abc_def0;
    let mut next_f = || -> f32 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((state >> 40) as u32) as f32 / ((1u32 << 24) as f32);
        (u * 2.0 - 1.0) * 14.0
    };
    for _ in 0..n {
        px.push(next_f());
        py.push(next_f() * 0.6);
        pz.push(next_f());
    }

    let mut grid = SpatialGrid::with_capacity(n, 3.2);
    grid.rebuild(&px, &py, &pz, 3.2);

    for i in (0..n).step_by(17) {
        let mut idx = [u32::MAX; 7];
        let mut d2 = [f32::INFINITY; 7];
        let found =
            grid.find_k_nearest(i, [px[i], py[i], pz[i]], (&px, &py, &pz), &mut idx, &mut d2);
        assert_eq!(found, 7);
        let mut grid_dists: Vec<f32> = d2.to_vec();
        grid_dists.sort_by(f32::total_cmp);

        let mut brute: Vec<f32> = (0..n)
            .filter(|&j| j != i)
            .map(|j| {
                let dx = px[j] - px[i];
                let dy = py[j] - py[i];
                let dz = pz[j] - pz[i];
                dx * dx + dy * dy + dz * dz
            })
            .collect();
        brute.sort_by(f32::total_cmp);
        for (g, b) in grid_dists.iter().zip(brute.iter().take(7)) {
            assert!(
                (g - b).abs() < 1e-4,
                "mismatch at agent {i}: grid={g} brute={b}"
            );
        }
    }
}

#[test]
fn determinism_identical_state_hashes() {
    let mut a = FlockWorld::with_params(
        FlockPreset::StarlingMurmurationRibbon,
        FlockPreset::StarlingMurmurationRibbon.default_params(),
        2_000,
        1337,
    )
    .unwrap();
    let mut b = FlockWorld::with_params(
        FlockPreset::StarlingMurmurationRibbon,
        FlockPreset::StarlingMurmurationRibbon.default_params(),
        2_000,
        1337,
    )
    .unwrap();
    for _ in 0..40 {
        a.step(1.0 / 60.0);
        b.step(1.0 / 60.0);
    }
    assert_eq!(a.buffers().state_hash_u64(), b.buffers().state_hash_u64());
}

#[test]
fn flock_block_and_snapshot_roundtrip() {
    let world = FlockWorld::with_params(
        FlockPreset::FishMillingTorus,
        FlockPreset::FishMillingTorus.default_params(),
        512,
        7,
    )
    .unwrap();
    let mut block = FlockBlock::new(world);
    let snap = block.snapshot();
    for _ in 0..10 {
        block.step(&FlockBlockInput::default()).unwrap();
    }
    let after_first = block.output().metrics.state_hash_u64;
    block.restore(&snap);
    for _ in 0..10 {
        block.step(&FlockBlockInput::default()).unwrap();
    }
    assert_eq!(after_first, block.output().metrics.state_hash_u64);
}

#[test]
fn geodetic_placement_roundtrip() {
    let anchor = Geodetic {
        lat_rad: 39.158_f64.to_radians(),
        lon_rad: (-75.524_f64).to_radians(),
        height_m: 120.0,
    };
    let place = GeodeticPlacement::at(anchor);
    let local = Vec3::new(18.5, 9.2, -14.7);
    let ecef = place.local_to_ecef(local);
    let back = place.ecef_to_local(ecef);
    assert!((back - local).length() < 1e-2, "got {back:?} vs {local:?}");
}

#[test]
fn starling_murmuration_and_ism_order_parameters() {
    let ribbon = FlockWorld::new(FlockPreset::StarlingMurmurationRibbon, 2_500, 42).unwrap();
    let rm = ribbon.compute_metrics();
    writeln!(std::io::stderr(), "RIBBON: {rm:?}").unwrap();
    assert!(
        rm.bank_stddev_rad > 0.25,
        "expected banking stddev > 0.25 rad, got {}",
        rm.bank_stddev_rad
    );
    assert!(
        rm.polarization > 0.20,
        "ribbon collapsed: {}",
        rm.polarization
    );

    let ism = FlockWorld::new(FlockPreset::StarlingTurnWaveIsm, 2_500, 42).unwrap();
    let im = ism.compute_metrics();
    let b = ism.buffers();
    let cx = ism.centroid().x;
    let mut left_bank = 0.0_f64;
    let mut left_n = 0usize;
    let mut right_bank = 0.0_f64;
    let mut right_n = 0usize;
    for (&px, &bk) in b.pos_x.iter().zip(b.bank_rad.iter()) {
        if px < cx - 5.0 {
            left_bank += f64::from(bk.abs());
            left_n += 1;
        } else if px > cx + 5.0 {
            right_bank += f64::from(bk.abs());
            right_n += 1;
        }
    }
    let left_mean = left_bank / (left_n.max(1) as f64);
    let right_mean = right_bank / (right_n.max(1) as f64);
    writeln!(
        std::io::stderr(),
        "ISM: {im:?} left_bank={left_mean:.3} right_bank={right_mean:.3}"
    )
    .unwrap();
    assert!(
        (right_mean - left_mean).abs() > 0.08 || im.bank_stddev_rad > 0.18,
        "expected visible turn-wave gradient: left={left_mean} right={right_mean} std={}",
        im.bank_stddev_rad
    );
}

#[test]
fn predator_split_and_fountain_vacuole() {
    let falcon = FlockWorld::new(FlockPreset::FalconPredatorSplit, 2_500, 42).unwrap();
    let fm = falcon.compute_metrics();
    let fv = fm.predator_vacuole_radius_m.unwrap_or(0.0);
    writeln!(std::io::stderr(), "FALCON: {fm:?}").unwrap();

    let fountain = FlockWorld::new(FlockPreset::FishFountainVacuole, 2_500, 42).unwrap();
    let hm = fountain.compute_metrics();
    let hv = hm.predator_vacuole_radius_m.unwrap_or(0.0);
    writeln!(std::io::stderr(), "FOUNTAIN: {hm:?}").unwrap();

    assert!(fv >= 6.0, "expected falcon vacuole >= 6.0m, got {fv}");
    assert!(
        hv >= 5.0,
        "expected fish fountain vacuole >= 5.0m, got {hv}"
    );
    assert!(
        hm.polarization >= 0.65,
        "expected fish fountain polarization >= 0.65, got {}",
        hm.polarization
    );
}

#[test]
fn fish_torus_stream_and_boids_baseline() {
    let torus = FlockWorld::new(FlockPreset::FishMillingTorus, 2_500, 42).unwrap();
    let tm = torus.compute_metrics();
    writeln!(std::io::stderr(), "TORUS: {tm:?}").unwrap();
    assert!(
        tm.milling_rotation >= 0.72,
        "expected torus milling >= 0.72, got {}",
        tm.milling_rotation
    );
    assert!(
        tm.polarization <= 0.25,
        "expected torus polarization <= 0.25, got {}",
        tm.polarization
    );

    let stream = FlockWorld::new(FlockPreset::FishParallelStream, 2_500, 42).unwrap();
    let sm = stream.compute_metrics();
    writeln!(std::io::stderr(), "STREAM: {sm:?}").unwrap();
    assert!(
        sm.polarization >= 0.85,
        "expected stream polarization >= 0.85, got {}",
        sm.polarization
    );

    let boids = FlockWorld::new(FlockPreset::ClassicBoidsBaseline, 2_500, 42).unwrap();
    let bm = boids.compute_metrics();
    writeln!(std::io::stderr(), "BOIDS: {bm:?}").unwrap();
    assert!(bm.mean_speed_mps > 3.0);
}

#[test]
fn scaling_benchmark_and_10k_budget() {
    let samples = run_scaling_benchmark();
    assert_eq!(samples.len(), 6);
    for s in &samples {
        writeln!(
            std::io::stderr(),
            "BENCH N={:5}: mean={:.3} ms  p95={:.3} ms  fps={:.1}  hash={:#x}",
            s.agent_count,
            s.mean_step_ms,
            s.p95_step_ms,
            s.physics_fps,
            s.state_hash_u64
        )
        .unwrap();
    }
    let mut world = FlockWorld::with_params(
        FlockPreset::StarlingMurmurationRibbon,
        FlockPreset::StarlingMurmurationRibbon.default_params(),
        DEFAULT_AGENT_COUNT,
        42,
    )
    .unwrap();
    for _ in 0..8 {
        world.step(1.0 / 60.0);
    }
    let t0 = std::time::Instant::now();
    for _ in 0..20 {
        world.step(1.0 / 60.0);
    }
    let avg_ms = t0.elapsed().as_secs_f64() * 1_000.0 / 20.0;
    writeln!(std::io::stderr(), "10K AVERAGE STEP: {avg_ms:.3} ms").unwrap();
    if !cfg!(debug_assertions) {
        assert!(
            avg_ms < 8.0,
            "expected < 8.0 ms at 10k release, got {avg_ms}"
        );
    }
}

#[test]
fn video_trajectories_have_zero_teleports() {
    let dt = 1.0 / 60.0;
    let mut falcon = FlockWorld::with_params(
        FlockPreset::FalconPredatorSplit,
        FlockPreset::FalconPredatorSplit.default_params(),
        600,
        42,
    )
    .unwrap();
    let mut prev = falcon.predator().unwrap().pos;
    let mut max_jump = 0.0_f32;
    let mut close_passes = 0usize;
    let mut in_core = false;
    for _ in 0..660 {
        falcon.step(dt);
        let p = falcon.predator().unwrap().pos;
        max_jump = max_jump.max((p - prev).length());
        let dist_c = (p - falcon.centroid()).length();
        if dist_c < 9.0 && !in_core {
            close_passes += 1;
            in_core = true;
        } else if dist_c > 15.0 {
            in_core = false;
        }
        prev = p;
    }
    writeln!(
        std::io::stderr(),
        "FALCON 11s: max_step_jump={max_jump:.3}m close_passes={close_passes}"
    )
    .unwrap();
    assert!(max_jump < 2.0, "falcon teleported: {max_jump}m in one step");
    assert!(
        close_passes >= 2,
        "expected >=2 stoops in 11s, got {close_passes}"
    );
}

#[test]
fn fish_schools_stay_clean_over_video_duration() {
    let dt = 1.0 / 60.0;
    let mut fountain = FlockWorld::with_params(
        FlockPreset::FishFountainVacuole,
        FlockPreset::FishFountainVacuole.default_params(),
        600,
        42,
    )
    .unwrap();
    let mut fprev = fountain.predator().unwrap().pos;
    let mut fmax = 0.0_f32;
    for _ in 0..600 {
        fountain.step(dt);
        let p = fountain.predator().unwrap().pos;
        fmax = fmax.max((p - fprev).length());
        fprev = p;
    }
    let fm_end = fountain.compute_metrics();
    writeln!(
        std::io::stderr(),
        "FOUNTAIN 10s: max_jump={fmax:.3}m P={:.3} vac={:.2}m extent={:?}",
        fm_end.polarization,
        fm_end.predator_vacuole_radius_m.unwrap_or(0.0),
        fm_end.bounding_extent_m
    )
    .unwrap();
    assert!(
        fmax < 1.0,
        "pelagic predator teleported: {fmax}m in one step"
    );
    assert!(
        fm_end.polarization >= 0.70,
        "fountain nose piled up: P={}",
        fm_end.polarization
    );

    let mut stream = FlockWorld::with_params(
        FlockPreset::FishParallelStream,
        FlockPreset::FishParallelStream.default_params(),
        600,
        42,
    )
    .unwrap();
    for _ in 0..480 {
        stream.step(dt);
    }
    let sm_end = stream.compute_metrics();
    let aspect = sm_end.bounding_extent_m[0] / sm_end.bounding_extent_m[2].max(1.0);
    writeln!(
        std::io::stderr(),
        "STREAM 8s: P={:.3} aspect={aspect:.2} extent={:?}",
        sm_end.polarization,
        sm_end.bounding_extent_m
    )
    .unwrap();
    assert!(
        sm_end.polarization >= 0.88,
        "stream piled up: P={}",
        sm_end.polarization
    );
    assert!(aspect >= 1.8, "stream lost elongation: aspect={aspect}");
}
