//! Rack units seen in the campaign photographs of 2004 to 2010: patch panels, clocks, disk
//! chassis, storage doors, shelves, and the paired tubes of the forward-facing tower
//! (`csl_2008_pushing_buttons`, `csl_2008_N43RF_interior_during_preflight`).

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::faceplate::{Bank, Face};
use crate::mesh::fair_curve;
use crate::mission_cabin::materials::inches;

use super::RackKit;

/// Leads looped on a patch panel, as `(upper socket, lower socket)`.
const LEADS: [(u32, u32); 7] = [(0, 5), (2, 3), (4, 11), (7, 8), (9, 14), (12, 10), (15, 13)];

impl RackKit {
    /// Patch panel: two rows of sockets with short leads looped between them.
    pub(super) fn patch(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        self.black.plate(f, [x, y], [w, h]);
        let n = f.normal();
        let socket = |i: u32, row: f32| [x + (i as f32 / 15.0 - 0.5) * (w - 2.4), y + row * h];
        for i in 0..16_u32 {
            for row in [0.24_f32, -0.22] {
                let base = f.on_plate(socket(i, row));
                self.steel
                    .tube(base, base + n * inches(0.12), 0.0045, 0.0045, 8);
            }
        }
        for (k, (from, to)) in LEADS.into_iter().enumerate() {
            let (a, b) = (f.at(socket(from, 0.24)), f.at(socket(to, -0.22)));
            let drop = f.up_axis() * inches(0.5 + 0.35 * k as f32);
            let out = n * inches(0.9 + 0.12 * k as f32);
            let lead = [a, a + out, a.lerp(b, 0.5) + out - drop, b + out, b];
            let mesh = if k % 3 == 0 {
                &mut self.yellow
            } else {
                &mut self.bezel
            };
            mesh.conduit(&fair_curve(&lead, 4), inches(0.09), 6);
        }
    }

    /// Two time displays over a row of knobs.
    pub(super) fn clocks(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        self.grey.plate(f, [x, y], [w, h]);
        for side in [-1.0_f32, 1.0] {
            let at = [x + side * 0.22 * w, y + 0.18 * h];
            self.black.readout(f, at, [0.36 * w, 0.42 * h]);
        }
        for i in 0..7_u32 {
            let px = x + (i as f32 / 6.0 - 0.5) * 0.8 * w;
            self.grey.knob(f, [px, y - 0.28 * h], 0.17);
        }
        self.handles(f, [x, y], [w, h]);
    }

    /// Light grey computer chassis with drive slots and a row of vents, stacked to fill the bay.
    pub(super) fn drives(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        const SLOTS: [[f32; 4]; 3] = [
            [0.20, 0.24, 0.42, 0.16],
            [0.20, 0.02, 0.42, 0.12],
            [-0.30, 0.10, 0.24, 0.30],
        ];
        let count = (h / 5.6).round().max(1.0);
        let tall = h / count;
        for i in 0..count as u32 {
            let cy = y - 0.5 * h + (i as f32 + 0.5) * tall;
            let case = [w, tall - 0.12, 0.6];
            Self::block(&mut self.office, f, [x, cy], case, 0.45, 0.12);
            for [dx, dy, sw, sh] in SLOTS {
                let slot = [x + dx * w, cy + dy * tall];
                let size = [sw * w, sh * tall, 0.1];
                Self::block(&mut self.bezel, f, slot, size, 0.49, 0.04);
            }
            for k in 0..12_u32 {
                let vent = [x + (k as f32 / 11.0 - 0.5) * 0.84 * w, cy - 0.31 * tall];
                Self::mark(&mut self.shadow, f, vent, [0.36, 0.14 * tall], 0.47);
            }
            self.black
                .lamp(f, [x + 0.45 * w, cy - 0.10 * tall], i % 2 == 0);
            self.handles(f, [x, cy], [w, tall]);
        }
    }

    /// Cream storage door with a keyhole latch and rounded corners.
    pub(super) fn door(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let n = f.normal();
        let leaf = [w - 0.3, h - 0.3, 0.4];
        Self::leaf(&mut self.cream, f, [x, y], leaf, 0.42, 0.5);
        let latch = [x + 0.04 * w, y + 0.18 * h];
        Self::block(&mut self.shadow, f, latch, [0.45, 1.3, 0.06], 0.45, 0.2);
        let lock = f.at([latch[0], latch[1] + 0.35]);
        self.steel.tube(
            lock + n * inches(0.44),
            lock + n * inches(0.50),
            inches(0.42),
            inches(0.40),
            14,
        );
        for sx in [-1.0_f32, 1.0] {
            for sy in [-1.0_f32, 1.0] {
                let at = [x + sx * (0.5 * w - 0.8), y + sy * (0.5 * h - 0.8)];
                self.metal
                    .screw(f.at(at) + n * inches(0.42), n, 0.0034, sx + sy);
            }
        }
    }

    /// Open shelf holding a lashed instrument, with its leads run off to one side.
    pub(super) fn shelf(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let n = f.normal();
        let floor = y - 0.5 * h + 0.2;
        Self::block(&mut self.metal, f, [x, floor], [w, 0.25, 1.2], 0.2, 0.05);
        let (bw, bh) = (0.62 * w, 0.62 * h);
        let mid = [x - 0.12 * w, floor + 0.2 + 0.5 * bh];
        Self::block(&mut self.office, f, mid, [bw, bh, 0.8], 0.0, 0.2);
        self.grey
            .bank(f, mid, [0.94 * bw, 0.86 * bh], Bank::Selectors);
        for side in [-0.47_f32, 0.47] {
            let strap = [mid[0] + side * bw, mid[1]];
            let size = [0.7, bh + 0.2, 0.1];
            Self::block(&mut self.yellow, f, strap, size, 0.14, 0.03);
        }
        for k in 0..4_u32 {
            let k = k as f32;
            let from = [mid[0] + 0.46 * bw, mid[1] + (0.30 - 0.2 * k) * bh];
            let path = [
                f.at(from),
                f.at([from[0] + 1.2, from[1]]) + n * inches(0.7 - 0.1 * k),
                f.at([x + 0.34 * w + 0.3 * k, y]) + n * inches(0.2),
                f.at([x + 0.44 * w - 0.3 * k, y - 0.45 * h]) - n * inches(0.2),
            ];
            let radius = inches(0.10 + 0.03 * (k % 2.0));
            self.bezel.conduit(&fair_curve(&path, 4), radius, 6);
        }
    }

    /// Two unlit studio tubes side by side in black cases, centred at `xy`.
    pub(in crate::mission_cabin) fn twin_screens(&mut self, f: Face, [x, y]: [f32; 2]) {
        let n = f.normal();
        for side in [-1.0_f32, 1.0] {
            let cx = x + side * 4.7;
            Self::block(&mut self.bezel, f, [cx, y], [9.2, 7.6, 1.0], 1.0, 0.35);
            self.shadow.slab(
                f.at([cx - 0.5, y + 0.4]) + n * inches(1.02),
                f.right_axis() * inches(3.3),
                f.up_axis() * inches(2.6),
                n * 0.0004,
            );
            for k in 0..5_u32 {
                let at = f.at([cx - 2.6 + 1.1 * k as f32, y - 3.1]) + n * inches(1.0);
                self.steel.tube(at, at + n * inches(0.18), 0.0045, 0.004, 9);
            }
        }
    }

    /// Holes of the mounting rails either side of a bay `w` inches wide, from `low` to `high`.
    pub(super) fn drilled_rails(&mut self, f: Face, x: f32, w: f32, [low, high]: [f32; 2]) {
        let n = f.normal();
        let count = ((high - low) / 1.25) as u32;
        for side in [-1.0_f32, 1.0] {
            let rx = x + side * (0.5 * w + 0.36);
            for i in 0..count {
                let base = f.at([rx, low + 0.6 + 1.25 * i as f32]) + n * 0.0002;
                let rim: Vec<Vec3> = (0..6)
                    .map(|k| {
                        let (s, c) = (TAU * k as f32 / 6.0).sin_cos();
                        base + (f.right_axis() * c + f.up_axis() * s) * inches(0.13)
                    })
                    .collect();
                self.shadow.polygon(&rim, n);
            }
        }
    }

    /// Gooseneck lamp rising from `foot` and bending towards `aim`.
    pub(in crate::mission_cabin) fn gooseneck(&mut self, foot: Vec3, aim: Vec3) {
        let aim = aim.normalize_or(Vec3::NEG_Z);
        let level = Vec3::new(aim.x, aim.y, 0.0);
        let path: Vec<Vec3> = (0..=16_u32)
            .map(|i| {
                let (s, c) = (0.85 * PI * i as f32 / 16.0).sin_cos();
                foot + level * inches(4.4 * (1.0 - c)) + Vec3::Z * inches(5.0 * s)
            })
            .collect();
        self.bezel.conduit(&path, inches(0.20), 8);
        let tip = path.last().copied().unwrap_or(foot);
        let mouth = tip + aim * inches(2.0);
        self.bezel.tube(tip, mouth, inches(0.6), inches(1.15), 18);
        let lens = inches(0.95);
        self.steel
            .tube(mouth, mouth + aim * inches(0.03), lens, lens, 18);
    }
}
