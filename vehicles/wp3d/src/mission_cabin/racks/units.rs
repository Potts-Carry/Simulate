//! Everything that fills a rack bay: control panels, receivers, keyboards, chassis, scopes, and
//! cable looms, and the connector strips on the back.

use std::f32::consts::TAU;

use glam::Vec3;

use crate::faceplate::{Bank, Face};
use crate::mesh::fair_curve;
use crate::mission_cabin::materials::inches;

use super::{Finish, RackKit, Unit};

impl RackKit {
    /// Builds one bay item centred at `xy` on `f`.
    pub(super) fn unit(&mut self, f: Face, xy: [f32; 2], size: [f32; 2], unit: Unit) {
        let [w, h] = size;
        let sunk = Face::new(
            f.at([0.0, 0.0]) - f.normal() * inches(0.45),
            f.right_axis(),
            f.up_axis(),
        );
        match unit {
            Unit::Panel(finish, bank) => {
                self.kit(finish).bank(sunk, xy, size, bank);
                self.handles(sunk, xy, size);
            }
            Unit::Blank => Self::block(&mut self.cream, sunk, xy, [w, h, 0.2], 0.12, 0.08),
            Unit::Modules => self.modules(sunk, xy, size),
            Unit::Receiver(finish) => self.receiver(sunk, xy, size, finish),
            Unit::Keyboard => self.keyboard(sunk, xy, size),
            Unit::Chassis => self.chassis(sunk, xy, size),
            Unit::Screen => self.screen(sunk, xy, size),
            Unit::Scope => self.scope(sunk, xy, size),
            Unit::Open => self.looms(sunk, xy, size),
            Unit::Patch => self.patch(sunk, xy, size),
            Unit::Clocks => self.clocks(sunk, xy, size),
            Unit::Drives => self.drives(sunk, xy, size),
            Unit::Door => self.door(sunk, xy, size),
            Unit::Shelf => self.shelf(sunk, xy, size),
            Unit::Fitted => {}
        }
    }

    /// Bow handles at the two ends of a rack unit.
    pub(super) fn handles(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let reach = (0.32 * h).min(1.7);
        for side in [-1.0_f32, 1.0] {
            let hx = x + side * (0.5 * w - 0.55);
            let out = f.normal() * inches(1.25);
            let (a, b) = (f.at([hx, y - reach]), f.at([hx, y + reach]));
            self.steel
                .conduit(&[a, a + out, b + out, b], inches(0.17), 7);
        }
    }

    fn modules(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        let each = w / 4.0;
        for i in 0..4_u32 {
            let cx = x - 0.5 * w + (i as f32 + 0.5) * each;
            self.grey.plate(f, [cx, y], [each - 0.08, h]);
            self.black.readout(f, [cx, y + 0.18 * h], [0.55, 0.34 * h]);
            self.grey.toggle(f, [cx - 1.25, y + 0.20 * h]);
            self.grey.lamp(f, [cx + 1.25, y + 0.28 * h], i % 2 == 0);
            self.black.knob(f, [cx - 1.0, y - 0.24 * h], 0.32);
            self.black.knob(f, [cx + 1.0, y - 0.24 * h], 0.32);
        }
    }

    fn receiver(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2], finish: Finish) {
        self.kit(finish).plate(f, [x, y], [w, h]);
        let n = f.normal();
        let speaker = [x - 0.18 * w, y];
        let r = 0.34 * h;
        for i in 0..7_i32 {
            for j in 0..7_i32 {
                let [dx, dy] = [i, j].map(|v| (v - 3) as f32 / 3.0 * r);
                if dx.hypot(dy) <= r {
                    let base = f.at([speaker[0] + dx, speaker[1] + dy]) + n * 0.0026;
                    self.shadow.tube(base, base + n * 0.0001, 0.0022, 0.0022, 6);
                }
            }
        }
        let kit = self.kit(finish);
        kit.knob(f, [x + 0.10 * w, y - 0.05 * h], 0.42);
        kit.knob(f, [x + 0.27 * w, y - 0.05 * h], 0.30);
        kit.lamp(f, [x + 0.38 * w, y + 0.22 * h], true);
        kit.toggle(f, [x + 0.38 * w, y - 0.18 * h]);
        kit.readout(f, [x - 0.40 * w + 0.6, y + 0.26 * h], [1.9, 0.6]);
        self.handles(f, [x, y], [w, h]);
    }

    fn keyboard(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        Self::block(
            &mut self.cream,
            f,
            [x, y - 0.5 * h + 0.35],
            [w, 0.7, 9.0],
            7.5,
            0.15,
        );
        let deck = Face::new(
            f.at([x, y - 0.5 * h + 0.72]) + f.normal() * inches(4.4),
            f.right_axis(),
            -f.normal() + f.up_axis() * 0.10,
        );
        Self::block(
            &mut self.bezel,
            deck,
            [0.0, 0.0],
            [w - 1.2, 5.4, 0.7],
            0.7,
            0.15,
        );
        let keys = Face::new(
            deck.at([0.0, 0.0]) + deck.normal() * inches(0.62),
            deck.right_axis(),
            deck.up_axis(),
        );
        self.black
            .bank(keys, [0.0, 0.0], [w - 1.8, 4.6], Bank::Keys);
    }

    fn chassis(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        Self::block(&mut self.bezel, f, [x, y], [w, h, 0.4], 0.25, 0.1);
        let rows = ((h - 1.4) / 0.42).max(1.0) as u32;
        for i in 0..rows {
            let yy = y - 0.5 * h + 0.8 + 0.42 * i as f32;
            Self::block(
                &mut self.shadow,
                f,
                [x + 0.18 * w, yy],
                [0.46 * w, 0.17, 0.1],
                0.29,
                0.02,
            );
        }
        self.black.lamp(f, [x - 0.30 * w, y + 0.28 * h], false);
        self.black.toggle(f, [x - 0.36 * w, y - 0.1 * h]);
        self.handles(f, [x, y], [w, h]);
    }

    fn screen(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        Self::block(&mut self.bezel, f, [x, y], [w, h, 0.9], 0.6, 0.25);
        let glass = f.at([x, y + 0.05 * h]) + f.normal() * inches(0.61);
        self.shadow.slab(
            glass,
            f.right_axis() * inches(0.42 * w),
            f.up_axis() * inches(0.38 * h),
            f.normal() * 0.0004,
        );
        self.black
            .legend(f, [x, y - 0.5 * h + 0.5], (0.2 * w).min(3.0));
    }

    fn scope(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        self.grey.plate(f, [x, y], [w, h]);
        let left = [x - 0.23 * w, y];
        Self::block(&mut self.bezel, f, left, [0.42 * w, 0.8 * h, 0.5], 0.5, 0.2);
        let trace: Vec<Vec3> = (0..=24_u32)
            .map(|k| {
                let t = k as f32 / 24.0;
                let pulse = (-((t - 0.6) * 11.0).powi(2)).exp();
                let dy = 0.05 * h * (t * 3.0 * TAU).sin() + 0.24 * h * pulse - 0.12 * h;
                f.at([left[0] + (t - 0.5) * 0.36 * w, left[1] + dy]) + f.normal() * inches(0.52)
            })
            .collect();
        self.green.conduit(&trace, inches(0.03), 5);
        let bank = [x + 0.24 * w, y];
        self.grey
            .bank(f, bank, [0.46 * w, 0.92 * h], Bank::Selectors);
    }

    /// Looms of black cable drooping across an open bay.
    fn looms(&mut self, f: Face, [x, y]: [f32; 2], [w, h]: [f32; 2]) {
        for i in 0..7_u32 {
            let k = i as f32;
            let start = x - 0.42 * w + 0.12 * w * k;
            let points: Vec<Vec3> = (0..=10_u32)
                .map(|j| {
                    let t = j as f32 / 10.0;
                    let droop = (t * std::f32::consts::PI).sin();
                    let px = start + (0.30 * w - 0.07 * w * k) * t;
                    let py = y + 0.36 * h - 0.05 * h * k - (0.30 + 0.05 * k) * h * droop;
                    f.at([px, py]) + f.normal() * inches(0.2 + 0.5 * droop - 0.08 * k)
                })
                .collect();
            self.bezel
                .conduit(&points, inches(0.16 + 0.03 * (k % 3.0)), 6);
        }
    }

    /// Rear of the cabinet: louvred vents over a connector strip in each bay, and the cable
    /// bundles that drop from it to the deck. Inferred; no photograph shows a rack from behind.
    pub(super) fn rear(&mut self, f: Face, [w, h, d]: [f32; 3], bays: usize) {
        let back = Face::new(
            f.at([0.0, 0.0]) - f.normal() * inches(d),
            -f.right_axis(),
            f.up_axis(),
        );
        let bay_w = w / bays.max(1) as f32;
        for i in 0..bays {
            let x = -0.5 * w + (i as f32 + 0.5) * bay_w;
            let vent = [bay_w - 5.0, (0.30 * h).min(14.0)];
            let y = h - 0.5 * vent[1] - 3.0;
            Self::block(
                &mut self.cream,
                back,
                [x, y],
                [vent[0], vent[1], 0.3],
                0.2,
                0.1,
            );
            let rows = (vent[1] / 1.1) as u32;
            for k in 1..rows {
                let slot = [x, y - 0.5 * vent[1] + 1.1 * k as f32];
                let size = [vent[0] - 1.6, 0.34, 0.1];
                Self::block(&mut self.shadow, back, slot, size, 0.23, 0.04);
            }
            let strip = [x, y - 0.5 * vent[1] - 4.2];
            self.grey.plate(back, strip, [vent[0], 4.0]);
            for k in 0..5_u32 {
                let cx = x + (k as f32 / 4.0 - 0.5) * (vent[0] - 2.8);
                let plug = back.at([cx, strip[1]]);
                let n = back.normal();
                self.steel
                    .tube(plug, plug + n * inches(1.1), inches(0.55), inches(0.5), 12);
                self.rear_cable(back, [cx, strip[1]], x, k);
            }
        }
    }

    /// One cable from a rear connector down to the bundle at the middle of the bay.
    fn rear_cable(&mut self, back: Face, [cx, cy]: [f32; 2], gather: f32, k: u32) {
        let lane = gather + (k as f32 - 2.0) * 0.5;
        let n = back.normal();
        let points: Vec<Vec3> = [
            ([cx, cy], 1.0),
            ([cx, cy - 1.0], 1.9),
            ([0.6 * cx + 0.4 * lane, cy - 4.0], 1.5),
            ([lane, cy - 9.0], 0.6),
            ([lane, 0.5 * cy], 0.5),
            ([lane, 0.5], 0.5),
        ]
        .into_iter()
        .map(|(xy, out)| back.at(xy) + n * inches(out))
        .collect();
        self.bezel.conduit(&fair_curve(&points, 4), inches(0.22), 7);
    }
}
