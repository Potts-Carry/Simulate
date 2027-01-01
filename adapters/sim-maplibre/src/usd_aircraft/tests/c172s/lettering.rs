//! Lettering of the plates, and the marks that the block alphabet alone does not hold.

use super::{BuiltinAirframe, PartSurface, TestError, UsdAircraftAsset};
use crate::usd_aircraft::dials::{Cut, Inscription, attach_pack};

/// Spans of light ink along one row of a printed plate.
fn runs(row: &[u8]) -> Vec<[usize; 2]> {
    let mut runs: Vec<[usize; 2]> = Vec::new();
    for (x, _) in row.chunks(4).enumerate().filter(|(_, p)| p[0] > 120) {
        match runs.last_mut() {
            Some([_, end]) if *end + 1 == x => *end = x,
            _ => runs.push([x, x]),
        }
    }
    runs
}

#[test]
fn a_direct_to_key_shows_a_letter_with_an_arrow_through_it() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let atlas = asset.display_atlas().ok_or("no printed plates")?;
    let (w, h) = atlas.size();
    let pixels = atlas.levels().first().ok_or("no full size level")?;
    let keys: Vec<_> = asset
        .parts()
        .iter()
        .filter(|p| p.prim_path.ends_with("/Keys/DirectTo/Legend"))
        .collect();
    assert_eq!(keys.len(), 2);
    for key in keys {
        let PartSurface::Display { uv_rect, .. } = key.surface else {
            return Err(format!("{} is not lettered", key.prim_path).into());
        };
        let [u, v, du, dv] = uv_rect;
        let [x, y, dx, dy] =
            [u * w as f32, v * h as f32, du * w as f32, dv * h as f32].map(|s| s.round() as usize);
        let rows: Vec<_> = (y..y + dy)
            .map(|r| runs(&pixels[4 * (r * w as usize + x)..][..4 * dx]))
            .collect();
        let inked: Vec<_> = (0..dy).filter(|&r| !rows[r].is_empty()).collect();
        let (top, bottom) = (inked[0], inked[inked.len() - 1]);
        let [upper, middle] = [5, 2].map(|part| &rows[top + (bottom - top) / part]);
        assert_eq!(upper.len(), 2, "{} has no open bowl", key.prim_path);
        assert_eq!(middle.len(), 1, "{} has no shaft", key.prim_path);
        let letter = upper[1][1] - upper[0][0];
        let [tail, tip] = middle[0];
        assert!(tail + letter / 5 < upper[0][0], "{} tail", key.prim_path);
        assert!(tip > upper[1][1] + letter / 2, "{} tip", key.prim_path);
        assert!(tail > 0 && tip + 1 < dx, "{} is cut off", key.prim_path);
        // The head narrows toward the tip, so the arrow points right.
        let height = |column: usize| {
            let lit = |row: &&Vec<[usize; 2]>| row.iter().any(|r| r[0] <= column && column <= r[1]);
            rows.iter().filter(lit).count()
        };
        assert!(height(tip - letter / 3) > 2 * height(tip - 1));
    }
    Ok(())
}

#[test]
fn a_placard_without_any_instruments_gets_lettering() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let mut part = asset
        .parts()
        .iter()
        .find(|p| p.prim_path.ends_with("/Placards/Master"))
        .ok_or("missing master legend")?
        .clone();
    part.surface = PartSurface::Material;
    let plate = Inscription {
        path: part.prim_path.clone(),
        text: "MASTER".to_owned(),
        ink_edges: Vec::new(),
        stencil_srgb: None,
    };
    let mut parts = vec![part];
    let pack = sim_pack::builtin_c172s_package()?;
    let ink = pack.instrument_pack().ok_or("no instrument pack")?;
    let mut screens = Cut::default();
    let ink = attach_pack(
        &mut parts,
        ink,
        vec![plate],
        Default::default(),
        &[],
        &mut screens,
    );
    assert!(ink.is_some());
    assert!(
        parts
            .iter()
            .any(|p| matches!(p.surface, PartSurface::Display { .. }))
    );
    Ok(())
}
