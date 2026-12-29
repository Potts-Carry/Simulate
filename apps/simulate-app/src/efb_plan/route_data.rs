//! The navigation data that typed route text is read with, and how far its download is.
//!
//! Only the web page has a source of it. It gets the data when somebody begins to type a route,
//! because most visits need none of it. Text that needs the data before it is here waits for it.

use std::cell::{Ref, RefCell};
use std::fmt;
use std::rc::Rc;

use flightdeck_map::published_navdata::RouteNavdata;

/// Navigation data that everyone with a copy of this handle shares.
#[derive(Clone, Default)]
pub struct RouteData(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    navdata: RouteNavdata,
    progress: Progress,
    /// Text that was entered before the data was here.
    waiting: Option<String>,
}

/// How far the download is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    /// Nobody asked for data. Without a source of it, that stays so.
    #[default]
    NotAsked,
    /// The download is under way.
    Loading,
    /// The data is here. Its cycle can still end.
    Ready,
    /// There is none, for the reason in words.
    Failed(String),
}

impl fmt::Debug for RouteData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The data itself is millions of bytes.
        f.debug_tuple("RouteData").field(&self.progress()).finish()
    }
}

impl RouteData {
    /// How far the download is.
    #[must_use]
    pub fn progress(&self) -> Progress {
        self.0.borrow().progress.clone()
    }

    /// How far the download is, in words.
    #[must_use]
    pub fn status(&self) -> String {
        match self.progress() {
            Progress::NotAsked => String::new(),
            Progress::Loading => "Loading the navigation data.".to_owned(),
            Progress::Ready => {
                let navdata = self.navdata();
                let cycle = navdata.cycle().map_or("", |cycle| &cycle.airac_code);
                format!("Navigation data of cycle {cycle} is here.")
            }
            Progress::Failed(reason) => format!("There is no navigation data: {reason}."),
        }
    }

    /// The data itself.
    pub(super) fn navdata(&self) -> Ref<'_, RouteNavdata> {
        Ref::map(self.0.borrow(), |state| &state.navdata)
    }

    /// Begins a download, unless one is under way or the data that is here is in force at
    /// `now_utc_s`. Returns whether the caller has to do it and call [`Self::end`].
    #[must_use]
    pub fn begin(&self, now_utc_s: f64) -> bool {
        let mut state = self.0.borrow_mut();
        let is_wanted = match state.progress {
            Progress::NotAsked | Progress::Failed(_) => true,
            Progress::Loading => false,
            Progress::Ready => !state.navdata.is_in_force(now_utc_s),
        };
        if is_wanted {
            state.progress = Progress::Loading;
        }
        is_wanted
    }

    /// Takes what came of the download.
    pub fn end(&self, loaded: Result<RouteNavdata, String>) {
        let mut state = self.0.borrow_mut();
        match loaded {
            Ok(navdata) => {
                state.navdata = navdata;
                state.progress = Progress::Ready;
            }
            Err(reason) => {
                // What was here is not in force any more, or there was nothing.
                state.navdata = RouteNavdata::default();
                state.progress = Progress::Failed(reason);
            }
        }
    }

    /// Remembers `text` until the download ends.
    pub(super) fn wait_with(&self, text: &str) {
        self.0.borrow_mut().waiting = Some(text.to_owned());
    }

    /// Whether `text`, which stands in the field now, waited for a download that has ended. Says so
    /// once. Text that was changed since it was entered does not wait any more.
    #[must_use]
    pub fn takes_waiting(&self, text: &str) -> bool {
        let mut state = self.0.borrow_mut();
        state.progress != Progress::Loading
            && state
                .waiting
                .take()
                .is_some_and(|waiting| waiting == text.trim())
    }

    /// Gets the data if it is not here, and calls `when_ended` after the download. Returns whether
    /// that began a download.
    #[cfg(target_arch = "wasm32")]
    pub fn request(&self, when_ended: impl FnOnce() + 'static) -> bool {
        let is_wanted = self.begin(crate::sky_rig::wall_clock_utc_s());
        if is_wanted {
            crate::platform::load_route_data(self.clone(), when_ended);
        }
        is_wanted
    }

    /// A desktop has no source of the data, so no download begins.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn request(&self, _when_ended: impl FnOnce() + 'static) -> bool {
        false
    }
}
