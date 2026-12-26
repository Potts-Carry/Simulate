//! Dense avionics faceplates shared by the flight deck and the mission-cabin racks: black
//! Dzus-mounted panels carrying toggles, knobs, guarded switches, lamps, keys, round meters,
//! readouts, and engraved white legends.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use crate::drawing::INCH_M;
use crate::mesh::{MeshBuilder, Wp3dMaterial, Wp3dMeshPrim, Wp3dPartRole, fixed, glowing, mat};

/// Thickness of a Dzus-mounted faceplate, metres.
const PLATE_M: f32 = 0.0024;
/// Satin black control panel paint.
pub(crate) const FACEPLATE_BLACK: Wp3dMaterial = mat([0.022, 0.023, 0.025], 0.06, 0.52);

const FITTING_METAL: Wp3dMaterial = mat([0.46, 0.45, 0.42], 0.80, 0.32);
const KNOB_BLACK: Wp3dMaterial = mat([0.014, 0.014, 0.016], 0.02, 0.44);
const LEGEND_WHITE: Wp3dMaterial = mat([0.62, 0.62, 0.58], 0.0, 0.70);
const LEGEND_BLACK: Wp3dMaterial = mat([0.016, 0.016, 0.017], 0.0, 0.66);
const COVER_RED: Wp3dMaterial = mat([0.19, 0.024, 0.020], 0.04, 0.44);
const LENS_AMBER: Wp3dMaterial = glowing([0.42, 0.20, 0.03], [0.34, 0.15, 0.015]);
const LENS_GREEN: Wp3dMaterial = glowing([0.05, 0.30, 0.10], [0.03, 0.24, 0.07]);
const DIAL_FACE: Wp3dMaterial = mat([0.012, 0.012, 0.014], 0.0, 0.85);

/// A flat mounting surface addressed in inches along `right` and `up`; it faces `right x up`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Face {
    origin: Vec3,
    right: Vec3,
    up: Vec3,
}

impl Face {
    /// Face through `origin` (metres), with `up` squared off against `right`.
    pub(crate) fn new(origin: Vec3, right: Vec3, up: Vec3) -> Self {
        let right = right.normalize_or(Vec3::X);
        let up = (up - right * up.dot(right)).normalize_or(Vec3::Z);
        Self { origin, right, up }
    }

    /// Outward unit normal, toward the crew.
    pub(crate) fn normal(self) -> Vec3 {
        self.right.cross(self.up)
    }

    /// Unit vector along the face's own right.
    pub(crate) fn right_axis(self) -> Vec3 {
        self.right
    }

    /// Unit vector along the face's own up.
    pub(crate) fn up_axis(self) -> Vec3 {
        self.up
    }

    /// Point on the bare surface at `[x, y]` inches from the origin.
    pub(crate) fn at(self, [x, y]: [f32; 2]) -> Vec3 {
        self.origin + (self.right * x + self.up * y) * INCH_M
    }

    /// Point on the front of a faceplate mounted at `[x, y]` inches.
    pub(crate) fn on_plate(self, xy: [f32; 2]) -> Vec3 {
        self.at(xy) + self.normal() * PLATE_M
    }
}

/// Solid with straight edges between `corners`, inches, from `low` to `high` metres above `f`.
pub(crate) fn outline_block(
    mesh: &mut MeshBuilder,
    f: Face,
    corners: &[[f32; 2]],
    [low, high]: [f32; 2],
) {
    let n = f.normal();
    let ring =
        |height: f32| -> Vec<Vec3> { corners.iter().map(|&c| f.at(c) + n * height).collect() };
    let (bottom, top) = (ring(low), ring(high));
    let centre = top.iter().copied().sum::<Vec3>() / top.len() as f32;
    mesh.polygon(&top, n);
    mesh.polygon(&bottom, -n);
    let next = |ring: &[Vec3]| -> Vec<Vec3> {
        let after = ring.iter().copied().cycle().skip(1);
        after.take(ring.len()).collect()
    };
    let (next_top, next_bottom) = (next(&top), next(&bottom));
    for ((&a, b), (&c, d)) in top.iter().zip(next_top).zip(bottom.iter().zip(next_bottom)) {
        mesh.polygon(&[a, b, d, c], (a + b) * 0.5 - centre);
    }
}

/// What a [`PanelKit::bank`] mostly carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bank {
    /// Rows of toggles with a few guards and lamps.
    Switches,
    /// Rotary selectors with a few toggles.
    Selectors,
    /// Push-pull circuit breakers.
    Breakers,
    /// Square push keys.
    Keys,
    /// Small round meters over selector knobs.
    Meters,
}

impl Bank {
    /// Control pitch `[across, up]`, inches.
    const fn pitch(self) -> [f32; 2] {
        match self {
            Self::Switches => [0.92, 1.30],
            Self::Selectors => [1.35, 1.45],
            Self::Breakers => [0.72, 0.82],
            Self::Keys => [0.62, 0.58],
            Self::Meters => [2.05, 2.15],
        }
    }
}

/// Meshes of a set of faceplates, one per finish.
#[derive(Default)]
pub(crate) struct PanelKit {
    /// Opens out the control pitch and simplifies lettering, for panels never read close to.
    coarse: bool,
    plates: MeshBuilder,
    metal: MeshBuilder,
    black: MeshBuilder,
    white: MeshBuilder,
    /// Lettering and detent ticks on the plates themselves.
    ink: MeshBuilder,
    red: MeshBuilder,
    amber: MeshBuilder,
    green: MeshBuilder,
    faces: MeshBuilder,
}

/// Repeatable pseudo-random number in `0..n` for control `(i, j)` of a bank at `xy`.
fn pick(xy: [f32; 2], i: u32, j: u32, n: u32) -> u32 {
    let [x, y] = xy.map(|v| (v * 16.0).round() as i32 as u32);
    let mut h = x
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.wrapping_mul(0x85EB_CA77))
        .wrapping_add(i.wrapping_mul(0xC2B2_AE3D))
        .wrapping_add(j.wrapping_mul(0x27D4_EB2F));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h % n.max(1)
}

impl PanelKit {
    /// Kit for panels seen from across the cabin.
    pub(crate) fn coarse() -> Self {
        Self {
            coarse: true,
            ..Self::default()
        }
    }

    /// Bare faceplate `size` inches, centred at `xy`, with a Dzus stud near each corner.
    pub(crate) fn plate(&mut self, f: Face, xy: [f32; 2], [w, h]: [f32; 2]) {
        let n = f.normal();
        let half = |v: f32| (0.5 * v - 0.03) * INCH_M;
        self.plates.casting(
            f.at(xy) + n * (0.5 * PLATE_M),
            f.right * half(w),
            f.up * half(h),
            n * (0.5 * PLATE_M),
            0.0022,
        );
        let [x, y] = xy;
        for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let stud = [x + sx * (0.5 * w - 0.20), y + sy * (0.5 * h - 0.20)];
            let turn = 0.4 + sx * 0.9 + sy * 0.5;
            self.metal.screw(f.on_plate(stud), n, 0.0026, turn);
        }
    }

    /// Faceplate with straight edges between `corners`, inches, screwed down near each one.
    pub(crate) fn plate_outline(&mut self, f: Face, corners: &[[f32; 2]]) {
        outline_block(&mut self.plates, f, corners, [0.0, PLATE_M]);
        let middle = corners.iter().map(|&c| Vec2::from(c)).sum::<Vec2>() / corners.len() as f32;
        for (turn, &corner) in (0_u8..).zip(corners) {
            let inward = (middle - Vec2::from(corner)).normalize_or_zero() * 0.32;
            let stud = f.on_plate((Vec2::from(corner) + inward).to_array());
            let turn = 0.4 + 0.9 * f32::from(turn);
            self.metal.screw(stud, f.normal(), 0.0026, turn);
        }
    }

    /// Engraved legend `width` inches long: one block per character, unreadable by design.
    pub(crate) fn legend(&mut self, f: Face, [x, y]: [f32; 2], width: f32) {
        const CELL: f32 = 0.085;
        if self.coarse {
            let n = f.normal();
            let c = f.on_plate([x, y]) + n * 0.0002;
            let (u, v) = (f.right * (0.44 * width * INCH_M), f.up * (0.026 * INCH_M));
            self.ink
                .polygon(&[c - u - v, c + u - v, c + u + v, c - u + v], n);
            return;
        }
        let count = (width / CELL).round().clamp(1.0, 60.0) as u32;
        let n = f.normal();
        for i in 0..count {
            let kind = pick([x, y], i, 7, 6);
            if kind == 0 {
                continue;
            }
            let cx = x + (i as f32 + 0.5 - 0.5 * count as f32) * CELL;
            let half_w = if kind == 1 { 0.010 } else { 0.026 };
            let c = f.on_plate([cx, y]) + n * 0.0002;
            let (u, v) = (f.right * half_w * INCH_M, f.up * 0.036 * INCH_M);
            self.ink
                .polygon(&[c - u - v, c + u - v, c + u + v, c - u + v], n);
        }
    }

    /// Printed line from `a` to `b`, inches.
    pub(crate) fn rule(&mut self, f: Face, a: [f32; 2], b: [f32; 2]) {
        let (n, a, b) = (f.normal(), f.on_plate(a), f.on_plate(b));
        let along = (b - a).normalize_or_zero() * 0.0005;
        let side = n.cross(along);
        let ends = [
            a - along - side,
            b + along - side,
            b + along + side,
            a - along + side,
        ];
        self.ink.polygon(&ends.map(|p| p + n * 0.0002), n);
    }

    /// Bat toggle with its legend.
    pub(crate) fn toggle(&mut self, f: Face, [x, y]: [f32; 2]) {
        let lean = if pick([x, y], 1, 1, 3) == 0 {
            -0.35
        } else {
            0.35
        };
        self.metal
            .toggle(f.on_plate([x, y]), f.normal(), f.up * lean, 0.92);
        self.legend(f, [x, y + 0.48], 0.45);
    }

    /// Toggle under a hinged red guard.
    pub(crate) fn guard(&mut self, f: Face, [x, y]: [f32; 2]) {
        let n = f.normal();
        self.red.casting(
            f.on_plate([x, y]) + n * 0.0085,
            f.right * 0.0075,
            f.up * 0.0155,
            n * 0.0085,
            0.003,
        );
        self.legend(f, [x, y + 0.82], 0.6);
    }

    /// Rotary selector of radius `r` inches with a white index and detent ticks.
    pub(crate) fn knob(&mut self, f: Face, [x, y]: [f32; 2], r: f32) {
        let n = f.normal();
        let base = f.on_plate([x, y]);
        let radius = r * INCH_M;
        let depth = (1.25 * radius).min(0.016);
        let flutes = if self.coarse { 7 } else { 12 };
        self.black.fluted(base, n, radius, depth, flutes);
        let a = -2.0 + 0.8 * pick([x, y], 2, 3, 6) as f32;
        let dir = f.up * a.cos() + f.right * a.sin();
        let side = n.cross(dir);
        self.white.slab(
            base + n * depth + dir * (0.45 * radius),
            dir * (0.42 * radius),
            side * 0.0006,
            n * 0.0002,
        );
        for k in 0..5_u32 {
            let t = -2.0 + k as f32;
            let d = f.up * t.cos() + f.right * t.sin();
            self.ink.slab(
                base + d * (1.45 * radius),
                d * (0.16 * radius),
                n.cross(d) * 0.0004,
                n * 0.0002,
            );
        }
        self.legend(f, [x, y + 2.0 * r], 2.2 * r);
    }

    /// Small domed indicator lamp, amber or green.
    pub(crate) fn lamp(&mut self, f: Face, xy: [f32; 2], amber: bool) {
        let n = f.normal();
        let base = f.on_plate(xy);
        self.metal.tube(base, base + n * 0.0022, 0.0052, 0.0048, 9);
        let lens = if amber {
            &mut self.amber
        } else {
            &mut self.green
        };
        lens.ellipsoid(base + n * 0.0022, Vec3::splat(0.0036), 8, 4);
    }

    /// Raised black case of radius `r` inches round a meter or a printed dial.
    pub(crate) fn gauge_case(&mut self, f: Face, xy: [f32; 2], r: f32) {
        let radius = r * INCH_M;
        self.black.revolve(
            f.on_plate(xy),
            f.normal(),
            &[
                [0.0, radius],
                [0.0035, radius],
                [0.0045, 0.95 * radius],
                [0.0040, 0.86 * radius],
                [0.0012, 0.84 * radius],
                [0.0, radius],
            ],
            28,
        );
    }

    /// White pointer at `angle` radians on a dial of radius `r` inches, over a black hub.
    pub(crate) fn hand(&mut self, f: Face, xy: [f32; 2], r: f32, angle: f32) {
        let n = f.normal();
        let base = f.on_plate(xy);
        let radius = r * INCH_M;
        let d = f.up * angle.cos() + f.right * angle.sin();
        self.white.slab(
            base + n * 0.0026 + d * (0.24 * radius),
            d * (0.42 * radius),
            n.cross(d) * (0.035 * radius),
            n * 0.0002,
        );
        self.black
            .tube(base, base + n * 0.0032, 0.12 * radius, 0.10 * radius, 12);
    }

    /// Round meter of radius `r` inches with graduations and a pointer at `angle` radians.
    pub(crate) fn meter(&mut self, f: Face, xy: [f32; 2], r: f32, angle: f32) {
        let n = f.normal();
        let base = f.on_plate(xy);
        let radius = r * INCH_M;
        self.gauge_case(f, xy, r);
        let clock = |a: f32| f.up * a.cos() + f.right * a.sin();
        let rim: Vec<Vec3> = (0..28)
            .map(|i| base + n * 0.0014 + clock(TAU * i as f32 / 28.0) * (0.85 * radius))
            .collect();
        self.faces.polygon(&rim, n);
        for k in 0..11_u32 {
            let d = clock(-2.3 + 0.46 * k as f32);
            let len = if k % 5 == 0 { 0.13 } else { 0.07 };
            self.white.slab(
                base + n * 0.0016 + d * ((0.80 - 0.5 * len) * radius),
                d * (0.5 * len * radius),
                n.cross(d) * (0.018 * radius),
                n * 0.0001,
            );
        }
        self.hand(f, xy, r, angle);
    }

    /// Dark digital window `size` inches with a lit row of segments.
    pub(crate) fn readout(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let n = f.normal();
        self.faces.slab(
            f.on_plate([x, y]) + n * 0.0008,
            f.right * (0.5 * w * INCH_M),
            f.up * (0.5 * h * INCH_M),
            n * 0.0008,
        );
        let digit = (0.55 * h).min(0.34);
        let count = ((0.8 * w / digit).floor()).clamp(1.0, 12.0) as u32;
        for i in 0..count {
            let cx = x + (i as f32 + 0.5 - 0.5 * count as f32) * digit;
            let c = f.on_plate([cx, y]) + n * 0.0018;
            let tall = f.up * (0.40 * digit * INCH_M);
            for sx in [-0.26_f32, 0.26] {
                if pick([x, y], i, sx.to_bits(), 4) != 0 {
                    self.amber.slab(
                        c + f.right * (sx * digit * INCH_M),
                        tall,
                        f.right * (0.04 * digit * INCH_M),
                        n * 0.0001,
                    );
                }
            }
            self.amber.slab(
                c,
                f.right * (0.22 * digit * INCH_M),
                f.up * (0.04 * digit * INCH_M),
                n * 0.0001,
            );
        }
    }

    /// Square push key with a legend on its cap.
    fn key(&mut self, f: Face, xy: [f32; 2]) {
        let n = f.normal();
        self.black.casting(
            f.on_plate(xy) + n * 0.0016,
            f.right * (0.21 * INCH_M),
            f.up * (0.19 * INCH_M),
            n * 0.0016,
            0.0016,
        );
        let c = f.on_plate(xy) + n * 0.0034;
        let (u, v) = (f.right * 0.0022, f.up * 0.0012);
        self.white
            .polygon(&[c - u - v, c + u - v, c + u + v, c - u + v], n);
    }

    /// Push-pull breaker with a white amperage cap.
    fn breaker(&mut self, f: Face, xy: [f32; 2]) {
        let n = f.normal();
        let base = f.on_plate(xy);
        self.metal.tube(base, base + n * 0.0018, 0.0058, 0.0056, 7);
        self.black.tube(base, base + n * 0.0072, 0.0042, 0.0038, 7);
        let [x, y] = xy;
        self.legend(f, [x, y + 0.34], 0.34);
    }

    /// Faceplate `size` inches at `xy`, filled edge to edge with controls of one kind.
    pub(crate) fn bank(&mut self, f: Face, xy: [f32; 2], size: [f32; 2], kind: Bank) {
        self.plate(f, xy, size);
        let ([x, y], [w, h]) = (xy, size);
        let open = if self.coarse && kind != Bank::Keys {
            1.35
        } else {
            1.0
        };
        let [px, py] = kind.pitch().map(|p| p * open);
        let cols = ((w - 0.45) / px).floor().max(1.0) as u32;
        let rows = ((h - 0.55) / py).floor().max(1.0) as u32;
        for j in 0..rows {
            for i in 0..cols {
                let p = [
                    x + (i as f32 + 0.5 - 0.5 * cols as f32) * px,
                    y + (j as f32 + 0.5 - 0.5 * rows as f32) * py - 0.12,
                ];
                self.control(f, p, kind, pick(xy, i, j, 12));
            }
        }
    }

    fn control(&mut self, f: Face, p: [f32; 2], kind: Bank, roll: u32) {
        match (kind, roll) {
            (Bank::Breakers, 0) | (Bank::Keys, 0) | (Bank::Switches, 0) => {
                self.legend(f, p, 0.5);
            }
            (Bank::Breakers, _) => self.breaker(f, p),
            (Bank::Keys, _) => self.key(f, p),
            (Bank::Switches, 1) => self.guard(f, p),
            (Bank::Switches | Bank::Selectors, 2) => self.lamp(f, p, true),
            (Bank::Switches, 3) => self.lamp(f, p, false),
            (Bank::Switches, 4) | (Bank::Selectors, 5..) => self.knob(f, p, 0.30),
            (Bank::Switches | Bank::Selectors, _) => self.toggle(f, p),
            (Bank::Meters, _) => self.meter(f, p, 0.86, -2.0 + 0.32 * roll as f32),
        }
    }

    /// One prim per finish under `prefix`, with the plates themselves in `finish`. Pale plates
    /// are lettered in black.
    pub(crate) fn into_prims(self, prefix: &str, finish: Wp3dMaterial) -> Vec<Wp3dMeshPrim> {
        let [r, g, b] = finish.diffuse_rgb;
        let ink = if r + g + b > 0.36 {
            LEGEND_BLACK
        } else {
            LEGEND_WHITE
        };
        [
            ("Plates", finish, self.plates),
            ("Fittings", FITTING_METAL, self.metal),
            ("Knobs", KNOB_BLACK, self.black),
            ("Marks", LEGEND_WHITE, self.white),
            ("Legends", ink, self.ink),
            ("Guards", COVER_RED, self.red),
            ("AmberLenses", LENS_AMBER, self.amber),
            ("GreenLenses", LENS_GREEN, self.green),
            ("MeterFaces", DIAL_FACE, self.faces),
        ]
        .into_iter()
        .filter(|(_, _, mesh)| !mesh.is_empty())
        .map(|(name, material, mesh)| {
            fixed(
                &format!("{prefix}{name}"),
                Wp3dPartRole::CabinInterior,
                material,
                mesh,
            )
        })
        .collect()
    }
}
