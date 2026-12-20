//! Cut the wing and trailing surfaces from the same sections. Tab edges
//! terminate on their own hinge line, in the parent surface frame.
pub(crate) mod fowler;
mod hardware;
use crate::drawing::{INCH_M, y_to_fs};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, part};
use crate::stations::{
    AILERON_END_X, BOOM_X, ELEVATOR_HINGE_Y, FIN_PROFILE, HTAIL_Z, NEUTRAL_GRAY, OLIVE_DRAB,
    RUDDER_HINGE_Y, TAILPLANE_SECTIONS_BL, tailplane_planform_fs, wing_station, wing_surface_point,
};
use glam::{DMat4, Vec3};

// AN 01-75F-2 wing stations. Clearances are modelling allowances.
const INNER: (f32, f32) = (0.50, 69.25 * INCH_M);
const OUTER: (f32, f32) = (118.75 * INCH_M, 157.25 * INCH_M);
const AILERON: (f32, f32) = (182.2 * INCH_M, AILERON_END_X);
const GAP: f32 = 0.004;
const FLAP: f32 = 23.5 * INCH_M;

/// Partial ribs end at a hinge. Only complete ribs anchor the skin's
/// leading and trailing edges across the straight taper.
pub(crate) fn partial_rib(x: f32) -> bool {
    [INNER, OUTER, AILERON]
        .into_iter()
        .any(|(lo, hi)| x.abs() > lo && x.abs() < hi)
}

fn hinge(x: f32, aileron: bool) -> f32 {
    let (le, te, ..) = wing_station(x);
    if aileron {
        0.70
    } else {
        1.0 - FLAP / (le - te)
    }
}

pub(crate) fn wing_panel(
    mesh: &mut MeshBuilder,
    upper: bool,
    side: f32,
    us: &[f32],
    inside: Inside,
) {
    use crate::airframe::WING_GONDOLA_X;
    use crate::stations::SEMI_SPAN;
    let bands: &[(&[f32], Option<bool>)] = &[
        (&[WING_GONDOLA_X, INNER.0], None),
        (&[INNER.0, 1.35, INNER.1], Some(false)),
        (&[INNER.1, BOOM_X, OUTER.0], None),
        (&[OUTER.0, 3.55, OUTER.1], Some(false)),
        (&[OUTER.1, AILERON.0], None),
        (&[AILERON.0, 4.80, 6.20, AILERON.1], Some(true)),
        (
            &[AILERON.1, 7.50, 7.62, 7.72, 7.80, 7.86, 7.90, SEMI_SPAN],
            None,
        ),
    ];
    for &(xs, cut) in bands {
        let rows: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|x| {
                let x = x * side;
                let end = cut.map_or(1.0, |a| hinge(x, a));
                us.iter()
                    .map(|u| wing_surface_point(x, u * end, upper))
                    .collect()
            })
            .collect();
        mesh.loft_open(&rows, inside);
        if upper && let Some(a) = cut {
            let rear: Vec<_> = xs
                .iter()
                .map(|x| {
                    let x = x * side;
                    let u = hinge(x, a);
                    vec![
                        wing_surface_point(x, u, true),
                        wing_surface_point(x, u, false),
                    ]
                })
                .collect();
            mesh.loft_open(&rear, Inside::Point(Vec3::Y * 10.0));
            for (x, sign) in [(xs.first(), side), (xs.last(), -side)] {
                if let Some(x) = x {
                    let x = x * side;
                    let edge = |u: f32, top| {
                        wing_surface_point(x, hinge(x, a) + (1.0 - hinge(x, a)) * u, top)
                    };
                    let rib: Vec<_> = us
                        .iter()
                        .map(|&u| edge(u, true))
                        .chain(us.iter().rev().skip(1).map(|&u| edge(u, false)))
                        .collect();
                    mesh.polygon(&rib, Vec3::X * sign);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Tab {
    path: &'static str,
    channel: &'static str,
    low: f32,
    high: f32,
    // Local y of the trim hinge at the span limits.
    y0: f32,
    y1: f32,
    gain: f32,
}

impl Tab {
    fn y(self, x: f32) -> f32 {
        self.y0 + (self.y1 - self.y0) * (x - self.low) / (self.high - self.low)
    }
}

struct Surface {
    path: &'static str,
    role: P38PartRole,
    pivot: Vec3,
    axis: Vec3,
    tab: Option<Tab>,
}

// A rib runs along -Y. Its thickness direction is X on a rudder, Z elsewhere.
struct Rib {
    lead: Vec3,
    chord: f32,
    thickness: Vec3,
}
impl Rib {
    fn point(&self, u: f32, upper: bool) -> Vec3 {
        let t = (u * (1.0 - u)).max(0.0).sqrt() * (1.0 - u).sqrt() * 2.6;
        self.lead - Vec3::Y * (self.chord * u) + self.thickness * t * if upper { 1.0 } else { -1.0 }
    }
}

impl Surface {
    fn vertical(&self) -> bool {
        self.role == P38PartRole::Rudder
    }

    fn build(
        &self,
        prims: &mut Vec<P38MeshPrim>,
        mut spans: Vec<f32>,
        sample: impl Fn(f32, f32, bool) -> Vec3,
    ) {
        let mut top = MeshBuilder::new();
        let mut bottom = MeshBuilder::new();
        if let Some(t) = self.tab {
            spans.extend([t.low, t.high]);
        }
        spans.sort_by(f32::total_cmp);
        spans.dedup();
        let rest = DMat4::from_translation(self.pivot.as_dvec3());
        let mut trim = MeshBuilder::new();
        self.panels(&spans, &sample, &mut top, &mut bottom, &mut trim);
        let make = |name: &str, role, mat, mesh| {
            let mut p = part(name, role, mat, rest, mesh);
            p.custom_hinge_axis = Some(self.axis.as_dvec3());
            p
        };
        prims.push(make(self.path, self.role, OLIVE_DRAB, top));
        if !self.vertical() {
            prims.push(make(
                &format!("{}Underside", self.path),
                self.role,
                NEUTRAL_GRAY,
                bottom,
            ));
        }
        if let Some(t) = self.tab {
            let mut p = make(t.path, P38PartRole::CabinExterior, OLIVE_DRAB, trim);
            let at = |x: f32| {
                let u = (sample(x, 0.0, true).y - t.y(x))
                    / (sample(x, 0.0, true).y - sample(x, 1.0, true).y);
                sample(x, u, true).lerp(sample(x, u, false), 0.5)
            };
            let origin = at(t.low);
            p.control_joints.push(crate::cockpit_controls::turn(
                t.channel,
                origin,
                (at(t.high) - origin).normalize(),
                t.gain,
                0.0,
            ));
            prims.push(p);
        }
    }
    fn panel_breaks(&self, first: f32, last: f32) -> Vec<f32> {
        let mut breaks = self
            .tab
            .map_or_else(|| vec![first, last], |t| vec![first, t.low, t.high, last]);
        if self.role == P38PartRole::Elevator {
            breaks.extend(fin_clearances());
            breaks.sort_by(f32::total_cmp);
        }
        breaks
    }

    fn panels(
        &self,
        spans: &[f32],
        sample: &impl Fn(f32, f32, bool) -> Vec3,
        top: &mut MeshBuilder,
        bottom: &mut MeshBuilder,
        trim: &mut MeshBuilder,
    ) {
        let vertical = self.vertical();
        let span_axis = if vertical { Vec3::Z } else { Vec3::X };
        let up = if vertical { Vec3::X } else { Vec3::Z };
        let Some((&first, &last)) = spans.first().zip(spans.last()) else {
            return;
        };
        let breaks = self.panel_breaks(first, last);
        for pair in breaks.windows(2) {
            let &[a, b] = pair else { continue };
            if self.role == P38PartRole::Elevator && (a..b).contains(&BOOM_X.copysign(a)) {
                continue;
            }
            let tab = self.tab.filter(|t| a >= t.low && b <= t.high);
            let rows: Vec<_> = spans
                .iter()
                .copied()
                .filter(|&x| x >= a && x <= b)
                .collect();
            let loft = |is_tab: bool, upper: &mut MeshBuilder, lower: Option<&mut MeshBuilder>| {
                let edge = |x: f32| {
                    if is_tab && tab.is_some_and(|t| t.low == x) {
                        x + GAP
                    } else if is_tab && tab.is_some_and(|t| t.high == x) {
                        x - GAP
                    } else {
                        x
                    }
                };
                let hi: Vec<_> = rows
                    .iter()
                    .map(|&x| sheet(sample, tab, edge(x), is_tab, true))
                    .collect();
                let lo: Vec<_> = rows
                    .iter()
                    .map(|&x| sheet(sample, tab, edge(x), is_tab, false))
                    .collect();
                upper.loft_open(&hi, Inside::Point(-up * 10.0));
                lower
                    .unwrap_or(upper)
                    .loft_open(&lo, Inside::Point(up * 10.0));
                end_caps(upper, &hi, &lo, span_axis);
                if is_tab || tab.is_some() {
                    let edges: Vec<_> = hi
                        .iter()
                        .zip(&lo)
                        .filter_map(|(h, l)| {
                            if is_tab {
                                Some(vec![*h.first()?, *l.first()?])
                            } else {
                                Some(vec![*h.last()?, *l.last()?])
                            }
                        })
                        .collect();
                    upper.loft_open(
                        &edges,
                        Inside::Point(Vec3::Y * if is_tab { -10.0 } else { 10.0 }),
                    );
                }
            };
            if vertical {
                loft(false, top, None);
            } else {
                loft(false, top, Some(bottom));
            }
            if tab.is_some() {
                loft(true, trim, None);
            }
        }
    }
}

fn sheet(
    sample: &impl Fn(f32, f32, bool) -> Vec3,
    tab: Option<Tab>,
    x: f32,
    is_tab: bool,
    upper: bool,
) -> Vec<Vec3> {
    let le = sample(x, 0.0, upper).y;
    let te = sample(x, 1.0, upper).y;
    let boundary = tab.map_or(1.0, |t| (le - t.y(x)) / (le - te));
    let (from, to) = if is_tab {
        (boundary + GAP / (le - te), 1.0)
    } else {
        (0.0, boundary)
    };
    (0..=16)
        .map(|i| {
            let f = 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / 16.0).cos();
            sample(x, from + (to - from) * f, upper)
        })
        .collect::<Vec<_>>()
}

fn end_caps(mesh: &mut MeshBuilder, hi: &[Vec<Vec3>], lo: &[Vec<Vec3>], axis: Vec3) {
    for (pair, dir) in [
        (hi.first().zip(lo.first()), -axis),
        (hi.last().zip(lo.last()), axis),
    ] {
        if let Some((h, l)) = pair {
            let ring: Vec<_> = h.iter().chain(l.iter().rev()).copied().collect();
            mesh.polygon(&ring, dir);
        }
    }
}

fn wing_edge(x: f32, aileron: bool, u: f32, upper: bool) -> Vec3 {
    let (le, te, ..) = wing_station(x);
    let h = hinge(x, aileron) + GAP / (le - te);
    let t = h + (1.0 - h) * u;
    let skin = wing_surface_point(x, t, upper);
    let centre = skin.lerp(wing_surface_point(x, t, !upper), 0.5);
    // Round the nose of the moving panel within the section envelope.
    let r = (u / 0.092).min(1.0);
    centre.lerp(skin, (r * (2.0 - r)).sqrt())
}

pub(super) fn build(prims: &mut Vec<P38MeshPrim>) {
    use P38PartRole::{AileronLeft, AileronRight, FlapLeft, FlapRight};
    for (path, role, side, (lo, hi), trim) in [
        ("/P38g/Wing/FlapInboardLeft", FlapLeft, -1.0, INNER, None),
        ("/P38g/Wing/FlapOutboardLeft", FlapLeft, -1.0, OUTER, None),
        ("/P38g/Wing/FlapInboardRight", FlapRight, 1.0, INNER, None),
        ("/P38g/Wing/FlapOutboardRight", FlapRight, 1.0, OUTER, None),
        (
            "/P38g/Wing/AileronLeft",
            AileronLeft,
            -1.0,
            AILERON,
            Some("/P38g/Wing/AileronTrimTabLeft"),
        ),
        (
            "/P38g/Wing/AileronRight",
            AileronRight,
            1.0,
            AILERON,
            Some("/P38g/Wing/AileronTrimTabRight"),
        ),
    ] {
        let x = 0.5 * (lo + hi) * side;
        let half = 0.5 * (hi - lo) - GAP;
        let nose = |x| wing_edge(x, trim.is_some(), 0.0, true);
        let pivot = nose(x);
        let axis = (nose(x + half) - nose(x - half)).normalize();
        // Note: unboosted P-38G-13-LO had cockpit aileron trim control (removed on boosted
        // J-25/L). Both left and right tabs are kept here matching Watts's 3-view and the
        // `sim-maplibre` articulation tests; exact chord/span are estimates following the
        // swept trailing edge.
        let tab = trim.map(|path| Tab {
            path,
            channel: "trim_aileron",
            low: x - 0.24,
            high: x + 0.24,
            y0: wing_station(x - 0.24).1 + 0.10 - pivot.y,
            y1: wing_station(x + 0.24).1 + 0.10 - pivot.y,
            gain: side * 0.28,
        });
        let surface = Surface {
            path,
            role,
            pivot,
            axis,
            tab,
        };
        if trim.is_none() {
            prims.push(fowler::supports(&surface, half));
        }
        let mut stations: Vec<_> = (0..=6).map(|i| x + half * (i as f32 / 3.0 - 1.0)).collect();
        if (lo, hi) == INNER {
            stations.push(side * 1.35);
        }
        surface.build(prims, stations, |x, u, up| {
            wing_edge(x, trim.is_some(), u, up) - pivot
        });
    }
    elevator(prims);
    rudders(prims);
    hardware::build(prims);
}

fn elevator(prims: &mut Vec<P38MeshPrim>) {
    // AN 01-75F-2: central 47.686 x 5.25 inch tab on the 20 inch elevator.
    let half = 23.843 * INCH_M;
    let y = -(crate::drawing::ELEVATOR_CHORD_IN - 5.25) * INCH_M;
    let tab = Tab {
        path: "/P38g/Empennage/ElevatorTrimTab",
        channel: "trim_elevator",
        low: -half,
        high: half,
        y0: y,
        y1: y,
        gain: -0.28,
    };
    let surface = Surface {
        path: "/P38g/Empennage/Elevator",
        role: P38PartRole::Elevator,
        pivot: Vec3::new(0.0, ELEVATOR_HINGE_Y, HTAIL_Z),
        axis: Vec3::X,
        tab: Some(tab),
    };
    let h = y_to_fs(ELEVATOR_HINGE_Y);
    let mut spans: Vec<_> = TAILPLANE_SECTIONS_BL.iter().map(|bl| bl * INCH_M).collect();
    spans.extend(fin_clearances());
    for side in [-1.0, 1.0] {
        spans.extend([side * (BOOM_X + 0.21), side * (BOOM_X - 0.21)]);
    }
    surface.build(prims, spans, |x, u, up| {
        let (le, te) = tailplane_planform_fs(x / INCH_M).unwrap_or((h, h));
        let lead = Vec3::new(x, -(le.max(h) - h) * INCH_M - GAP, 0.0);
        // Relief for the swept envelope of the rudder, widening aft of its hinge.
        let distance = (x.abs() - BOOM_X).abs();
        let clearance = ELEVATOR_HINGE_Y - RUDDER_HINGE_Y + (distance - 0.048) * 2.28;
        Rib {
            lead,
            chord: ((te - le.max(h)) * INCH_M - GAP).min(clearance).max(0.004),
            thickness: Vec3::Z * (0.027 * (te - le) / 45.0).max(0.002),
        }
        .point(u, up)
    });
}

fn rudders(prims: &mut Vec<P38MeshPrim>) {
    for (path, trim, side) in [
        (
            "/P38g/Empennage/RudderLeft",
            "/P38g/Empennage/RudderLeftTrimTab",
            -1.0,
        ),
        (
            "/P38g/Empennage/RudderRight",
            "/P38g/Empennage/RudderRightTrimTab",
            1.0,
        ),
    ] {
        // Estimated tab span. Use a straight hinge within the curved trailing edge.
        let tab = Tab {
            path: trim,
            channel: "trim_rudder",
            low: 0.22,
            high: 0.62,
            y0: -0.48,
            y1: -0.48,
            gain: 0.28,
        };
        let surface = Surface {
            path,
            role: P38PartRole::Rudder,
            pivot: Vec3::new(side * BOOM_X, RUDDER_HINGE_Y, 0.40),
            axis: Vec3::Z,
            tab: Some(tab),
        };
        // The hinge intersects the trailing edge short of both fin tips.
        let limit = RUDDER_HINGE_Y - GAP - 0.002;
        let mut spans = Vec::new();
        for pair in FIN_PROFILE.windows(2) {
            if let &[(z, _, te, _), (next, _, aft, _)] = pair {
                if te < limit {
                    spans.push(z);
                }
                if (te < limit) != (aft < limit) {
                    spans.push(z + (next - z) * (limit - te) / (aft - te));
                }
            }
        }
        surface.build(prims, spans, |z, u, up| {
            let (_, te, half) = crate::stations::interpolate_fin(z);
            Rib {
                lead: Vec3::new(0.0, -GAP, z - 0.40),
                chord: RUDDER_HINGE_Y - te - GAP,
                thickness: Vec3::X * (0.50 * half).min(0.12 * (RUDDER_HINGE_Y - te)),
            }
            .point(u, up)
        });
    }
}

fn fin_clearances() -> [f32; 4] {
    // Estimated clearances around the two fixed fin skins.
    let (a, b) = (BOOM_X - 0.045, BOOM_X + 0.045);
    [-b, -a, a, b]
}
