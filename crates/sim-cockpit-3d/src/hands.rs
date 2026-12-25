//! Mapping pointer, drag, wheel, and cancel events onto [`CrewAction::WorkControl`].

use sim_aircraft_systems::{Cockpit, Control, ControlKind, GuardKind, Place, Positions, Travel};
use sim_core::{ControlWork, CrewAction};

use crate::geometry::CockpitScene;
use crate::pick::{HitTarget, PickDetail, Ray};
use crate::pose::PoseBuffer;

mod steps;

use steps::{
    catch_mark, click_side_up, pushed, step_detent_one, step_range, way, wheel_detent_way,
    work_action,
};

/// Pixels of drag corresponding to a full range sweep or full detent span.
const DRAG_FULL_SPAN_PX: f64 = 160.0;
/// Pixels of drag per detent step on discrete controls.
const DRAG_DETENT_PX: f64 = 28.0;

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
    detail: PickDetail,
    spring_guard: bool,
    button_press: bool,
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

struct PressFlags {
    spring_guard: bool,
    button_press: bool,
    momentary_press: bool,
    last_detent: u8,
}

fn classify_press(
    ctrl: &Control,
    scene: &CockpitScene,
    detail: &PickDetail,
    start_detent: u8,
    poses: &PoseBuffer,
    out: &mut Vec<CrewAction>,
) -> PressFlags {
    let mut flags = PressFlags {
        spring_guard: false,
        button_press: false,
        momentary_press: false,
        last_detent: start_detent,
    };
    if detail.hit.target != HitTarget::Control {
        return flags;
    }
    if let Some(guard) = &ctrl.guard
        && guard.kind.springs_shut()
    {
        flags.spring_guard = true;
        out.push(work_action(
            detail.hit.control,
            ControlWork::Guard { open: true },
        ));
    }
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return flags;
    };
    if ctrl.kind == ControlKind::Button {
        let det = pushed(ctrl, start_detent);
        flags.button_press = true;
        flags.momentary_press = places.get(usize::from(det)).is_some_and(|p| p.springs_back);
        flags.last_detent = det;
        out.push(work_action(detail.hit.control, ControlWork::ToDetent(det)));
        return flags;
    }
    let momentary_target = if places.len() == 2 {
        places
            .iter()
            .position(|p| p.springs_back)
            .and_then(|pos| u8::try_from(pos).ok())
    } else {
        click_side_up(scene, detail, start_detent, poses)
            .and_then(|up| step_detent_one(ctrl, start_detent, up))
            .filter(|&next| {
                places
                    .get(usize::from(next))
                    .is_some_and(|p| p.springs_back)
            })
    };
    if let Some(det) = momentary_target {
        flags.momentary_press = true;
        flags.last_detent = det;
        out.push(work_action(detail.hit.control, ControlWork::ToDetent(det)));
    }
    flags
}

fn detent_click_target(
    ctrl: &Control,
    scene: &CockpitScene,
    detail: &PickDetail,
    start_detent: u8,
    poses: &PoseBuffer,
) -> Option<u8> {
    let Travel::Detents { places, .. } = &ctrl.travel else {
        return None;
    };
    if ctrl.kind == ControlKind::Breaker && places.len() == 2 {
        return Some(u8::from(start_detent == 0));
    }
    if let Some(up) = click_side_up(scene, detail, start_detent, poses) {
        return step_detent_one(ctrl, start_detent, up);
    }
    if places.len() == 2 && !places.iter().any(|p| p.springs_back) {
        return Some(u8::from(start_detent == 0));
    }
    None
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
            vec![work_action(hold.detail.hit.control, ControlWork::Release)]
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
            PointerEvent::Release => self.on_release(cockpit, scene, poses),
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
        let Some(detail) = scene.pick_detail(ray, positions, poses) else {
            return out;
        };
        let (Some(ctrl), Some(standing)) = (
            cockpit.control(detail.hit.control),
            positions.standing(detail.hit.control),
        ) else {
            return out;
        };
        let (start_detent, start_value) = match standing.at {
            Place::Detent(d) => (d, f64::from(d)),
            Place::At(v) => (0, v),
            Place::Fixed => (0, 0.0),
        };
        let flags = classify_press(ctrl, scene, &detail, start_detent, poses, &mut out);
        self.hold = Some(ActiveHold {
            detail,
            spring_guard: flags.spring_guard,
            button_press: flags.button_press,
            momentary_press: flags.momentary_press,
            start_guard_open: standing.guard_open,
            drag_px: 0.0,
            dragged: false,
            start_value,
            start_detent,
            last_detent: flags.last_detent,
            last_value: start_value,
        });
        out
    }

    fn on_drag(&mut self, delta_px: [f64; 2], cockpit: &Cockpit) -> Vec<CrewAction> {
        let Some(hold) = self.hold.as_mut() else {
            return Vec::new();
        };
        if hold.detail.hit.target != HitTarget::Control || hold.momentary_press || hold.button_press
        {
            return Vec::new();
        }
        let Some(ctrl) = cockpit.control(hold.detail.hit.control) else {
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
                    return vec![work_action(
                        hold.detail.hit.control,
                        ControlWork::To(snapped),
                    )];
                }
            }
            Travel::Detents { places, .. } => {
                let steps = (hold.drag_px / DRAG_DETENT_PX).round() as i32;
                let max_idx = i32::try_from(places.len().saturating_sub(1)).unwrap_or(0);
                let target = (i32::from(hold.start_detent) + steps).clamp(0, max_idx);
                if let Ok(det) = u8::try_from(target)
                    && det != hold.last_detent
                {
                    let from = hold.last_detent;
                    hold.last_detent = det;
                    return way(from, det)
                        .into_iter()
                        .map(|w| work_action(hold.detail.hit.control, w))
                        .collect();
                }
            }
            Travel::Fixed => {}
        }
        Vec::new()
    }

    fn on_release(
        &mut self,
        cockpit: &Cockpit,
        scene: &CockpitScene,
        poses: &PoseBuffer,
    ) -> Vec<CrewAction> {
        let Some(hold) = self.hold.take() else {
            return Vec::new();
        };
        let Some(ctrl) = cockpit.control(hold.detail.hit.control) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if hold.button_press || hold.momentary_press {
            if hold.momentary_press || hold.spring_guard {
                out.push(work_action(hold.detail.hit.control, ControlWork::Release));
            }
            return out;
        }
        if hold.detail.hit.target == HitTarget::Guard {
            if !hold.dragged
                && let Some(guard) = &ctrl.guard
            {
                let next_open = !hold.start_guard_open;
                if hold.start_guard_open && !next_open && guard.kind == GuardKind::Wire {
                    return out;
                }
                out.push(work_action(
                    hold.detail.hit.control,
                    ControlWork::Guard { open: next_open },
                ));
            }
            return out;
        }
        let mut landed_detent = hold.last_detent;
        if !hold.dragged
            && let Some(next) =
                detent_click_target(ctrl, scene, &hold.detail, hold.start_detent, poses)
        {
            landed_detent = next;
            for work in way(hold.start_detent, next) {
                out.push(work_action(hold.detail.hit.control, work));
            }
        }
        let landed_momentary = matches!(
            &ctrl.travel,
            Travel::Detents { places, .. }
                if places
                    .get(usize::from(landed_detent))
                    .is_some_and(|p| p.springs_back)
        );
        if hold.spring_guard || landed_momentary {
            out.push(work_action(hold.detail.hit.control, ControlWork::Release));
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
            (Travel::Detents { .. }, Place::Detent(now)) => wheel_detent_way(ctrl, now, steps)
                .into_iter()
                .map(|w| work_action(hit.control, w))
                .collect(),
            (Travel::Range { .. }, Place::At(now)) => {
                let mut cur = now;
                let up = steps > 0;
                let mut out = Vec::new();
                for _ in 0..steps.unsigned_abs() {
                    let Some(next) = step_range(ctrl, cur, up) else {
                        break;
                    };
                    cur = next;
                    out.push(work_action(hit.control, ControlWork::To(cur)));
                }
                out
            }
            _ => Vec::new(),
        }
    }
}
