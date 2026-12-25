//! Mapping pointer, drag, wheel, and cancel events onto [`CrewAction::WorkControl`].

use sim_aircraft_systems::{Cockpit, Control, ControlId, GuardKind, Place, Positions, Travel};
use sim_core::{ControlWork, CrewAction};

use crate::geometry::CockpitScene;
use crate::pick::{HitTarget, Ray};
use crate::pose::PoseBuffer;

/// Pixels of drag corresponding to a full range sweep or full detent span.
const DRAG_FULL_SPAN_PX: f64 = 160.0;
/// Pixels of drag per detent step on discrete controls.
const DRAG_DETENT_PX: f64 = 28.0;
/// Fraction of a continuous range stepped per wheel notch.
const WHEEL_RANGE_FRACTION: f64 = 1.0 / 20.0;

/// One pointer or wheel event delivered to a [`PointerSession`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// Primary pointer press along `ray` in airframe rest coordinates.
    Press {
        /// Pick ray.
        ray: Ray,
    },
    /// Pointer movement while held, logical pixels (`+x` right, `+y` down).
    Drag {
        /// Incremental cursor motion.
        delta_px: [f64; 2],
    },
    /// Primary pointer release.
    Release,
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
    control: ControlId,
    target: HitTarget,
    spring_guard: bool,
    momentary_press: bool,
    start_guard_open: bool,
    drag_px: f64,
    dragged: bool,
    start_value: f64,
    start_detent: u8,
    last_detent: u8,
    last_value: f64,
}

/// Stateful gesture interpreter turning pointer events into [`CrewAction::WorkControl`].
///
/// Deterministic and clock-free: identical event sequences over identical cockpit states
/// produce identical action lists.
#[derive(Debug, Clone, Default)]
pub struct PointerSession {
    hold: Option<ActiveHold>,
}

fn work_action(control: ControlId, work: ControlWork) -> CrewAction {
    CrewAction::WorkControl {
        panel_id: control.panel,
        control_id: control.control,
        work,
    }
}

fn step_range(ctrl: &Control, now: f64, up: bool) -> Option<f64> {
    let Travel::Range {
        least, most, marks, ..
    } = &ctrl.travel
    else {
        return None;
    };
    let step = (most - least) * WHEEL_RANGE_FRACTION;
    let raw = if up { now + step } else { now - step }.clamp(*least, *most);
    let to = if up {
        marks
            .iter()
            .map(|m| m.at)
            .filter(|&at| now < at && at < raw)
            .fold(raw, f64::min)
    } else {
        marks
            .iter()
            .map(|m| m.at)
            .filter(|&at| raw < at && at < now)
            .fold(raw, f64::max)
    };
    (to != now).then_some(to)
}

fn next_click_value(ctrl: &Control, now: f64) -> Option<f64> {
    let Travel::Range { least, marks, .. } = &ctrl.travel else {
        return None;
    };
    if !marks.is_empty() {
        let next = marks
            .iter()
            .map(|m| m.at)
            .find(|&at| at > now + 1e-6)
            .or_else(|| marks.first().map(|m| m.at))?;
        return (next != now).then_some(next);
    }
    step_range(ctrl, now, true).or_else(|| (now != *least).then_some(*least))
}

fn catch_mark(ctrl: &Control, value: f64) -> f64 {
    let Travel::Range {
        least, most, marks, ..
    } = &ctrl.travel
    else {
        return value;
    };
    let clamped = value.clamp(*least, *most);
    marks
        .iter()
        .find(|m| (clamped - m.at).abs() <= m.catch)
        .map_or(clamped, |m| m.at)
}

fn next_latching_detent(ctrl: &Control, now: u8) -> Option<u8> {
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return None;
    };
    let len = places.len();
    if len <= 1 {
        return None;
    }
    for offset in 1..len {
        let idx = usize::from(now).wrapping_add(offset) % len;
        if let Some(d) = places.get(idx)
            && !d.springs_back
        {
            return u8::try_from(idx).ok();
        }
    }
    None
}

fn wheel_detent(ctrl: &Control, now: u8, steps: i32) -> Option<u8> {
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return None;
    };
    if places.is_empty() || steps == 0 {
        return None;
    }
    let dir: i32 = if steps > 0 { 1 } else { -1 };
    let mut cur = i32::from(now);
    let max_idx = i32::try_from(places.len().saturating_sub(1)).unwrap_or(0);
    for _ in 0..steps.unsigned_abs() {
        let mut next = cur + dir;
        while next >= 0 && next <= max_idx {
            let is_momentary = usize::try_from(next)
                .ok()
                .and_then(|i| places.get(i))
                .is_some_and(|p| p.springs_back);
            if !is_momentary {
                cur = next;
                break;
            }
            next += dir;
        }
    }
    let target = u8::try_from(cur).ok()?;
    (target != now).then_some(target)
}

impl PointerSession {
    /// Whether a press gesture is currently held.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        self.hold.is_some()
    }

    /// Cancels any active hold (e.g. window blur or touch cancel), emitting `Release` when
    /// a momentary switch or spring-shut guard was held.
    pub fn cancel(&mut self) -> Vec<CrewAction> {
        let Some(hold) = self.hold.take() else {
            return Vec::new();
        };
        if hold.momentary_press || hold.spring_guard {
            vec![work_action(hold.control, ControlWork::Release)]
        } else {
            Vec::new()
        }
    }

    /// Processes `event` against `cockpit` and the live `scene`/`poses`, returning crew actions
    /// to forward to [`sim_core::CrewStationPort`].
    pub fn handle(
        &mut self,
        event: PointerEvent,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        match event {
            PointerEvent::Press { ray } => self.on_press(ray, cockpit, scene, positions, poses),
            PointerEvent::Drag { delta_px } => self.on_drag(delta_px, cockpit),
            PointerEvent::Release => self.on_release(cockpit),
            PointerEvent::Wheel { ray, steps } => {
                self.on_wheel(ray, steps, cockpit, scene, positions, poses)
            }
        }
    }

    fn on_press(
        &mut self,
        ray: Ray,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        positions: &Positions,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        let mut out = self.cancel();
        let Some(hit) = scene.pick(ray, positions, poses) else {
            return out;
        };
        let (Some(ctrl), Some(standing)) = (
            cockpit.control(hit.control),
            positions.standing(hit.control),
        ) else {
            return out;
        };
        let mut spring_guard = false;
        let mut momentary_press = false;
        if hit.target == HitTarget::Control {
            if let Some(guard) = &ctrl.guard
                && guard.kind.springs_shut()
            {
                spring_guard = true;
                out.push(work_action(hit.control, ControlWork::Guard { open: true }));
            } else if let Travel::Detents { places, .. } = &ctrl.travel
                && places.len() == 2
                && let Some(pos) = places.iter().position(|p| p.springs_back)
                && let Ok(det) = u8::try_from(pos)
            {
                momentary_press = true;
                out.push(work_action(hit.control, ControlWork::ToDetent(det)));
            }
        }
        let (start_detent, start_value) = match standing.at {
            Place::Detent(d) => (d, f64::from(d)),
            Place::At(v) => (0, v),
            Place::Fixed => (0, 0.0),
        };
        self.hold = Some(ActiveHold {
            control: hit.control,
            target: hit.target,
            spring_guard,
            momentary_press,
            start_guard_open: standing.guard_open,
            drag_px: 0.0,
            dragged: false,
            start_value,
            start_detent,
            last_detent: start_detent,
            last_value: start_value,
        });
        out
    }

    fn on_drag(&mut self, delta_px: [f64; 2], cockpit: &Cockpit) -> Vec<CrewAction> {
        let Some(hold) = self.hold.as_mut() else {
            return Vec::new();
        };
        if hold.target != HitTarget::Control || hold.momentary_press {
            return Vec::new();
        }
        let Some(ctrl) = cockpit.control(hold.control) else {
            return Vec::new();
        };
        let [dx, dy] = delta_px;
        let delta = dx - dy;
        if !delta.is_finite() {
            return Vec::new();
        }
        hold.drag_px += delta;
        if hold.drag_px.abs() >= 4.0 {
            hold.dragged = true;
        }
        match &ctrl.travel {
            Travel::Range { least, most, .. } => {
                let raw = hold.start_value + (hold.drag_px / DRAG_FULL_SPAN_PX) * (most - least);
                let snapped = catch_mark(ctrl, raw);
                if (snapped - hold.last_value).abs() > 1e-9 {
                    hold.last_value = snapped;
                    return vec![work_action(hold.control, ControlWork::To(snapped))];
                }
            }
            Travel::Detents { places, .. } => {
                let steps = (hold.drag_px / DRAG_DETENT_PX).round() as i32;
                let max_idx = i32::try_from(places.len().saturating_sub(1)).unwrap_or(0);
                let target = (i32::from(hold.start_detent) + steps).clamp(0, max_idx);
                if let Ok(det) = u8::try_from(target)
                    && det != hold.last_detent
                {
                    hold.last_detent = det;
                    return vec![work_action(hold.control, ControlWork::ToDetent(det))];
                }
            }
            Travel::Fixed => {}
        }
        Vec::new()
    }

    fn on_release(&mut self, cockpit: &Cockpit) -> Vec<CrewAction> {
        let Some(hold) = self.hold.take() else {
            return Vec::new();
        };
        let Some(ctrl) = cockpit.control(hold.control) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if hold.momentary_press {
            out.push(work_action(hold.control, ControlWork::Release));
            return out;
        }
        if hold.target == HitTarget::Guard {
            if !hold.dragged
                && let Some(guard) = &ctrl.guard
            {
                let next_open = !hold.start_guard_open;
                if hold.start_guard_open && !next_open && guard.kind == GuardKind::Wire {
                    return out;
                }
                out.push(work_action(
                    hold.control,
                    ControlWork::Guard { open: next_open },
                ));
            }
            return out;
        }
        if !hold.dragged {
            match &ctrl.travel {
                Travel::Detents { .. } => {
                    if let Some(next) = next_latching_detent(ctrl, hold.start_detent) {
                        out.push(work_action(hold.control, ControlWork::ToDetent(next)));
                    }
                }
                Travel::Range { .. } => {
                    if let Some(next) = next_click_value(ctrl, hold.start_value) {
                        out.push(work_action(hold.control, ControlWork::To(next)));
                    }
                }
                Travel::Fixed => {}
            }
        }
        let landed_momentary = matches!(
            &ctrl.travel,
            Travel::Detents { places, .. }
                if places
                    .get(usize::from(hold.last_detent))
                    .is_some_and(|p| p.springs_back)
        );
        if hold.spring_guard || landed_momentary {
            out.push(work_action(hold.control, ControlWork::Release));
        }
        out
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
        let (Some(ctrl), Some(standing)) = (
            cockpit.control(hit.control),
            positions.standing(hit.control),
        ) else {
            return Vec::new();
        };
        if hit.target == HitTarget::Guard {
            let open = steps > 0;
            let broken_wire = standing.guard_open
                && !open
                && ctrl
                    .guard
                    .as_ref()
                    .is_some_and(|g| g.kind == GuardKind::Wire);
            if standing.guard_open == open || broken_wire {
                return Vec::new();
            }
            return vec![work_action(hit.control, ControlWork::Guard { open })];
        }
        match (&ctrl.travel, standing.at) {
            (Travel::Detents { .. }, Place::Detent(now)) => wheel_detent(ctrl, now, steps)
                .map(|det| vec![work_action(hit.control, ControlWork::ToDetent(det))])
                .unwrap_or_default(),
            (Travel::Range { .. }, Place::At(now)) => {
                let mut cur = now;
                let up = steps > 0;
                for _ in 0..steps.unsigned_abs() {
                    if let Some(next) = step_range(ctrl, cur, up) {
                        cur = next;
                    }
                }
                if cur != now {
                    vec![work_action(hit.control, ControlWork::To(cur))]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }
}
