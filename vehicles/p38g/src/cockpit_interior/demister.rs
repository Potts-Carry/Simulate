//! Starboard windscreen demister in Z-4986. The open end, elbow,
//! branch window and ferrule are measured in the 788 × 619 scan.
//! Depth puts the tube between the post and the sheet-metal hood.
//! The duct diameter, attachment and hidden feed are estimates.
//! The heating diagram in the P-38H/J/L-1 flight manual (fig. 26)
//! is a proxy for the concealed plumbing.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};

const BODY: f32 = 0.0127;
const BORE: f32 = 0.0118;
const SLOT: Vec3 = Vec3::new(0.251, 0.711, 0.512);
const HALF_LENGTH: f32 = 0.0176;
const SIDES: usize = 48;
const CUT: usize = 5;

fn axis() -> Vec3 {
    Vec3::new(0.475, 0., -0.88).normalize()
}

// Press the sheet inboard of the hot air tube. The measured aft
// rolled edge and the instrument board flange remain undisturbed.
pub(super) fn relief(p: Vec3) -> Vec3 {
    let normal = Vec3::NEG_Y.cross(axis());
    let weight = |value: f32| {
        let t = value.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let width = weight((0.114 - (p.y - SLOT.y).abs()) / 0.084);
    let arc = weight((p.x - 0.182) / 0.054);
    let depth = ((p - SLOT).dot(normal) + 0.021).max(0.);
    p - normal * (width * arc * depth)
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut shell = MeshBuilder::new();
    let mut lining = MeshBuilder::new();
    let mut bands = MeshBuilder::new();
    let mut feet = MeshBuilder::new();
    let top = lead();
    let down = feed();
    segment(&mut shell, &mut lining, &top);
    segment(&mut shell, &mut lining, &down);
    branch(&mut shell, &mut lining, &mut bands);
    if let [a, b, ..] = top.as_slice() {
        mouth(&mut bands, Section::new(*a, *b - *a));
    }
    fittings(&mut bands, &mut feet, &mut lining);
    [
        ("Shell", mat([0.35, 0.35, 0.306], 0.48, 0.42), shell),
        ("Bore", mat([0.029, 0.031, 0.028], 0.07, 0.64), lining),
        ("Rims", mat([0.398, 0.409, 0.38], 0.78, 0.275), bands),
        ("Mount", mat([0.071, 0.073, 0.046], 0.22, 0.54), feet),
    ]
    .into_iter()
    .map(|(suffix, material, mesh)| {
        let mut p = fixed(
            &format!("/P38g/CockpitInterior/Demister/{suffix}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        );
        p.double_sided = true;
        p
    })
    .collect()
}

fn lead() -> Vec<Vec3> {
    let path = [
        [71., 680., 673.],
        [88., 692., 662.],
        [108., 701., 650.],
        [132., 707., 638.],
        [154., 710., 627.],
        [175., 711., 614.],
        [194., 711., 602.],
        [210., 711., 586.],
        [225., 711., 564.],
    ];
    let mut path = path.map(|v| Vec3::from(v) * 0.001).to_vec();
    path.extend([SLOT - axis() * 0.036, SLOT - axis() * HALF_LENGTH]);
    fair_curve(&path, 5)
}

fn feed() -> Vec<Vec3> {
    fair_curve(
        &[
            SLOT + axis() * HALF_LENGTH,
            SLOT + axis() * 0.041,
            Vec3::new(0.282, 0.711, 0.455),
            Vec3::new(0.299, 0.711, 0.426),
            Vec3::new(0.316, 0.711, 0.399),
            Vec3::new(0.332, 0.711, 0.373),
            Vec3::new(0.345, 0.711, 0.354),
            Vec3::new(0.356, 0.711, 0.335),
        ],
        5,
    )
}

struct Section {
    p: Vec3,
    along: Vec3,
    normal: Vec3,
    across: Vec3,
}

impl Section {
    fn new(p: Vec3, direction: Vec3) -> Self {
        let along = direction.normalize_or(axis());
        let across = Vec3::NEG_Y.cross(along).normalize_or(Vec3::X);
        let normal = along.cross(across);
        Self {
            p,
            along,
            normal,
            across,
        }
    }

    fn point(&self, d: f32, r: f32, t: f32) -> Vec3 {
        let (s, c) = (t + 0.31).sin_cos();
        self.p + self.along * d + r * (self.normal * c + self.across * s)
    }

    fn arc(&self, d: f32, r: f32, skip: usize) -> Vec<Vec3> {
        (skip..=SIDES - skip)
            .map(|i| self.point(d, r, TAU * i as f32 / SIDES as f32))
            .collect()
    }
}

fn segment(shell: &mut MeshBuilder, lining: &mut MeshBuilder, path: &[Vec3]) {
    let mut outer = Vec::new();
    let mut inner = Vec::new();
    for (i, &p) in path.iter().enumerate() {
        let before = path.get(i.saturating_sub(1)).copied().unwrap_or(p);
        let after = path.get(i.wrapping_add(1)).copied().unwrap_or(p);
        let section = Section::new(p, after - before);
        outer.push(section.arc(0., BODY, 0));
        inner.push(section.arc(0., BORE, 0));
    }
    shell.loft_open(&outer, Inside::Axis);
    lining.loft_open(&inner, Inside::Axis);
}

fn mouth(metal: &mut MeshBuilder, at: Section) {
    let rings: Vec<_> = [
        (0.003, BODY - 0.0001),
        (0.0026, BODY + 0.00024),
        (0., BODY + 0.00048),
        (-0.00056, BODY + 0.00018),
        (-0.00087, 0.0121),
        (-0.00065, BORE - 0.00024),
        (0., BORE - 0.00042),
        (0.0018, BORE + 0.0001),
    ]
    .into_iter()
    .map(|(d, r)| at.arc(d, r, 0))
    .collect();
    metal.loft_open(&rings, Inside::Axis);
}

fn branch(shell: &mut MeshBuilder, liner: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let at = Section::new(SLOT, axis());
    let a = HALF_LENGTH;
    let cut = TAU * CUT as f32 / SIDES as f32;
    for (mesh, r) in [(shell, BODY), (liner, BORE)] {
        let rows = [at.arc(-a, r, CUT), at.arc(a, r, CUT)];
        mesh.loft_open(&rows, Inside::Axis);
    }
    for sign in [-1., 1.] {
        let side = [
            at.point(-a, BODY, sign * cut),
            at.point(a, BODY, sign * cut),
        ];
        metal.conduit(&side, 0.00107, 10);
        let end: Vec<_> = (0..=CUT * 2)
            .map(|k| at.point(sign * a, BODY, cut * (k as f32 / CUT as f32 - 1.)))
            .collect();
        metal.conduit(&end, 0.00107, 10);
    }
}

fn fittings(metal: &mut MeshBuilder, feet: &mut MeshBuilder, liner: &mut MeshBuilder) {
    let lower = Vec3::new(0.316, 0.711, 0.399);
    let slope = Vec3::new(0.53, 0., -0.848);
    let upper = Vec3::new(0.194, 0.711, 0.602);
    for (p, v, w) in [
        (lower, slope, 0.007),
        (upper, Vec3::new(0.746, 0., -0.666), 0.005),
        (
            Vec3::new(0.156, 0.710, 0.626),
            Vec3::new(0.863, 0.04, -0.50),
            0.002,
        ),
    ] {
        let sec = Section::new(p, v);
        let rings: Vec<_> = [
            (-w - 0.0006, BODY - 0.0004),
            (-w, 0.0139),
            (-w + 0.0011, 0.01424),
            (w - 0.0011, 0.01424),
            (w, 0.0139),
            (w + 0.0006, BODY - 0.0004),
        ]
        .into_iter()
        .map(|(d, r)| sec.arc(d, r, 0))
        .collect();
        metal.loft_open(&rings, Inside::Axis);
    }
    // End the lug on the existing post nut.
    let lug = Vec3::new(0.20695, 0.72122, 0.61922);
    feet.tube(
        upper + (lug - upper).normalize() * BODY,
        lug,
        0.0041,
        0.0023,
        14,
    );

    let tail = Vec3::new(0.356, 0.711, 0.335);
    let start = tail - slope * 0.011;
    liner.tube(start, tail + slope * 0.0001, BORE, BORE, 28);
    metal.tube(start, tail + slope * 0.002, 0.0146, 0.0163, 28);
    coupling(tail, feet, metal);
}

fn coupling(tail: Vec3, feet: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let socket = Vec3::new(0.428, 0.673, 0.277);
    let path = fair_curve(
        &[
            tail,
            Vec3::new(0.365, 0.707, 0.320),
            Vec3::new(0.374, 0.697, 0.305),
            Vec3::new(0.383, 0.683, 0.290),
            Vec3::new(0.394, 0.675, 0.280),
            socket - Vec3::X * 0.020,
            socket,
        ],
        6,
    );
    feet.conduit(&path, 0.0138, 24);
    for pair in path.windows(2).skip(2).step_by(2) {
        if let &[a, b] = pair {
            let along = (b - a).normalize_or(Vec3::X);
            feet.tube(a - along * 0.0011, a + along * 0.0011, 0.0146, 0.0147, 20);
        }
    }
    metal.tube(
        socket - Vec3::X * 0.008,
        socket + Vec3::X * 0.010,
        0.0145,
        0.014,
        32,
    );
    feet.tube(
        socket - Vec3::X * 0.002,
        socket + Vec3::X * 0.004,
        0.0165,
        0.0169,
        32,
    );
    for side in [-1., 1.] {
        let pad = socket + Vec3::Y * side * 0.0167;
        feet.tube(
            pad - Vec3::X * 0.002,
            pad + Vec3::X * 0.008,
            0.005,
            0.005,
            18,
        );
        metal.screw(pad - Vec3::X * 0.002, Vec3::NEG_X, 0.0033, side * 0.44);
    }
}
