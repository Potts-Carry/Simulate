//! What is on the flank of a rack: riveted edges, a joint, a lift-off vent, stuck-on labels, tape,
//! scuffs near the deck, and a cable run (`cabin_03`, `cabin_08`). The photographs show such
//! things on some racks; which rack carries which is an estimate.

use glam::Vec3;

use crate::faceplate::Face;
use crate::mesh::fair_curve;

use super::super::materials::inches;
use super::RackKit;

impl RackKit {
    /// Dresses the side sheet `f` of `[across, tall]` inches, its origin at the lower corner
    /// and its front edge at `front` across. `seed` picks what this one carries.
    pub(super) fn dress_side(&mut self, f: Face, [across, tall]: [f32; 2], front: f32, seed: u32) {
        let inner = if front > 0.5 * across { -1.0 } else { 1.0 };
        let at = |back: f32| front + inner * back;
        let rivets = (tall / 3.1) as u32;
        for i in 0..rivets {
            let y = 1.6 + 3.1 * i as f32;
            for back in [0.8, across - 0.8] {
                Self::mark(&mut self.metal, f, [at(back), y], [0.24, 0.24], 0.02);
            }
        }
        // Joint between the side sheet and its frame, dark with dirt.
        let mid = 0.5 * tall;
        for back in [1.7, across - 1.7] {
            Self::mark(
                &mut self.shadow,
                f,
                [at(back), mid],
                [0.05, tall - 2.4],
                0.02,
            );
        }
        Self::mark(
            &mut self.shadow,
            f,
            [0.5 * across, 1.2],
            [across - 3.4, 0.06],
            0.02,
        );
        match seed % 3 {
            0 => self.vent(f, [at(0.56 * across), 0.80 * tall], 0.42 * across),
            1 => self.side_cables(f, at(across - 4.5), tall),
            _ => self.vent(f, [at(0.5 * across), 0.22 * tall], 0.36 * across),
        }
        self.labels(f, [at(0.30 * across), 0.90 * tall], seed);
        self.scuffs(f, across, seed);
    }

    /// Louvres in a shallow frame held by four screws.
    fn vent(&mut self, f: Face, [x, y]: [f32; 2], w: f32) {
        Self::block(&mut self.cream, f, [x, y], [w + 1.6, 6.6, 0.3], 0.14, 0.12);
        for i in 0..7_u32 {
            let row = y - 2.4 + 0.8 * i as f32;
            Self::mark(&mut self.shadow, f, [x, row], [w, 0.34], 0.16);
        }
        for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let base = f.at([x + sx * (0.5 * w + 0.4), y + sy * 2.9]) + f.normal() * inches(0.14);
            self.metal.screw(base, f.normal(), 0.0028, sx + sy);
        }
    }

    /// Three leads down the side under two saddles.
    fn side_cables(&mut self, f: Face, x: f32, tall: f32) {
        let n = f.normal();
        for k in 0..3_u32 {
            let dx = 0.55 * (k as f32 - 1.0);
            let path: Vec<Vec3> = [0.98_f32, 0.80, 0.55, 0.30, 0.10]
                .into_iter()
                .enumerate()
                .map(|(i, t)| {
                    let wander = 0.22 * (2.1 * i as f32 + 1.7 * k as f32).sin();
                    f.at([x + dx + wander, t * tall]) + n * inches(0.30)
                })
                .collect();
            self.bezel
                .conduit(&fair_curve(&path, 4), inches(0.17 + 0.03 * k as f32), 6);
        }
        for t in [0.72_f32, 0.34] {
            Self::block(&mut self.steel, f, [x, t * tall], [2.6, 0.7, 0.6], 0.6, 0.1);
        }
    }

    /// Plain label plate with lines for its print, and a strip of old tape on some.
    fn labels(&mut self, f: Face, [x, y]: [f32; 2], seed: u32) {
        Self::mark(&mut self.paper, f, [x, y], [3.0, 1.3], 0.03);
        for i in 0..3_u32 {
            let long = 2.3 - 0.5 * ((seed + i) % 3) as f32;
            let row = y + 0.34 - 0.34 * i as f32;
            Self::mark(&mut self.shadow, f, [x, row], [long, 0.09], 0.05);
        }
        if seed % 2 == 0 {
            Self::mark(&mut self.yellow, f, [x, y - 3.2], [2.0, 0.75], 0.03);
        }
    }

    /// Short dark rubs along the foot, where boots and cases knock.
    fn scuffs(&mut self, f: Face, across: f32, seed: u32) {
        for i in 0..5_u32 {
            let t = (0.37 * (seed + 3 * i) as f32).fract();
            let y = 2.2 + 5.5 * (0.61 * (seed + 2 * i) as f32).fract();
            let size = [0.7 + 2.2 * (1.0 - t), 0.05];
            Self::mark(
                &mut self.bezel,
                f,
                [2.5 + (across - 6.0) * t, y],
                size,
                0.02,
            );
        }
    }
}
