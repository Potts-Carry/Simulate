use glam::camera::rh;

use super::*;

fn forward_camera() -> Mat4 {
    let view = rh::view::look_to_mat4(Vec3::ZERO, Vec3::Y, Vec3::Z);
    rh::proj::directx::perspective(1.1, 1.6, 0.1, 500.0) * view
}

#[test]
fn a_flat_surface_projects_the_same_point_as_the_virtual_eye() -> Result<(), &'static str> {
    let bounds = Vec4::new(2.0, 35.0, -2.0, 6.3);
    let level = -8.0;
    let view = fit(forward_camera(), bounds, level).ok_or("missing reflected camera")?;
    let clip = Mat4::from_cols_array_2d(&view.clip_from_enu);
    let centre = bounds.truncate();
    let axis = Vec4::from_array(view.axis_level).truncate();
    for offset in [Vec3::ZERO, Vec3::X * 5.3, Vec3::new(-1.0, 2.0, 0.5)] {
        let part = centre + offset;
        let mirrored = part.with_z(2.0 * level - part.z);
        let hit = mirrored * (level / mirrored.z);
        let ray = hit.with_z(-level).normalize();
        let projected = hit + ray * ((centre - hit).dot(axis) / ray.dot(axis));
        let direct = clip.project_point3(part);
        let via_water = clip.project_point3(projected);
        assert!(direct.abs().max_element() <= 1.0 && direct.z >= 0.0);
        assert!(direct.truncate().distance(via_water.truncate()) < 1e-5);
    }
    Ok(())
}

#[test]
fn out_of_view_and_submerged_aircraft_need_no_draw() {
    let clip = forward_camera();
    let bounds = Vec4::new(0.0, 32.0, -3.0, 6.0);
    assert!(fit(clip, bounds, -8.0).is_some());
    assert!(fit(clip, bounds, -45.0).is_none());
    assert!(fit(clip, bounds, -2.0).is_none());
    assert!(fit(clip, bounds.with_y(-25.0), -8.0).is_none());
    assert!(fit(clip, bounds.with_y(250.0), -8.0).is_none());
}

#[test]
fn patch_follows_specular_point_and_checks_a_changed_level() {
    // The eye is 8 m above water and the centre only 2 m. The ray hits
    // 80% of the way to the aircraft, well beyond the midpoint cell.
    let lookup = |x: f32| if x > 0.75 { Some(-8.0) } else { Some(-7.5) };
    assert_eq!(reflecting_level(-6.0, lookup), Some(-8.0));
    assert_eq!(
        reflecting_level(6.0, |x| (x <= 0.5).then_some(-2.0)),
        Some(-2.0)
    );
    assert_eq!(reflecting_level(6.0, |x| (x >= 0.5).then_some(-2.0)), None);
    assert_eq!(reflecting_level(-6.0, |_| Some(-5.0)), None);
    assert_eq!(
        reflecting_level(0.0, |x| (x == 0.5).then_some(-2.0)),
        Some(-2.0)
    );
}

#[test]
fn close_range_covers_the_entire_above_water_cap() -> Result<(), &'static str> {
    for (level, centre) in [
        (-2.0, Vec3::ZERO),
        (-2.0, Vec3::new(-0.5, 1.0, -0.6)),
        (-2.0, Vec3::new(1.0, 4.7, -0.5)),
        (-0.11, Vec3::new(1.0, 1.0, 0.2)),
        (-0.11, Vec3::new(0.0, 6.15, 0.2)),
    ] {
        let bounds = centre.extend(6.0);
        let view = fit(forward_camera(), bounds, level).ok_or("missing close-range view")?;
        let clip = Mat4::from_cols_array_2d(&view.clip_from_enu);
        let axis = Vec4::from_array(view.axis_level).truncate();
        let eye = Vec3::Z * (2.0 * level);
        assert!((clip * eye.extend(1.0)).z < 0.0);
        for i in 0..=24 {
            let z = level + (centre.z + bounds.w - level) * i as f32 / 24.0;
            let radius = (bounds.w.powi(2) - (z - centre.z).powi(2)).max(0.0).sqrt();
            for j in 0..64 {
                let (s, c) = (std::f32::consts::TAU * j as f32 / 64.0).sin_cos();
                let part = centre.with_z(z) + Vec3::new(c, s, 0.0) * radius;
                let vertex = clip * part.extend(1.0);
                assert!(vertex.w > 0.0 && vertex.z >= 0.0 && vertex.z <= vertex.w);
                assert!(vertex.truncate().truncate().abs().max_element() <= vertex.w);
                let hit = eye.lerp(part, -level / (z - eye.z));
                let ray = (part - eye).normalize();
                let t = (centre - hit).dot(axis) / ray.dot(axis);
                assert!(t > 0.0);
                let uv = clip.project_point3(hit + ray * t).truncate();
                assert!(uv.distance(clip.project_point3(part).truncate()) < 1e-4);
            }
        }
    }
    Ok(())
}

#[test]
fn projection_is_continuous_across_the_old_dropout_and_crop_thresholds() {
    let eye = -4.0 * Vec3::Z;
    let radius = 6.0;
    let axis = Vec3::new(0.0, 0.8, 0.6);
    for threshold in [1.0, 1.02, 1.05, 1.25] {
        let project = |ratio| camera::projection(eye, axis * (ratio * radius), radius);
        let (before, a) = project(threshold - 1e-6);
        let (after, b) = project(threshold + 1e-6);
        assert!(a.distance(b) < 0.001);
        for delta in [Vec3::ZERO, Vec3::X * 5.0, Vec3::Z * 4.0] {
            let point = eye + axis * (threshold * radius) + delta;
            assert!(
                before
                    .project_point3(point)
                    .distance(after.project_point3(point))
                    < 0.001
            );
        }
    }
}
