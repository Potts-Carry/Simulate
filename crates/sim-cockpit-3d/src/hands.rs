//! Mapping pointer, drag, guard, wheel, and cancel events onto [`CrewAction::WorkControl`].

use std::collections::{BTreeMap, BTreeSet};

use sim_aircraft_systems::{Cockpit, Control, ControlId, Place, Positions, Travel};
use sim_core::{ControlWork, CrewAction};

use crate::geometry::CockpitScene;
use crate::pick::{HitTarget, PickDetail, Ray};
use crate::pose::PoseBuffer;

mod press;
mod steps;

use press::{anchor_of, apply_control_press, apply_guard_press, detent_click_target};
use steps::{
    CockpitWork, catch_mark, has_a_spring, places_match, step_range, way, wheel_detent_way,
    work_action, work_all,
};

/// Pixels of drag corresponding to a full range sweep or full detent span.
const DRAG_FULL_SPAN_PX: f64 = 160.0;
/// Pixels of drag per detent step on discrete controls.
const DRAG_DETENT_PX: f64 = 28.0;

/// One pointer, guard, or wheel event delivered to a [`PointerSession`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// Primary pointer press along `ray` in airframe rest coordinates.
    Press {
        /// Logical hand or touch identifier (`0` for a single mouse).
        hand: u64,
        /// Pick ray.
        ray: Ray,
    },
    /// Guard press along `ray`, operating the hit control's guard even when the guard shares
    /// prims with the control or has no geometry of its own (such as a gate).
    ///
    /// With two hands, hold `GuardPress` with one hand while working the control with another
    /// `Press`. With one mouse, click `GuardPress` to leave a spring-shut guard open, then
    /// work the control normally; releasing the control (or pressing the guard again, or
    /// calling [`PointerSession::cancel`]) shuts the guard.
    GuardPress {
        /// Logical hand or touch identifier (`0` for a single mouse).
        hand: u64,
        /// Pick ray.
        ray: Ray,
    },
    /// Pointer movement while held, logical pixels (`+x` right, `+y` down).
    Drag {
        /// Logical hand or touch identifier.
        hand: u64,
        /// Incremental cursor motion.
        delta_px: [f64; 2],
    },
    /// Pointer release for one hand.
    Release {
        /// Logical hand or touch identifier.
        hand: u64,
    },
    /// Cancels one hand's active hold (e.g. lost touch capture).
    Cancel {
        /// Logical hand or touch identifier.
        hand: u64,
    },
    /// Scroll wheel over the control under `ray` (`> 0` forward/up, `< 0` back/down).
    Wheel {
        /// Pick ray.
        ray: Ray,
        /// Signed wheel detents.
        steps: i32,
    },
}

#[derive(Debug, Clone, Copy)]
struct ActiveHold {
    detail: PickDetail,
    is_guard: bool,
    used: bool,
    button_press: bool,
    momentary_press: bool,
    has_spring: bool,
    toggled_guard_open: bool,
    start_guard_open: bool,
    drag_px: f64,
    dragged: bool,
    start_value: f64,
    start_detent: u8,
    expected_at: Place,
}

/// Stateful gesture interpreter turning pointer events into [`CrewAction::WorkControl`].
///
/// Deterministic and clock-free: identical event sequences over identical cockpit states
/// produce identical action lists. Tracks multiple independent hands and spring-shut guards
/// held open against their spring.
#[derive(Debug, Clone, Default)]
pub struct PointerSession {
    hands: BTreeMap<u64, ActiveHold>,
    held_open: BTreeSet<ControlId>,
}

impl PointerSession {
    /// Whether any hand is currently held down.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        !self.hands.is_empty()
    }

    /// Whether any spring-shut guard is currently held open by this session.
    #[must_use]
    pub fn has_held_guards(&self) -> bool {
        !self.held_open.is_empty()
    }

    /// Cancels every active hold and shuts every guard held open against its spring (for
    /// example on window blur or focus loss), emitting one `Release` per affected control.
    pub fn cancel(&mut self) -> Vec<CrewAction> {
        let mut loose = std::mem::take(&mut self.held_open);
        for hold in self.hands.values() {
            if hold.has_spring {
                loose.insert(hold.detail.hit.control);
            }
        }
        self.hands.clear();
        loose
            .into_iter()
            .map(|id| work_action(id, ControlWork::Release))
            .collect()
    }

    /// Processes `event` against `cockpit` and the live `scene`/`poses`, returning only
    /// actions accepted by `cockpit.work` for forwarding to [`sim_core::CrewStationPort`].
    pub fn handle(
        &mut self,
        event: PointerEvent,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        match event {
            PointerEvent::Press { hand, ray } => {
                self.on_press(hand, ray, false, cockpit, scene, positions, poses)
            }
            PointerEvent::GuardPress { hand, ray } => {
                self.on_press(hand, ray, true, cockpit, scene, positions, poses)
            }
            PointerEvent::Drag { hand, delta_px } => {
                self.on_drag(hand, delta_px, cockpit, positions)
            }
            PointerEvent::Release { hand } => {
                self.on_release(hand, true, cockpit, scene, positions, poses)
            }
            PointerEvent::Cancel { hand } => {
                self.on_release(hand, false, cockpit, scene, positions, poses)
            }
            PointerEvent::Wheel { ray, steps } => {
                self.on_wheel(ray, steps, cockpit, scene, positions, poses)
            }
        }
    }

    fn used_guard(&mut self, id: ControlId) {
        for hold in self.hands.values_mut() {
            if hold.detail.hit.control == id && hold.is_guard {
                hold.used = true;
            }
        }
    }

    fn other_hand_on(&self, id: ControlId, guard_wanted: bool) -> bool {
        self.hands
            .values()
            .any(|h| h.detail.hit.control == id && h.is_guard == guard_wanted)
    }

    #[allow(clippy::too_many_arguments)]
    fn on_press(
        &mut self,
        hand: u64,
        ray: Ray,
        force_guard: bool,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        let mut out = self.on_release(hand, false, cockpit, scene, positions, poses);
        let Some(detail) = scene.pick_detail(ray, positions, poses) else {
            return out;
        };
        let id = detail.hit.control;
        let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id)) else {
            return out;
        };
        let mut ahead = positions.clone();
        let mut inv = CockpitWork {
            cockpit,
            ahead: &mut ahead,
        };
        let is_guard = force_guard || detail.hit.target == HitTarget::Guard;
        let outcome = if is_guard {
            if ctrl.guard.is_none() {
                return out;
            }
            apply_guard_press(id, ctrl, &mut inv, &mut out)
        } else {
            self.used_guard(id);
            apply_control_press(ctrl, scene, &detail, poses, &mut inv, &mut out)
        };
        let after = ahead.standing(id).unwrap_or(standing);
        if outcome.is_guard && after.guard_open && ctrl.guard.is_some_and(|g| g.kind.springs_shut())
        {
            self.held_open.insert(id);
        }
        let (start_detent, start_value) = anchor_of(after.at);
        self.hands.insert(
            hand,
            ActiveHold {
                detail,
                is_guard: outcome.is_guard,
                used: false,
                button_press: outcome.button_press,
                momentary_press: outcome.momentary_press,
                has_spring: has_a_spring(ctrl),
                toggled_guard_open: outcome.toggled_guard_open,
                start_guard_open: standing.guard_open,
                drag_px: 0.0,
                dragged: false,
                start_value,
                start_detent,
                expected_at: after.at,
            },
        );
        out
    }

    fn on_drag(
        &mut self,
        hand: u64,
        delta_px: [f64; 2],
        cockpit: &Cockpit,
        positions: &Positions,
    ) -> Vec<CrewAction> {
        let Some(hold) = self.hands.get_mut(&hand) else {
            return Vec::new();
        };
        if hold.is_guard || hold.momentary_press || hold.button_press {
            return Vec::new();
        }
        let id = hold.detail.hit.control;
        let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id)) else {
            return Vec::new();
        };
        if !places_match(hold.expected_at, standing.at) {
            let (det, val) = anchor_of(standing.at);
            hold.start_detent = det;
            hold.start_value = val;
            hold.drag_px = 0.0;
            hold.expected_at = standing.at;
        }
        let [dx, dy] = delta_px;
        let delta = dx - dy;
        if !delta.is_finite() {
            return Vec::new();
        }
        hold.drag_px += delta;
        if hold.drag_px.abs() >= 4.0 {
            hold.dragged = true;
        }
        let mut ahead = positions.clone();
        let mut inv = CockpitWork {
            cockpit,
            ahead: &mut ahead,
        };
        let mut out = Vec::new();
        let mut all_ok = true;
        match (&ctrl.travel, standing.at) {
            (Travel::Range { least, most, .. }, Place::At(now)) => {
                let raw = hold.start_value + (hold.drag_px / DRAG_FULL_SPAN_PX) * (most - least);
                let snapped = catch_mark(ctrl, raw);
                if (snapped - now).abs() > 1e-9 {
                    all_ok = work_all(&id, &mut inv, [ControlWork::To(snapped)], &mut out);
                }
            }
            (Travel::Detents { places, .. }, Place::Detent(now)) => {
                let steps = (hold.drag_px / DRAG_DETENT_PX).round() as i32;
                let max_idx = i32::try_from(places.len().saturating_sub(1)).unwrap_or(0);
                let target = (i32::from(hold.start_detent) + steps).clamp(0, max_idx);
                if let Ok(det) = u8::try_from(target)
                    && det != now
                {
                    all_ok = work_all(&id, &mut inv, way(now, det), &mut out);
                }
            }
            _ => {}
        }
        if let Some(after) = ahead.standing(id) {
            hold.expected_at = after.at;
            if !all_ok {
                let (det, val) = anchor_of(after.at);
                hold.start_detent = det;
                hold.start_value = val;
                hold.drag_px = 0.0;
            }
        }
        out
    }

    fn on_release(
        &mut self,
        hand: u64,
        meant: bool,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        let Some(hold) = self.hands.remove(&hand) else {
            return Vec::new();
        };
        let id = hold.detail.hit.control;
        let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id)) else {
            return Vec::new();
        };
        let mut ahead = positions.clone();
        let mut inv = CockpitWork {
            cockpit,
            ahead: &mut ahead,
        };
        let mut out = Vec::new();
        if hold.is_guard {
            return self.finish_guard_release(hold, ctrl, meant, &mut inv, out);
        }
        if meant
            && !hold.dragged
            && !hold.button_press
            && !hold.momentary_press
            && let Place::Detent(now) = standing.at
            && let Some(next) = detent_click_target(ctrl, scene, &hold.detail, now, poses)
        {
            let _ = work_all(&id, &mut inv, way(now, next), &mut out);
        }
        self.finish_spring_release(id, ctrl, &mut inv, &mut out);
        out
    }

    fn finish_guard_release(
        &mut self,
        hold: ActiveHold,
        ctrl: &Control,
        meant: bool,
        inv: &mut CockpitWork<'_>,
        mut out: Vec<CrewAction>,
    ) -> Vec<CrewAction> {
        let id = hold.detail.hit.control;
        let springs = ctrl.guard.is_some_and(|g| g.kind.springs_shut());
        if !springs {
            if meant && !hold.dragged {
                let next_open = !hold.start_guard_open;
                let _ = work_all(&id, inv, [ControlWork::Guard { open: next_open }], &mut out);
            }
            return out;
        }
        if meant && !hold.used && !hold.dragged {
            if hold.start_guard_open && !hold.toggled_guard_open {
                let _ = work_all(&id, inv, [ControlWork::Guard { open: false }], &mut out);
                self.held_open.remove(&id);
            }
            return out;
        }
        self.finish_spring_release(id, ctrl, inv, &mut out);
        out
    }

    fn finish_spring_release(
        &mut self,
        id: ControlId,
        ctrl: &Control,
        inv: &mut CockpitWork<'_>,
        out: &mut Vec<CrewAction>,
    ) {
        let on_guard = self.other_hand_on(id, true);
        let on_control = self.other_hand_on(id, false);
        if on_control || !has_a_spring(ctrl) {
            return;
        }
        let guard_open = inv.ahead.standing(id).is_some_and(|s| s.guard_open);
        let released = work_all(&id, inv, [ControlWork::Release], out);
        let springs = ctrl.guard.is_some_and(|g| g.kind.springs_shut());
        if released && on_guard && springs && guard_open {
            if !work_all(&id, inv, [ControlWork::Guard { open: true }], out) {
                self.held_open.remove(&id);
            }
        } else {
            self.held_open.remove(&id);
        }
    }

    fn on_wheel(
        &mut self,
        ray: Ray,
        steps: i32,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        if steps == 0 {
            return Vec::new();
        }
        let Some(hit) = scene.pick(ray, positions, poses) else {
            return Vec::new();
        };
        let id = hit.control;
        let (Some(ctrl), Some(standing)) = (cockpit.control(id), positions.standing(id)) else {
            return Vec::new();
        };
        let mut ahead = positions.clone();
        let mut inv = CockpitWork {
            cockpit,
            ahead: &mut ahead,
        };
        let mut out = Vec::new();
        if hit.target == HitTarget::Guard {
            let open = steps > 0;
            if standing.guard_open != open {
                let _ = work_all(&id, &mut inv, [ControlWork::Guard { open }], &mut out);
            }
            return out;
        }
        match (&ctrl.travel, standing.at) {
            (Travel::Detents { .. }, Place::Detent(now)) => {
                let _ = work_all(&id, &mut inv, wheel_detent_way(ctrl, now, steps), &mut out);
            }
            (Travel::Range { .. }, Place::At(now)) => {
                let mut cur = now;
                let up = steps > 0;
                let mut seq = Vec::new();
                for _ in 0..steps.unsigned_abs() {
                    let Some(next) = step_range(ctrl, cur, up) else {
                        break;
                    };
                    cur = next;
                    seq.push(ControlWork::To(cur));
                }
                let _ = work_all(&id, &mut inv, seq, &mut out);
            }
            _ => {}
        }
        if !out.is_empty() && self.held_open.contains(&id) && !self.other_hand_on(id, true) {
            let _ = work_all(&id, &mut inv, [ControlWork::Release], &mut out);
            self.held_open.remove(&id);
        }
        out
    }
}
