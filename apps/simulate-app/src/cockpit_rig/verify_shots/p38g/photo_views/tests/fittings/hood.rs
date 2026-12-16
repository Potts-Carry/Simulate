//! Cut across the projected cord at marks on each negative. Measuring
//! both silhouettes keeps a wide strip from covering a misplaced centre.

use super::{DVec2, DVec3, p38g_mesh_prims, project, wing_cameras};

const LEFT_ARCH: &[[f64; 2]] = &[
    [30.5, 291.],
    [60.5, 247.],
    [90.5, 204.5],
    [110.5, 178.5],
    [130.5, 161.],
    [160.5, 148.],
    [200.5, 141.5],
    [240.5, 137.],
    [280.5, 131.],
    [310.5, 129.],
    [340.5, 132.5],
    [360.5, 141.],
    [390.5, 168.],
    [418.5, 196.5],
    [450.5, 231.5],
    [474.5, 264.5],
    [489., 296.5],
];

const RIGHT_ARCH: &[[f64; 2]] = &[
    [121., 300.5],
    [140.5, 280.],
    [170.5, 250.],
    [210.5, 212.5],
    [240.5, 189.],
    [264.5, 181.],
    [288.5, 181.5],
    [328.5, 188.],
    [360.5, 193.],
    [392.5, 198.],
    [424.5, 205.],
    [460.5, 220.5],
    [484.5, 236.5],
    [508.5, 261.],
    [532.5, 295.],
    [556.5, 333.],
];

const STARBOARD: &[[f64; 2]] = &[
    [333.5, 241.],
    [341.5, 236.5],
    [349.5, 233.5],
    [357.5, 240.5],
    [369.5, 258.],
    [381.5, 267.],
    [401.5, 274.],
    [417.5, 287.5],
    [429.5, 298.5],
    [441.5, 304.],
    [457.5, 314.5],
];

const PORT: &[[f64; 2]] = &[
    [112.5, 398.],
    [124.5, 394.],
    [136.5, 386.5],
    [148.5, 373.5],
    [160.5, 349.5],
    [172.5, 340.5],
    [184.5, 333.5],
    [200.5, 317.],
    [212.5, 313.5],
    [224.5, 305.],
    [236.5, 298.],
    [263.5, 285.5],
    [272.5, 279.5],
    [281.5, 271.5],
];

fn across(lines: &[[DVec2; 2]], mark: DVec2, tangent: DVec2) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &[a, b] in lines {
        let u = tangent.dot(a - mark);
        let v = tangent.dot(b - mark);
        if (u < 0.) == (v < 0.) {
            continue;
        }
        let offset = tangent.perp_dot(a.lerp(b, u / (u - v)) - mark);
        if offset.abs() < 10. {
            lo = lo.min(offset);
            hi = hi.max(offset);
        }
    }
    ((lo + hi) * 0.5, hi - lo)
}

#[test]
fn both_shoulders_and_both_lower_edges_follow_the_white_binding() {
    let parts = p38g_mesh_prims();
    let traces = [(LEFT_ARCH, STARBOARD), (RIGHT_ARCH, PORT)];
    for ((name, size, camera), (rim, hem)) in wing_cameras().into_iter().zip(traces) {
        for (label, marks) in [("Hem", rim), ("Binding", hem)] {
            let path = format!("/InstrumentHood/{label}");
            let part = parts.iter().find(|p| p.prim_path.ends_with(&path)).unwrap();
            let vertices: Vec<_> = part
                .vertices
                .iter()
                .map(|v| {
                    let world = part
                        .rest_to_aircraft
                        .transform_point3(DVec3::from(v.position.map(f64::from)));
                    project(&camera, size, world)
                })
                .collect();
            let lines: Vec<_> = part
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|tri| {
                    let [a, b, c] = tri.map(|ix| vertices[ix as usize]);
                    [[a, b], [b, c], [c, a]]
                })
                .collect();
            let mut sum = 0.;
            for triple in marks.windows(3) {
                let [a, mid, b] = [triple[0], triple[1], triple[2]].map(DVec2::from);
                let dir = (b - a).normalize();
                let (d, w) = across(&lines, mid, dir);
                assert!(
                    d.abs() < 2. && (2.0..10.).contains(&w),
                    "{name} {label} {mid}: centre {d}, width {w}"
                );
                sum += d * d;
            }
            let rms = (sum / (marks.len() - 2) as f64).sqrt();
            assert!(rms < 1., "{name} {label} RMS {rms}");
        }
    }
}

#[test]
fn the_port_liner_has_the_rivet_pitch_and_slope_in_the_right_negative() {
    let [_, (_, size, camera)] = wing_cameras();
    let parts = p38g_mesh_prims();
    let row = "/PortLiner/Heads";
    for (y, mark) in [
        (0.499, [160.83, 391.55]),
        (0.525, [171.18, 385.71]),
        (0.552, [181.62, 379.56]),
        (0.578, [191.64, 374.04]),
    ] {
        let p = super::midpoint(&parts, row, |p| (p.y - y).abs() < 0.010);
        let px = project(&camera, size, p);
        assert!(px.distance(mark.into()) < 0.8, "{mark:?} at {px}");
    }
}
