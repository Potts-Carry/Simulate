//! Laptops and printers strapped to the rack tops (`cabin_03`, `cabin_07`).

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
}
