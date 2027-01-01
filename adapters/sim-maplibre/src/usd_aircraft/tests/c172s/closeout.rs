//! The bar that shuts the light recess stays hidden between the instrument sheet and the hide.

use super::{DVec3, TestError, UsdAircraftAsset};

const PANEL: &str = "/C172/Cabin/InstrumentPanel";
/// Pitch of the lines of sight, finer than the bar is high.
const PITCH_M: f64 = 0.004;
/// The least the bar keeps behind a face, so that neither shimmers through.
const CLEAR_M: f64 = 0.001;

type Triangle = [DVec3; 3];

/// Every triangle of the parts called `names`, in the aircraft's axes.
fn triangles(asset: &UsdAircraftAsset, names: &[&str]) -> Vec<Triangle> {
    let wanted: Vec<_> = names.iter().map(|n| format!("{PANEL}/{n}")).collect();
    let parts = asset.parts().iter();
    parts
        .filter(|part| wanted.contains(&part.prim_path))
        .flat_map(|part| {
            let place = |index: u32| {
                let local = glam::Vec3::from(part.vertices[index as usize].position).as_dvec3();
                part.rest_to_aircraft.transform_point3(local)
            };
            let corners = part.indices.as_chunks::<3>().0;
            corners.iter().map(move |corner| corner.map(place))
        })
        .collect()
}

/// Station at which a line straight ahead at `x` and `z` first meets one of `triangles`.
fn first_met(triangles: &[Triangle], x: f64, z: f64) -> Option<f64> {
    let met = triangles.iter().filter_map(|&[a, b, c]| {
        let (ab, ac) = (b - a, c - a);
        let det = ab.z * ac.x - ab.x * ac.z;
        if det.abs() < 1e-14 {
            return None;
        }
        let (dx, dz) = (x - a.x, z - a.z);
        let u = (dz * ac.x - dx * ac.z) / det;
        let v = (dx * ab.z - dz * ab.x) / det;
        (u >= 0. && v >= 0. && u + v <= 1.).then_some(a.y + u * ab.y + v * ac.y)
    });
    met.min_by(f64::total_cmp)
}

/// Asserts that no line across `x` and `z`, counted in pitches, meets `bar` before `face`.
/// Past the last of the face the line is held against the station where the face ended.
fn assert_hidden(
    bar: &[Triangle],
    face: &[Triangle],
    x: std::ops::RangeInclusive<i32>,
    z: std::ops::RangeInclusive<i32>,
) {
    let (mut met, mut proud) = (0, Vec::new());
    for x in x.map(|i| f64::from(i) * PITCH_M) {
        let mut front = None;
        for z in z.clone().map(|k| f64::from(k) * PITCH_M) {
            front = first_met(face, x, z).or(front);
            if let (Some(front), Some(seen)) = (front, first_met(bar, x, z)) {
                met += 1;
                if seen < front + CLEAR_M {
                    proud.push(((seen - front) * 1e3, x, z));
                }
            }
        }
    }
    assert!(met > 500, "only {met} lines meet the bar");
    let worst = proud.iter().min_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        proud.is_empty(),
        "{} of {met} lines meet the bar first; worst (mm, x, z) {worst:?}",
        proud.len()
    );
}

#[test]
fn the_closeout_of_the_light_recess_stands_behind_the_sheet() -> Result<(), TestError> {
    for asset in [
        UsdAircraftAsset::embedded_n642sp()?,
        UsdAircraftAsset::embedded_c172s_n172sp()?,
    ] {
        let sheet = triangles(&asset, &["Fascia/Panel", "Fascia/Rack"]);
        let bar = triangles(&asset, &["GlareShield/Closeout"]);
        assert_hidden(&bar, &sheet, -125..=125, 60..=130);
    }
    Ok(())
}

#[test]
fn the_closeout_of_the_light_recess_stays_below_the_hide() -> Result<(), TestError> {
    // The crown between both shoulders, looked at straight down.
    let from_above = |triangle: Triangle| triangle.map(|p| DVec3::new(p.x, -p.z, p.y));
    let of = |asset: &UsdAircraftAsset, name: &str| -> Vec<_> {
        let found = triangles(asset, &[name]);
        found.into_iter().map(from_above).collect()
    };
    let asset = UsdAircraftAsset::embedded_n642sp()?;
    let bar = of(&asset, "GlareShield/Closeout");
    let hide = of(&asset, "GlareShield/Shroud");
    assert_hidden(&bar, &hide, -105..=105, 140..=180);
    Ok(())
}
