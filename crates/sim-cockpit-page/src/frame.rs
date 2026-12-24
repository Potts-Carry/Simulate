//! How the page divides the surface: the bar at its head, the panels to choose from, the
//! sheet of the open one, the checklists, and the line in which the page answers.

use crate::drawing::Rect;
use crate::layout::TARGET;

/// The height of the bar at the head, millimetres.
const HEAD: f32 = 11.5;
/// The height of the line at the foot, millimetres.
const FOOT: f32 = 7.0;
/// The most the list of panels takes, millimetres, and the most of the width.
const TABS: f32 = 38.0;
const TABS_SHARE: f32 = 0.28;
/// The least it takes, so that a word of eleven letters is not broken.
const TABS_LEAST: f32 = 19.0;
/// The most the checklists take beside the sheet, millimetres, and the most of the width.
const PANE: f32 = 66.0;
const PANE_SHARE: f32 = 0.36;
/// What the checklists take of the height when they are under the sheet.
const PANE_BELOW: f32 = 0.42;
/// The least width of a sheet on which a knob can be worked, millimetres.
const SHEET_LEAST: f32 = 36.0;
/// The height of the title over a sheet, millimetres.
const TITLE: f32 = 5.0;
/// The height of one panel in the list of panels, millimetres.
pub(crate) const TAB: f32 = 10.0;
/// What is left between the parts, millimetres.
const GAP: f32 = 1.2;

/// The parts of the page, millimetres from the top left corner of the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    /// The whole surface.
    pub(crate) page: Rect,
    /// What is written in the bar at the head.
    pub(crate) words: Rect,
    /// The key that shows and hides the checklists; none in an aircraft without any.
    pub(crate) lists_key: Option<Rect>,
    /// The key that closes the page.
    pub(crate) close_key: Rect,
    /// The list of panels.
    pub(crate) tabs: Rect,
    /// The title of the open panel.
    pub(crate) title: Rect,
    /// What is seen of the sheet, with the rail that scrolls it.
    pub(crate) sheet: Rect,
    /// The checklists, when they are shown.
    pub(crate) pane: Option<Rect>,
    /// The line in which the page answers.
    pub(crate) foot: Rect,
}

/// What the rail beside a sheet higher than its view consists of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rail {
    pub(crate) up: Rect,
    pub(crate) down: Rect,
    /// Between the two, where the thumb runs.
    pub(crate) track: Rect,
}

impl Frame {
    /// Divides a surface of `size` whose edges the system covers by `[left, top, right,
    /// bottom]`, all in millimetres.
    pub(crate) fn new(
        [width, height]: [f32; 2],
        [left, top, right, bottom]: [f32; 4],
        has_lists: bool,
        lists_shown: bool,
    ) -> Self {
        let page = Rect::new(0.0, 0.0, width, height);
        let free = Rect::new(
            left + GAP,
            top + GAP,
            (width - left - right - 2.0 * GAP).max(1.0),
            (height - top - bottom - 2.0 * GAP).max(1.0),
        );
        let close_key = Rect::new(free.right() - 11.0, free.y, 11.0, TARGET);
        let lists_key =
            has_lists.then(|| Rect::new(close_key.x - GAP - 15.5, free.y, 15.5, TARGET));
        let words_end = lists_key.map_or(close_key.x, |key| key.x) - GAP;
        let words = Rect::new(free.x, free.y, (words_end - free.x).max(1.0), TARGET);
        let foot = Rect::new(free.x, free.bottom() - FOOT, free.w, FOOT);
        let below = free.y + HEAD;
        let mut body = Rect::new(free.x, below, free.w, (foot.y - GAP - below).max(1.0));
        let pane = (has_lists && lists_shown).then(|| {
            if width >= height {
                let wide = PANE.min(free.w * PANE_SHARE);
                body.w -= wide + GAP;
                Rect::new(body.right() + GAP, body.y, wide, body.h)
            } else {
                let high = body.h * PANE_BELOW;
                body.h -= high + GAP;
                Rect::new(body.x, body.bottom() + GAP, body.w, high)
            }
        });
        let tabs = Rect::new(
            body.x,
            body.y,
            TABS.min((free.w * TABS_SHARE).max(TABS_LEAST)),
            body.h,
        );
        let left = tabs.right() + GAP;
        let title = Rect::new(left, body.y, (body.right() - left).max(1.0), TITLE);
        let sheet = Rect::new(
            left,
            title.bottom(),
            title.w,
            (body.bottom() - title.bottom()).max(1.0),
        );
        Self {
            page,
            words,
            lists_key,
            close_key,
            tabs,
            title,
            sheet,
            pane,
            foot,
        }
    }

    /// The width a sheet has beside its rail; none where the rail would leave too little,
    /// and the sheet is scrolled by a finger on it alone.
    pub(crate) fn beside_rail(&self) -> Option<f32> {
        let width = self.sheet.w - TARGET - GAP;
        (width >= SHEET_LEAST).then_some(width)
    }

    /// The rail to the right of the sheet.
    pub(crate) fn rail(&self) -> Rail {
        let x = self.sheet.right() - TARGET;
        let key = |y: f32| Rect::new(x, y, TARGET, TARGET);
        let (up, down) = (key(self.sheet.y), key(self.sheet.bottom() - TARGET));
        let track = Rect::new(x, up.bottom(), TARGET, (down.y - up.bottom()).max(0.0));
        Rail { up, down, track }
    }
}
