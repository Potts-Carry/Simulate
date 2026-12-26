//! The cockpit view that each aircraft was left with, kept between two starts.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::RestingView;

/// The cockpit views by aircraft, and the file they are kept in.
#[derive(Debug, Default)]
pub struct KeptViews {
    /// `None` keeps the views only while the app runs.
    file: Option<PathBuf>,
    views: BTreeMap<String, RestingView>,
    /// The aircraft whose view is on the screen.
    aircraft: Option<String>,
}

impl KeptViews {
    /// The views that `file` holds. One that cannot be read counts as empty, so that every
    /// aircraft starts with the view ahead.
    #[must_use]
    pub fn open(file: Option<PathBuf>) -> Self {
        let views = file.as_ref().and_then(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            serde_json::from_str::<BTreeMap<String, RestingView>>(&text)
                .inspect_err(|error| {
                    tracing::warn!(path = %path.display(), %error, "kept cockpit views ignored");
                })
                .ok()
        });
        Self {
            file,
            views: views.unwrap_or_default(),
            aircraft: None,
        }
    }

    /// Brings `resting` in line with the aircraft that flies now: another one than before gets
    /// the view it was left with, and a new view of the same one is kept.
    pub fn follow(&mut self, aircraft: &str, resting: &mut RestingView) {
        let kept = self.views.get(aircraft).copied().unwrap_or_default();
        if self.aircraft.as_deref() != Some(aircraft) {
            self.aircraft = Some(aircraft.to_owned());
            *resting = kept.within_limits();
        } else if *resting != kept.within_limits() {
            self.views.insert(aircraft.to_owned(), *resting);
            if let Err(error) = self.write() {
                tracing::warn!(%error, "the cockpit view is not kept for the next start");
            }
        }
    }

    /// Replaces the file as a whole, so that a stop in between leaves the old one.
    fn write(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let written = file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&written, serde_json::to_vec_pretty(&self.views)?)?;
        std::fs::rename(&written, file)
    }
}

/// Where the app keeps the cockpit views of this user; `None` in a browser.
#[must_use]
pub fn kept_views_file() -> Option<PathBuf> {
    let folder = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let settings = if cfg!(target_arch = "wasm32") {
        None
    } else if cfg!(windows) {
        folder("LOCALAPPDATA").map(|local| local.join("Simulate"))
    } else if cfg!(target_os = "macos") {
        folder("HOME").map(|home| home.join("Library/Application Support/Simulate"))
    } else {
        folder("XDG_CONFIG_HOME")
            .or_else(|| folder("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("simulate"))
    };
    settings.map(|settings| settings.join("cockpit-views.json"))
}
