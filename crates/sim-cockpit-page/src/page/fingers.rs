//! The fingers on the page, several at once: which of them works a control, which taps a
//! key of the page and which scrolls.

use sim_core::{CrewAction, SimInstant};

use super::{CockpitPage, PageAnswer, PageFinger, Phase};
use crate::drawing::Rect;
use crate::frame::{Frame, TAB};
use crate::hands::Hold;
use crate::lettering::engraved;
use crate::pane::PaneKey;
use crate::view::CockpitView;

/// How far a finger moves before it scrolls and does not tap, millimetres.
const DRAGS: f32 = 2.0;
/// How much of what is seen of a sheet one touch of its rail scrolls.
const PAGE: f32 = 0.8;

/// What is scrolled by a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Area {
    Tabs,
    Sheet,
    Pane,
    /// The track of the rail, which takes the sheet along.
    Track,
}

/// What a tap does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Key {
    Close,
    Lists,
    Tab(usize),
    SheetUp,
    SheetDown,
    Pane(PaneKey),
}

/// What a finger is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Grip {
    /// It works a control.
    Control(Hold),
    /// It is on the page itself: on a key, which it taps when it is lifted there, or on
    /// something that it scrolls once it has moved.
    Page {
        key: Option<(Key, Rect)>,
        area: Option<Area>,
        from: [f32; 2],
        last: [f32; 2],
        drags: bool,
    },
    /// It has slid off, and does nothing more until it is lifted.
    Spent,
}

impl CockpitPage {
    /// Takes what a finger did at the instant `now`, and returns what came of it.
    ///
    /// A control is worked at the moment the finger goes down on it, held while the finger
    /// stays, and let go when the finger is lifted, taken away or slides off. A key of the
    /// page is tapped when the finger is lifted from it. Everything else scrolls.
    pub fn finger(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        finger: PageFinger,
    ) -> PageAnswer {
        let at = finger.at.map(|px| self.surface.scale.mm(px));
        let mut answer = PageAnswer::default();
        match finger.phase {
            Phase::Down => {
                // A finger that was never lifted: the system lost its end.
                self.lift(view, now, (finger.id, at), false, &mut answer);
                self.put(view, now, (finger.id, at), &mut answer);
            }
            Phase::Move => self.moved(view, now, (finger.id, at), &mut answer),
            Phase::Up => self.lift(view, now, (finger.id, at), true, &mut answer),
            Phase::Cancel => self.lift(view, now, (finger.id, at), false, &mut answer),
        }
        answer
    }

    /// Takes every hand off the page: every finger is forgotten, and what it returns lets go
    /// of every control that a finger held, and of every guard held open against its
    /// spring. For when the page closes or the window loses the fingers.
    pub fn let_go(&mut self, view: &CockpitView<'_>) -> Vec<CrewAction> {
        self.fingers.values_mut().for_each(|grip| {
            if !matches!(grip, Grip::Control(_)) {
                *grip = Grip::Spent;
            }
        });
        let actions = self.lift_from_sheet(view);
        self.fingers.clear();
        actions
    }

    fn put(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (finger, at): (u64, [f32; 2]),
        answer: &mut PageAnswer,
    ) {
        let frame = self.frame();
        let grip = match self.on_page(view, &frame, at) {
            Some(grip) => grip,
            None => match self.put_on_sheet(view, now, at, answer) {
                Some(hold) => Grip::Control(hold),
                None => on(None, Some(Area::Sheet), at),
            },
        };
        self.fingers.insert(finger, grip);
    }

    /// What of the page itself is at `at`; none on the sheet.
    fn on_page(&self, view: &CockpitView<'_>, frame: &Frame, at: [f32; 2]) -> Option<Grip> {
        let key = |key: Key, rect: Rect| rect.contains(at).then_some((key, rect));
        let fixed = key(Key::Close, frame.close_key).or_else(|| key(Key::Lists, frame.lists_key?));
        if let Some(fixed) = fixed {
            return Some(on(Some(fixed), None, at));
        }
        if frame.tabs.contains(at) {
            let down = at[1] - frame.tabs.y + self.tabs;
            let tab = (down / TAB).floor().max(0.0) as usize;
            let rect = Rect::new(
                frame.tabs.x,
                frame.tabs.y - self.tabs + TAB * tab as f32,
                frame.tabs.w,
                TAB,
            );
            let known = tab < view.cockpit.panels.len();
            return Some(on(
                known.then_some((Key::Tab(tab), rect)),
                Some(Area::Tabs),
                at,
            ));
        }
        if let Some(pane) = self.pane(view, frame)
            && pane.rect.contains(at)
        {
            let most = (pane.height - pane.view.h).max(0.0);
            let found = pane.key_at(at, self.pane.min(most));
            let found = found.map(|(key, rect)| (Key::Pane(key), rect));
            return Some(on(found, Some(Area::Pane), at));
        }
        let sheet = self.sheet(view, frame);
        if let Some(rail) = sheet.rail
            && [rail.up, rail.track, rail.down]
                .iter()
                .any(|part| part.contains(at))
        {
            let found = key(Key::SheetUp, rail.up).or_else(|| key(Key::SheetDown, rail.down));
            let area = found.is_none().then_some(Area::Track);
            return Some(on(found, area, at));
        }
        if frame.sheet.contains(at) {
            None
        } else {
            Some(Grip::Spent)
        }
    }

    fn moved(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (finger, at): (u64, [f32; 2]),
        answer: &mut PageAnswer,
    ) {
        match self.fingers.get(&finger).copied() {
            Some(Grip::Control(hold)) => {
                if !self.take_along(view, now, (&hold, at), answer) {
                    self.fingers.insert(finger, Grip::Spent);
                    self.let_go_of(view, now, &hold, answer);
                }
            }
            Some(Grip::Page {
                key,
                area,
                from,
                last,
                drags,
            }) => {
                let far = (at[0] - from[0]).hypot(at[1] - from[1]);
                let drags = drags || (area.is_some() && far > DRAGS);
                if let (true, Some(area)) = (drags, area) {
                    self.drag(view, area, last[1] - at[1]);
                }
                let last = if drags { at } else { last };
                self.fingers.insert(
                    finger,
                    Grip::Page {
                        key,
                        area,
                        from,
                        last,
                        drags,
                    },
                );
            }
            Some(Grip::Spent) | None => {}
        }
    }

    /// Scrolls `area` by `far` millimetres of finger, downwards positive.
    fn drag(&mut self, view: &CockpitView<'_>, area: Area, far: f32) {
        let frame = self.frame();
        match area {
            Area::Tabs => self.scroll_tabs(view, &frame, far),
            Area::Pane => self.scroll_pane(view, &frame, far),
            Area::Sheet => self.scroll_sheet(view, &frame, far),
            Area::Track => {
                let whole = self.sheet(view, &frame).layout.height;
                let track = frame.rail().track.h.max(1.0);
                // The thumb goes with the finger, and so the sheet the other way.
                self.scroll_sheet(view, &frame, -far * whole / track);
            }
        }
    }

    fn lift(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        (finger, at): (u64, [f32; 2]),
        meant: bool,
        answer: &mut PageAnswer,
    ) {
        match self.fingers.remove(&finger) {
            Some(Grip::Control(hold)) => self.let_go_of(view, now, &hold, answer),
            Some(Grip::Page {
                key: Some((key, rect)),
                drags: false,
                ..
            }) if meant && rect.contains(at) => self.tap(view, now, key, answer),
            _ => {}
        }
    }

    fn tap(&mut self, view: &CockpitView<'_>, now: SimInstant, key: Key, answer: &mut PageAnswer) {
        let frame = self.frame();
        match key {
            Key::Close => {
                answer.actions.extend(self.let_go(view));
                answer.closes = true;
            }
            Key::Lists => self.lists_shown = !self.lists_shown,
            Key::Tab(tab) => {
                if tab != self.open {
                    answer.actions.extend(self.lift_from_sheet(view));
                    self.open = tab;
                    self.answer = None;
                }
            }
            Key::SheetUp => self.scroll_sheet(view, &frame, -PAGE * frame.sheet.h),
            Key::SheetDown => self.scroll_sheet(view, &frame, PAGE * frame.sheet.h),
            Key::Pane(key) => self.tap_pane(view, now, key, answer),
        }
    }

    fn tap_pane(
        &mut self,
        view: &CockpitView<'_>,
        now: SimInstant,
        key: PaneKey,
        answer: &mut PageAnswer,
    ) {
        match key {
            PaneKey::Open(list) => {
                self.open_list(list);
                self.runner.update(view, now);
                self.see_present(view);
            }
            PaneKey::All => {
                self.runner.close();
                self.pane = 0.0;
            }
            PaneKey::Restart => {
                self.runner.restart();
                self.runner.update(view, now);
                self.see_present(view);
            }
            PaneKey::Tick(item) => {
                self.runner.tick(item);
                if self.runner.update(view, now) > 0 {
                    self.see_present(view);
                }
            }
            PaneKey::Show => self.show_item(view, self.runner.present(), answer),
            PaneKey::Item(item) => self.show_item(view, Some(item), answer),
        }
    }

    /// Goes to what the item of the number `item` is about, or says that there is nothing to
    /// go to.
    fn show_item(&mut self, view: &CockpitView<'_>, item: Option<usize>, answer: &mut PageAnswer) {
        let list = self.runner.open_list();
        let found = list
            .zip(item)
            .and_then(|(list, item)| list.items.get(item))
            .map(|item| (engraved(&item.call), view.pointed_at(item)));
        let said = match found {
            None => "THE LIST IS FINISHED".to_owned(),
            Some((call, things)) => match things.first() {
                Some(thing) => {
                    answer.actions.extend(self.show(view, *thing));
                    return;
                }
                None => format!("{call} - NOTHING IN THE COCKPIT SHOWS IT"),
            },
        };
        self.answer = Some((said, false));
    }
}

/// A finger on the page itself that has just gone down.
fn on(key: Option<(Key, Rect)>, area: Option<Area>, at: [f32; 2]) -> Grip {
    Grip::Page {
        key,
        area,
        from: at,
        last: at,
        drags: false,
    }
}
