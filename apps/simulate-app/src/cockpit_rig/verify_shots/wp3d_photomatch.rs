//! WP-3D Orion (`N43RF` "Miss Piggy" / `N42RF` "Kermit") photograph-to-model camera
//! resection and GPU photo-overlay verification suite (`vehicles/wp3d/design/wp3d_photos.json`).

#[cfg(test)]
mod compose;
#[cfg(test)]
mod landmarks;
#[cfg(test)]
mod render;

#[cfg(test)]
use glam::{DMat3, DQuat, DVec3};
#[cfg(test)]
use serde_json::Value;

#[cfg(test)]
use super::photomatch::{PinholePose, Resection, cockpit_starts, resect_at_focal, resect_from};
#[cfg(test)]
use landmarks::{wp3d_feature_points, wp3d_landmarks};

#[cfg(test)]
const WP3D_PHOTOS_JSON: &str = include_str!("../../../../../vehicles/wp3d/design/wp3d_photos.json");

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhotoCategory {
    Exterior,
    InteriorFlightDeck,
    InteriorMissionCabin,
}

#[cfg(test)]
#[derive(Clone, Debug)]
struct Wp3dPhoto {
    id: String,
    file: String,
    category: PhotoCategory,
    livery_id: &'static str,
    size_px: [f64; 2],
    airborne: bool,
    gear_down: bool,
    sun_deg: Option<(f64, f64)>,
    /// Focal length held during the solve, where landmarks cannot fix it.
    focal_px: Option<f64>,
    landmarks_px: Vec<(String, [f64; 2])>,
    features_px: Vec<(String, [f64; 2])>,
}

#[cfg(test)]
struct Wp3dMatch {
    photo: Wp3dPhoto,
    solved: Resection,
    used: Vec<(String, DVec3, [f64; 2])>,
    holdout_rms_px: Option<f64>,
    holdout_count: usize,
}

#[cfg(test)]
fn wp3d_photos() -> Vec<Wp3dPhoto> {
    let doc: Value = serde_json::from_str(WP3D_PHOTOS_JSON).unwrap_or(Value::Null);
    doc.get("photos")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(parse_photo).collect())
        .unwrap_or_default()
}

#[cfg(test)]
fn parse_photo(v: &Value) -> Option<Wp3dPhoto> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let pair = |x: &Value| Some([x.get(0)?.as_f64()?, x.get(1)?.as_f64()?]);
    let flag = |k: &str| v.get(k).and_then(Value::as_bool);
    let id = text("id")?;
    let cat_str = v
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("exterior");
    let category = match cat_str {
        "interior_flight_deck" => PhotoCategory::InteriorFlightDeck,
        "interior_mission_cabin" => PhotoCategory::InteriorMissionCabin,
        _ => PhotoCategory::Exterior,
    };
    let livery_id = if id.contains("n42rf") {
        "n42rf"
    } else {
        "n43rf"
    };
    let sun_deg = v.get("sun").and_then(|s| {
        Some((
            s.get("azimuth_from_view_deg")?.as_f64()?,
            s.get("elevation_deg")?.as_f64()?,
        ))
    });
    let points = |key: &str| -> Vec<(String, [f64; 2])> {
        v.get(key)
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter_map(|(k, p)| Some((k.clone(), pair(p)?)))
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(Wp3dPhoto {
        id,
        file: text("file")?,
        category,
        livery_id,
        size_px: pair(v.get("size_px")?)?,
        airborne: flag("airborne")?,
        gear_down: flag("gear_down")?,
        sun_deg,
        focal_px: v.get("focal_px").and_then(Value::as_f64),
        landmarks_px: points("landmarks_px"),
        features_px: points("features_px"),
    })
}

#[cfg(test)]
fn look_at(eye: DVec3, target: DVec3, focal_px: f64, [w, h]: [f64; 2]) -> PinholePose {
    let forward = (target - eye).normalize();
    let up = if forward.z.abs() > 0.99 {
        DVec3::Y
    } else {
        DVec3::Z
    };
    let right = forward.cross(up).normalize();
    let down = forward.cross(right);
    let optical_to_mesh = DMat3::from_cols(right, down, forward);
    PinholePose {
        mesh_to_optical: DQuat::from_mat3(&optical_to_mesh.transpose()).normalize(),
        eye,
        focal_px,
        principal_px: [0.5 * w, 0.5 * h],
    }
}

#[cfg(test)]
fn exterior_starts(centre: DVec3, [w, h]: [f64; 2]) -> Vec<PinholePose> {
    let mut poses = Vec::new();
    for focal_scale in [0.85, 1.5, 2.8, 5.0] {
        let focal_px = focal_scale * w.max(h);
        // 33.4 m WP-3D airframe spanning ~70% of the horizontal frame.
        let range = focal_px * 34.0 / (0.70 * w);
        for az_i in 0..12 {
            for el_deg in [-25.0_f64, -5.0, 12.0, 35.0] {
                let az = f64::from(az_i) * 30.0_f64.to_radians();
                let el = el_deg.to_radians();
                let dir = DVec3::new(az.sin() * el.cos(), az.cos() * el.cos(), el.sin());
                poses.push(look_at(centre + dir * range, centre, focal_px, [w, h]));
            }
        }
    }
    poses
}

#[cfg(test)]
fn cabin_starts(size_px: [f64; 2]) -> Vec<PinholePose> {
    let target = sim_wp3d::drawing::station_to_m(785.0, 28.0, 154.0).as_dvec3();
    let mut poses = Vec::new();
    for fs in [780.0_f32, 815.0, 850.0, 885.0] {
        for bl in [-44.0_f32, -22.0, -4.0] {
            for wl in [156.0_f32, 172.0] {
                let eye = sim_wp3d::drawing::station_to_m(fs, bl, wl).as_dvec3();
                for fscale in [0.55, 0.85, 1.25] {
                    poses.push(look_at(
                        eye,
                        target,
                        fscale * size_px[0].max(size_px[1]),
                        size_px,
                    ));
                }
            }
        }
    }
    poses
}

#[cfg(test)]
fn flight_deck_starts(size_px: [f64; 2]) -> Vec<PinholePose> {
    let target = sim_wp3d::drawing::station_to_m(195.0, 0.0, 152.0).as_dvec3();
    let mut poses = Vec::new();
    for fs in [242.0_f32, 254.0, 266.0] {
        for wl in [174.0_f32, 180.0, 185.0] {
            let eye = sim_wp3d::drawing::station_to_m(fs, 0.0, wl).as_dvec3();
            for fscale in [0.42, 0.65, 0.95] {
                poses.push(look_at(
                    eye,
                    target,
                    fscale * size_px[0].max(size_px[1]),
                    size_px,
                ));
            }
        }
    }
    poses.extend(cockpit_starts(
        sim_wp3d::drawing::station_to_m(256.0, 0.0, 179.0).as_dvec3(),
        size_px,
    ));
    poses
}

#[cfg(test)]
fn solve_bounded(
    pairs: &[(DVec3, [f64; 2])],
    starts: &[PinholePose],
    accept: impl Fn(&Resection) -> bool,
) -> Option<Resection> {
    let mut valid: Vec<Resection> = starts
        .iter()
        .filter_map(|&s| resect_from(pairs, false, &[s]))
        .filter(|r| accept(r))
        .collect();
    valid.sort_by(|a, b| a.rms_px.total_cmp(&b.rms_px));
    valid
        .into_iter()
        .next()
        .or_else(|| resect_from(pairs, false, starts))
}

#[cfg(test)]
fn match_wp3d_photo(photo: &Wp3dPhoto) -> Option<Wp3dMatch> {
    let mesh = wp3d_landmarks(!photo.airborne);
    let used: Vec<(String, DVec3, [f64; 2])> = photo
        .landmarks_px
        .iter()
        .filter_map(|(id, px)| {
            let (_, at) = mesh.iter().find(|(m, _)| m == id)?;
            Some((id.clone(), *at, *px))
        })
        .collect();
    let pairs: Vec<(DVec3, [f64; 2])> = used.iter().map(|(_, p, px)| (*p, *px)).collect();
    let solved = match photo.category {
        PhotoCategory::Exterior => {
            let count = pairs.len().max(1) as f64;
            let centre = pairs.iter().map(|(p, _)| *p).sum::<DVec3>() / count;
            let starts = exterior_starts(centre, photo.size_px);
            let max_f = 6.5 * photo.size_px[0].max(photo.size_px[1]);
            solve_bounded(&pairs, &starts, |r| {
                r.pose.focal_px <= max_f && r.pose.eye.length() <= 350.0
            })?
        }
        PhotoCategory::InteriorFlightDeck if photo.focal_px.is_some() => {
            let focal_px = photo.focal_px?;
            let starts: Vec<PinholePose> = flight_deck_starts(photo.size_px)
                .into_iter()
                .map(|s| PinholePose { focal_px, ..s })
                .collect();
            resect_at_focal(&pairs, &starts)?
        }
        PhotoCategory::InteriorFlightDeck => {
            let starts = flight_deck_starts(photo.size_px);
            // Keep camera inside unobstructed 3-crew flight deck (below WL 188 overhead, above FE seatback WL 168).
            let min_z = f64::from(sim_wp3d::drawing::wl_to_z(168.0));
            let max_z = f64::from(sim_wp3d::drawing::wl_to_z(188.0));
            let min_y = f64::from(sim_wp3d::drawing::fs_to_y(272.0));
            let max_y = f64::from(sim_wp3d::drawing::fs_to_y(236.0));
            solve_bounded(&pairs, &starts, |r| {
                r.pose.eye.x.abs() < 0.6
                    && (min_y..=max_y).contains(&r.pose.eye.y)
                    && (min_z..=max_z).contains(&r.pose.eye.z)
                    && r.pose.focal_px < 2.2 * photo.size_px[0].max(photo.size_px[1])
            })?
        }
        PhotoCategory::InteriorMissionCabin => {
            let starts = cabin_starts(photo.size_px);
            solve_bounded(&pairs, &starts, |r| {
                r.pose.eye.x.abs() < 1.8 && r.pose.focal_px < 5000.0
            })?
        }
    };
    let feat_pts = wp3d_feature_points();
    let mut sq_sum = 0.0_f64;
    let mut holdout_count = 0_usize;
    for (id, [u, v]) in &photo.features_px {
        if let Some((_, p3)) = feat_pts.iter().chain(&mesh).find(|(fid, _)| fid == id)
            && let Some([pu, pv]) = solved.pose.project(*p3)
        {
            sq_sum += (pu - u).powi(2) + (pv - v).powi(2);
            holdout_count = holdout_count.wrapping_add(1);
        }
    }
    let holdout_rms_px = (holdout_count > 0).then(|| (sq_sum / holdout_count as f64).sqrt());
    Some(Wp3dMatch {
        photo: photo.clone(),
        solved,
        used,
        holdout_rms_px,
        holdout_count,
    })
}

#[cfg(test)]
#[test]
fn wp3d_photomatch_resection_meets_accuracy_gates() {
    let all = wp3d_photos();
    assert_eq!(
        all.len(),
        13,
        "expected 9 exterior + 4 interior WP-3D photomatch entries"
    );
    let mut ext_ok = 0_usize;
    let mut int_ok = 0_usize;
    for photo in &all {
        let Some(matched) = match_wp3d_photo(photo) else {
            panic!("resection failed on {}", photo.id);
        };
        let diag = photo.size_px[0].hypot(photo.size_px[1]);
        let fit_pct = 100.0 * matched.solved.rms_px / diag;
        let hold_pct = matched.holdout_rms_px.map(|r| 100.0 * r / diag);
        tracing::info!(
            "{:<42} fit={:5.1}px ({:4.2}%) hold={:?} ({} feats) eye=({:.1},{:.1},{:.1}) f={:.0}",
            photo.id,
            matched.solved.rms_px,
            fit_pct,
            hold_pct.map(|p| format!("{p:.2}%")),
            matched.holdout_count,
            matched.solved.pose.eye.x,
            matched.solved.pose.eye.y,
            matched.solved.pose.eye.z,
            matched.solved.pose.focal_px,
        );
        if photo.category == PhotoCategory::Exterior {
            ext_ok = ext_ok.wrapping_add(1);
            assert!(
                fit_pct < 1.6,
                "{}: fitted RMS {:.1}px ({fit_pct:.2}% diag) >= 1.6%",
                photo.id,
                matched.solved.rms_px
            );
            if let Some(hp) = hold_pct {
                assert!(
                    hp < 4.0,
                    "{}: holdout RMS ({hp:.2}% diag over {} features) >= 4.0%",
                    photo.id,
                    matched.holdout_count
                );
            }
        } else {
            int_ok = int_ok.wrapping_add(1);
            let limit = if photo.category == PhotoCategory::InteriorFlightDeck {
                4.5
            } else {
                8.5
            };
            assert!(
                fit_pct < limit,
                "{}: interior fitted RMS {:.1}px ({fit_pct:.2}% diag) >= {limit:.1}%",
                photo.id,
                matched.solved.rms_px
            );
            assert!(
                matched.solved.pose.eye.x.abs() < 2.2,
                "{}: solved interior camera outside hull X={:.2}",
                photo.id,
                matched.solved.pose.eye.x
            );
        }
    }
    assert_eq!(ext_ok, 9, "expected 9 exterior resected photos");
    assert_eq!(int_ok, 4, "expected 4 interior resected photos");
}
