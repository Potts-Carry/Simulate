//! Laptops, printers, instruments, binders, and papers on the rack tops (`cabin_03`, `cabin_07`,
//! `csl_2004_at_work_looking_forward`).

use glam::Vec3;

use crate::faceplate::{Bank, Face};
use crate::mission_cabin::materials::inches;

use super::RackKit;

impl RackKit {
    /// Laptop lashed to a rack top at `[x, up]` inches on `f`, `back` inches behind the front.
    pub(in crate::mission_cabin) fn laptop(
        &mut self,
        f: Face,
        [x, y]: [f32; 2],
        back: f32,
        lit: bool,
    ) {
        let base = f.at([x, y + 0.45]) - f.normal() * inches(back);
        let (r, u, n) = (f.right_axis(), f.up_axis(), f.normal());
        self.office.casting(
            base,
            r * inches(6.6),
            n * inches(4.6),
            u * inches(0.45),
            inches(0.2),
        );
        let lid_up = (u - n * 0.32).normalize();
        let lid = base - n * inches(4.4) + lid_up * inches(5.0);
        let out = r.cross(lid_up);
        self.bezel.casting(
            lid,
            r * inches(6.6),
            lid_up * inches(4.8),
            out * inches(0.3),
            inches(0.2),
        );
        let (across, up) = (r * inches(6.0), lid_up * inches(4.1));
        if lit {
            self.screens
                .label_quad(lid + out * inches(0.33), across, up);
        } else {
            self.shadow
                .slab(lid + out * inches(0.31), across, up, out * 0.0003);
        }
        let keys = Face::new(base + u * inches(0.46) + n * inches(0.6), r, -n);
        self.black.bank(keys, [0.0, 0.0], [11.6, 5.0], Bank::Keys);
    }

    /// Office printer strapped to a rack top.
    pub(in crate::mission_cabin) fn printer(&mut self, f: Face, [x, y]: [f32; 2], back: f32) {
        let at = Face::new(
            f.at([x, y]) - f.normal() * inches(back),
            f.right_axis(),
            f.up_axis(),
        );
        Self::block(
            &mut self.office,
            at,
            [0.0, 3.0],
            [17.0, 6.0, 13.0],
            0.0,
            0.6,
        );
        Self::block(
            &mut self.office,
            at,
            [0.0, 8.2],
            [17.4, 3.2, 14.0],
            0.4,
            0.8,
        );
        Self::block(&mut self.bezel, at, [0.0, 5.7], [14.0, 1.6, 12.0], 0.1, 0.2);
        Self::block(&mut self.paper, at, [0.0, 5.3], [9.0, 0.3, 11.0], 1.6, 0.05);
        let panel = Face::new(
            at.at([1.0, 9.0]) + at.normal() * inches(0.55),
            at.right_axis(),
            at.up_axis() - at.normal() * 0.4,
        );
        self.black.bank(panel, [0.0, 0.0], [9.0, 1.7], Bank::Keys);
    }

    /// Instrument `[width, height, depth]` lashed to a rack top at `[x, y]` on `f`.
    pub(in crate::mission_cabin) fn chassis_on_top(
        &mut self,
        f: Face,
        [x, y]: [f32; 2],
        [w, h, d]: [f32; 3],
    ) {
        let mid = [x, y + 0.3 + 0.5 * h];
        Self::block(&mut self.office, f, mid, [w, h, d], -0.8, 0.3);
        let front = Face::new(
            f.at([0.0, 0.0]) - f.normal() * inches(0.8),
            f.right_axis(),
            f.up_axis(),
        );
        self.grey
            .bank(front, mid, [w - 0.5, h - 0.4], Bank::Selectors);
        for side in [-0.36_f32, 0.36] {
            let strap = [x + side * w, y + 0.32 + 0.5 * h];
            let size = [1.0, h + 0.14, d + 0.2];
            Self::block(&mut self.bezel, f, strap, size, -0.72, 0.05);
        }
    }

    /// Row of ring binders standing on a rack top from `[x, y]` to the right, `back` inches
    /// behind the front, each `thick` inches across.
    pub(in crate::mission_cabin) fn binders(
        &mut self,
        f: Face,
        [x, y]: [f32; 2],
        back: f32,
        thick: &[f32],
    ) {
        let mut left = x;
        for (k, &t) in thick.iter().enumerate() {
            let tall = 11.4 - 0.5 * (k % 3) as f32;
            let mid = [left + 0.5 * t, y + 0.3 + 0.5 * tall];
            let mesh = match k % 4 {
                0 => &mut self.paper,
                1 => &mut self.bezel,
                2 => &mut self.office,
                _ => &mut self.yellow,
            };
            Self::block(mesh, f, mid, [t - 0.08, tall, 9.6], -back, 0.12);
            let label = [mid[0], mid[1] + 1.6];
            let size = [0.7 * t, 3.4, 0.05];
            Self::block(&mut self.paper, f, label, size, 0.03 - back, 0.02);
            left += t;
        }
    }

    /// Loose sheets of paper lying flat at `at`, one at each turn in `degrees`.
    pub(in crate::mission_cabin) fn sheets(&mut self, at: Vec3, degrees: &[f32]) {
        for (k, deg) in degrees.iter().enumerate() {
            let (s, c) = deg.to_radians().sin_cos();
            let (across, along) = (Vec3::new(c, s, 0.0), Vec3::new(-s, c, 0.0));
            let k = k as f32;
            let shift = across * inches(1.7 * k) - along * inches(0.9 * k);
            self.paper.slab(
                at + shift + Vec3::Z * inches(0.05 + 0.03 * k),
                across * inches(4.2),
                along * inches(5.4),
                Vec3::Z * inches(0.012),
            );
        }
    }
}
