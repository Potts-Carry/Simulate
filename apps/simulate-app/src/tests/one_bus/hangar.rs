//! The aircraft the made-up systems are flown in: a copy of the C172P package under an id
//! of its own, in a folder that goes when the test does. As a package from outside it
//! flies on its flight model alone, whose properties can be read and held by name.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use sim_core::ControlInputs;
use sim_scenario::SimTimeScale;

use super::OneBusMaker;
use crate::error::AppSimError;
use crate::flight::Flight;
use crate::vehicles::FreeFlightVehicle;

/// A folder with the one package in it.
pub(crate) struct Package {
    folder: PathBuf,
    /// The id of the package.
    pub(crate) id: String,
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (path, copy) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_folder(&path, &copy);
        } else {
            std::fs::copy(&path, &copy).unwrap();
        }
    }
}

impl Package {
    /// The package for the test called `test`, which no other test shares.
    pub(crate) fn new(test: &str) -> Self {
        let id = format!("onebus_{test}");
        let name = format!("simulate_{id}_{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        drop(std::fs::remove_dir_all(&folder));
        let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vehicles/c172p");
        let package = folder.join(&id);
        copy_folder(&original, &package);
        let manifest = package.join("syspack.json");
        let written = std::fs::read_to_string(&manifest).unwrap();
        let renamed = written.replacen(r#""id": "c172p""#, &format!(r#""id": "{id}""#), 1);
        assert_ne!(renamed, written, "the manifest names the package");
        std::fs::write(&manifest, renamed).unwrap();
        Self { folder, id }
    }

    /// The folder the package lies in, as a program brings it.
    pub(crate) fn folder(&self) -> PathBuf {
        self.folder.clone()
    }

    /// A simulator that has read the package and has `maker` for the systems of aircraft.
    /// It still flies the aircraft it begins with.
    pub(crate) fn simulator(&self, maker: OneBusMaker) -> Flight {
        let mut flight = Flight::new().unwrap();
        flight.bring_packages(&[self.folder()]);
        flight.equip_systems(vec![Rc::new(maker)]).unwrap();
        flight
    }

    /// Begins a flight of `flight` in the air on the aircraft of the package.
    pub(crate) fn fly_in(&self, flight: &mut Flight) -> Result<(), AppSimError> {
        let slot = flight.liveries().external_slot_by_id(&self.id).unwrap();
        flight.select_vehicle(FreeFlightVehicle::External(slot))
    }

    /// A flight in the air on the aircraft of the package, with the systems `maker` builds.
    pub(crate) fn airborne(&self, maker: OneBusMaker) -> Flight {
        let mut flight = self.simulator(maker);
        self.fly_in(&mut flight).unwrap();
        flight
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

/// The controls of a pilot who lets the aircraft fly on.
pub(crate) fn cruise() -> ControlInputs {
    ControlInputs {
        throttle: 0.72,
        ..ControlInputs::default()
    }
}

/// Flies `seconds` in frames of `frame_s`.
pub(crate) fn fly(flight: &mut Flight, seconds: f64, frame_s: f64) {
    for _ in 0..(seconds / frame_s).round() as u32 {
        flight
            .advance_by(frame_s, cruise(), SimTimeScale::RealTime)
            .unwrap();
    }
}
