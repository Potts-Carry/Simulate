//! Register both returns to the skin facets. In the curved ends
//! the facets diverge from the tangent plane over the width of the cap.

use super::{P38MeshPrim, Section, Vec3};

struct Facet {
    lo: Vec3,
    hi: Vec3,
    a: Vec3,
    ab: Vec3,
    ac: Vec3,
}

impl Facet {
    fn from([a, b, c]: [Vec3; 3]) -> Self {
        let reach = Vec3::splat(0.035);
        Self {
            lo: a.min(b).min(c) - reach,
            hi: a.max(b).max(c) + reach,
            a,
            ab: b - a,
            ac: c - a,
        }
    }

    fn distance(&self, p: Vec3, n: Vec3) -> Option<f32> {
        let q = p - self.a;
        let u = n.cross(self.ac);
        let det = self.ab.dot(u);
        if det.abs() < 1e-10 {
            return None;
        }
        let v = q.cross(self.ab);
        let (s, t) = (q.dot(u) / det, n.dot(v) / det);
        if s < -0.0001 || t < -0.0001 || s + t > 1.0001 {
            return None;
        }
        let delta = self.ac.dot(v) / det;
        (delta.abs() < 0.017).then_some(delta)
    }
}

pub(super) struct Shell(Vec<Facet>);

impl Shell {
    pub(super) fn new(assembly: &[P38MeshPrim]) -> Self {
        let mut facets = Vec::new();
        for prim in assembly {
            if !matches!(
                prim.prim_path.as_str(),
                "/P38g/Gondola/UpperOlive"
                    | "/P38g/Gondola/NoseUpperDeck"
                    | "/P38g/Canopy/Glazing/Rear"
                    | "/P38g/Canopy/Glazing/Windscreen"
            ) {
                continue;
            }
            let to_world = prim.rest_to_aircraft.as_mat4();
            let point = |i: u32| {
                prim.vertices
                    .get(i as usize)
                    .map(|v| to_world.transform_point3(v.position.into()))
            };
            for tri in prim.indices.as_chunks::<3>().0 {
                if let [Some(a), Some(b), Some(c)] = tri.map(point) {
                    let f = Facet::from([a, b, c]);
                    if f.hi.z > 0.3 {
                        facets.push(f);
                    }
                }
            }
        }
        Self(facets)
    }

    fn seat(&self, s: Section) -> Section {
        let candidates: Vec<_> = self
            .0
            .iter()
            .filter(|f| s.lip.cmpge(f.lo).all() && s.lip.cmple(f.hi).all())
            .collect();
        let height = |p| {
            candidates
                .iter()
                .filter_map(|f| f.distance(p, s.out))
                .reduce(f32::max)
                .unwrap_or_default()
        };
        let crown = height(s.lip);
        let adjust = |leg| {
            let span = 0.013;
            // A triangular facet can cross the middle of the strip even
            // though both edges are clear. Keep 0.7 mm of compression.
            let mid = height(s.lip + leg * (span * 0.5));
            let shoulder = height(s.lip + leg * span).max(2. * mid - crown - 0.0014);
            leg + s.out * ((shoulder - crown) / span)
        };
        Section {
            lip: s.lip + s.out * crown,
            glass: adjust(s.glass),
            skin: adjust(s.skin),
            out: s.out,
        }
    }

    pub(super) fn fit(&self, sections: &[Section]) -> Vec<Section> {
        let mut line = Vec::new();
        for pair in sections.windows(2) {
            let &[a, b] = pair else {
                continue;
            };
            let step = if a.lip.x.abs() < 0.275 { 0.0035 } else { 0.012 };
            let count = (a.lip.distance(b.lip) / step).ceil() as usize;
            for i in 0..count {
                let t = i as f32 / count as f32;
                line.push(self.seat(Section {
                    lip: a.lip.lerp(b.lip, t),
                    glass: a.glass.lerp(b.glass, t).normalize(),
                    skin: a.skin.lerp(b.skin, t).normalize(),
                    out: a.out.lerp(b.out, t).normalize(),
                }));
            }
        }
        if let Some(&b) = sections.last() {
            line.push(self.seat(b));
        }
        line
    }
}
