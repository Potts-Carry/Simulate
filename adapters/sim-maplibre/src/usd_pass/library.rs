//! The airframes the aircraft pass can draw: the scene's own asset, which every traffic
//! aircraft uses, and the ownship airframe (or custom livery stage) chosen for the vehicle
//! being flown.
//!
//! Procedural airframes are built and uploaded once, on first selection, so switching
//! vehicles back and forth never rebuilds or re-uploads a mesh.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

use crate::usd_aircraft::{Card, LiveFace};
use crate::{BuiltinAirframe, MapAdapterError, UsdAircraftAsset};

mod structural;

pub use structural::StructuralDatum;

/// Opaque handle to a registered non-ownship traffic or ground-NPC OpenUSD airframe model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrafficModelId(pub u32);

/// Visual 3D airframe model rendered for ownship in external and cabin views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OwnshipVisualKind {
    /// No 3D ownship airframe mesh (e.g. reentry capsule without external mesh).
    Hidden,
    /// Cessna 172S Skyhawk SP (`UsdAircraftAsset::embedded_n642sp` by default).
    #[default]
    C172,
    /// Cessna 172P Skyhawk II / Reims F172P (`UsdAircraftAsset::embedded_c172p_d_ecjb` by default).
    C172p,
    /// Procedural Lockheed P-38G Lightning twin-boom fighter (`UsdAircraftAsset::p38g`).
    P38g,
    /// Procedural Lockheed WP-3D Orion NOAA Hurricane Hunter (`UsdAircraftAsset::wp3d`).
    Wp3d,
    /// Procedural fixed-wing trainer / corridor UAV (`UsdAircraftAsset::fixed_wing_uav`).
    FixedWingUav,
    /// Procedural Holybro X500 quadrotor (`UsdAircraftAsset::x500_quadrotor`).
    QuadrotorX500,
    /// Procedural Apollo Lunar Module (`UsdAircraftAsset::lunar_lander`).
    LunarLander,
    /// Single-stage multi-body test rocket `Raketa` (`UsdAircraftAsset::embedded_raketa`).
    Raketa,
    /// Runtime-imported external vehicle slot loaded from a `syspack` directory.
    External(u16),
}

/// Which uploaded asset a draw's part index refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum AssetKey {
    /// The asset the scene was built with (used for traffic).
    Scene,
    /// [`UsdAircraftAsset::embedded_n642sp`]: default C-172S ownship tail (`N642SP`).
    C172Tail,
    /// [`UsdAircraftAsset::embedded_c172p_d_ecjb`]: default C-172P ownship tail (`D-ECJB`).
    C172pTail,
    /// Explicitly selected or runtime-imported ownship livery stage.
    CustomOwnship(u32),
    /// Non-ownship traffic or ground-NPC airframe uploaded via [`AircraftLibrary::register_traffic_model`].
    TrafficModel(TrafficModelId),
    /// [`UsdAircraftAsset::p38g`].
    P38g,
    /// [`UsdAircraftAsset::wp3d`].
    Wp3d,
    /// [`UsdAircraftAsset::fixed_wing_uav`].
    FixedWingUav,
    /// [`UsdAircraftAsset::x500_quadrotor`].
    QuadrotorX500,
    /// [`UsdAircraftAsset::lunar_lander`].
    LunarLander,
    /// [`UsdAircraftAsset::embedded_raketa`].
    Raketa,
    /// Groomed polar snow skiway mesh keyed by quantized runway dimensions.
    PolarSkiway(super::skiway::PolarSkiwayKey),
}

impl OwnshipVisualKind {
    /// The asset this airframe draws from, or `None` when ownship is hidden or custom-supplied.
    const fn asset_key(self) -> Option<AssetKey> {
        match self {
            Self::Hidden | Self::External(_) => None,
            Self::C172 => Some(AssetKey::C172Tail),
            Self::C172p => Some(AssetKey::C172pTail),
            Self::P38g => Some(AssetKey::P38g),
            Self::Wp3d => Some(AssetKey::Wp3d),
            Self::FixedWingUav => Some(AssetKey::FixedWingUav),
            Self::QuadrotorX500 => Some(AssetKey::QuadrotorX500),
            Self::LunarLander => Some(AssetKey::LunarLander),
            Self::Raketa => Some(AssetKey::Raketa),
        }
    }
}

/// Builds `kind`'s airframe, or takes the process's shared copy of a built-in one; `None`
/// for a selection that draws no airframe of its own.
fn ownship_airframe(
    kind: OwnshipVisualKind,
) -> Result<Option<Arc<UsdAircraftAsset>>, MapAdapterError> {
    match kind {
        OwnshipVisualKind::P38g => UsdAircraftAsset::p38g_shared().map(Some),
        OwnshipVisualKind::Wp3d => UsdAircraftAsset::wp3d_shared().map(Some),
        OwnshipVisualKind::FixedWingUav => UsdAircraftAsset::fixed_wing_uav_shared().map(Some),
        OwnshipVisualKind::QuadrotorX500 => UsdAircraftAsset::x500_quadrotor_shared().map(Some),
        OwnshipVisualKind::LunarLander => UsdAircraftAsset::lunar_lander_shared().map(Some),
        OwnshipVisualKind::Raketa => UsdAircraftAsset::builtin(BuiltinAirframe::Raketa).map(Some),
        OwnshipVisualKind::C172 => UsdAircraftAsset::builtin(BuiltinAirframe::N642sp).map(Some),
        OwnshipVisualKind::C172p => UsdAircraftAsset::builtin(BuiltinAirframe::DEcjb).map(Some),
        OwnshipVisualKind::Hidden | OwnshipVisualKind::External(_) => Ok(None),
    }
}

/// The airframe under `key` of those built so far. It takes the fields of the library apart, for
/// one that changes another field with it.
fn built<'a>(
    scene: &'a UsdAircraftAsset,
    procedural: &'a BTreeMap<AssetKey, Arc<UsdAircraftAsset>>,
    key: AssetKey,
) -> Option<(AssetKey, &'a UsdAircraftAsset)> {
    match key {
        AssetKey::Scene => Some((key, scene)),
        other => Some((key, procedural.get(&other)?.as_ref())),
    }
}

/// Every airframe built so far and the current ownship selection.
pub(crate) struct AircraftLibrary {
    scene: Arc<UsdAircraftAsset>,
    procedural: BTreeMap<AssetKey, Arc<UsdAircraftAsset>>,
    ownship: OwnshipVisualKind,
    custom_ownship_key: Option<AssetKey>,
    next_custom_gen: u32,
    next_traffic_id: u32,
    live_faces: BTreeMap<String, LiveFace>,
    cockpit_poses: super::cockpit_poses::OwnshipCockpitPoses,
    panel_lamps: super::panel_lamps::OwnshipLamps,
}

/// The library shared between a scene and its render-graph prepare system.
pub(crate) type SharedAircraftLibrary = Rc<RefCell<AircraftLibrary>>;

impl AircraftLibrary {
    /// A library drawing `scene` for traffic and, by default, ownship.
    pub(crate) fn new(scene: Arc<UsdAircraftAsset>) -> Self {
        Self {
            scene,
            procedural: BTreeMap::new(),
            ownship: OwnshipVisualKind::default(),
            custom_ownship_key: None,
            next_custom_gen: 0,
            next_traffic_id: 0,
            live_faces: BTreeMap::new(),
            cockpit_poses: super::cockpit_poses::OwnshipCockpitPoses::default(),
            panel_lamps: super::panel_lamps::OwnshipLamps::default(),
        }
    }

    /// Replaces bands of the live picture `name` from `first_row` down.
    pub(crate) fn redraw_live_face(
        &mut self,
        name: &str,
        first_row: u32,
        rgba: &[u8],
    ) -> Result<(), MapAdapterError> {
        if let Some(face) = self.live_faces.get_mut(name) {
            return face.redraw(first_row, rgba);
        }
        let mut face = LiveFace::dark();
        face.redraw(first_row, rgba)?;
        self.live_faces.insert(name.to_owned(), face);
        Ok(())
    }

    /// Has the face `name` show `card` as it is drawn now.
    pub(crate) fn show_live_card(&mut self, name: String, card: Card) {
        let face = self.live_faces.entry(name);
        face.or_insert_with(LiveFace::dark).show(card);
    }

    /// The pictures drawn by the host, by the name of the face they replace.
    pub(crate) const fn live_faces(&self) -> &BTreeMap<String, LiveFace> {
        &self.live_faces
    }

    /// Current ownship selection.
    pub(crate) const fn ownship_kind(&self) -> OwnshipVisualKind {
        self.ownship
    }

    /// Selects ownship's airframe, building a procedural one (or default C-172 tail) the first
    /// time it is chosen and clearing any custom livery override.
    pub(crate) fn select_ownship(
        &mut self,
        kind: OwnshipVisualKind,
    ) -> Result<(), MapAdapterError> {
        if let Some(key) = kind.asset_key()
            && !self.procedural.contains_key(&key)
            && let Some(asset) = ownship_airframe(kind)?
        {
            self.procedural.insert(key, asset);
        }
        self.ownship = kind;
        self.custom_ownship_key = None;
        self.rebind_cockpit();
        Ok(())
    }

    /// Registers a non-ownship traffic / ground-NPC airframe model and returns its handle.
    pub(crate) fn register_traffic_model(
        &mut self,
        asset: Arc<UsdAircraftAsset>,
    ) -> TrafficModelId {
        self.next_traffic_id = self.next_traffic_id.wrapping_add(1);
        let id = TrafficModelId(self.next_traffic_id);
        self.procedural.insert(AssetKey::TrafficModel(id), asset);
        id
    }

    /// Installs an explicit ownship [`UsdAircraftAsset`] (built-in non-default livery or
    /// runtime-imported external livery/variant) while traffic keeps `scene`.
    pub(crate) fn set_custom_ownship(&mut self, asset: Arc<UsdAircraftAsset>) {
        if let Some(prev) = self.custom_ownship_key.take() {
            self.procedural.remove(&prev);
        }
        self.next_custom_gen = self.next_custom_gen.wrapping_add(1);
        let key = AssetKey::CustomOwnship(self.next_custom_gen);
        self.procedural.insert(key, asset);
        self.custom_ownship_key = Some(key);
        self.rebind_cockpit();
    }

    /// Finds the parts that move and glow in the airframe that is ownship now.
    fn rebind_cockpit(&mut self) {
        let key = self.asset_for(true).map(|(key, _)| key);
        let asset = key.and_then(|key| built(&self.scene, &self.procedural, key));
        self.cockpit_poses.rebind(asset);
        self.panel_lamps.rebind(asset);
    }

    /// Updates per-prim ownship cockpit-control delta transforms without rebuilding meshes.
    pub(crate) fn set_ownship_cockpit_poses(
        &mut self,
        prim_paths: &[String],
        transforms: &[glam::DMat4],
    ) {
        let key = self.asset_for(true).map(|(key, _)| key);
        let asset = key.and_then(|key| built(&self.scene, &self.procedural, key));
        self.cockpit_poses.set_poses(asset, prim_paths, transforms);
    }

    /// Lights ownship's panel lamps at `prim_paths` as `light` says and no others.
    pub(crate) fn light_ownship_lamps(&mut self, prim_paths: &[String], light: &[[f32; 3]]) {
        let key = self.asset_for(true).map(|(key, _)| key);
        let asset = key.and_then(|key| built(&self.scene, &self.procedural, key));
        self.panel_lamps.set(asset, prim_paths, light);
    }

    /// Clears all ownship cockpit-control pose overrides.
    pub(crate) fn clear_ownship_cockpit_poses(&mut self) {
        self.cockpit_poses.clear();
    }

    /// Returns the USD airframe-frame delta override for `part_index` on `asset_key`.
    pub(crate) fn ownship_cockpit_delta(
        &self,
        asset_key: AssetKey,
        part_index: usize,
    ) -> Option<glam::DMat4> {
        self.cockpit_poses.delta_for_part(asset_key, part_index)
    }

    /// Evaluates draws for one aircraft instance, applying ownship 3D cockpit pose overrides
    /// and the light of its panel lamps.
    pub(crate) fn evaluate_instance_draws(
        &self,
        asset_key: AssetKey,
        asset: &UsdAircraftAsset,
        instance: &super::AircraftInstance,
        role: crate::SlotCameraRole,
        shutter_s: f64,
    ) -> Vec<crate::UsdPartDraw> {
        if instance.ownship {
            asset.evaluate_draws_with_poses(
                &instance.articulation,
                role,
                shutter_s,
                |idx| self.ownship_cockpit_delta(asset_key, idx),
                |idx| self.panel_lamps.of_part(asset_key, idx),
            )
        } else {
            asset.evaluate_draws_exposed(&instance.articulation, role, shutter_s)
        }
    }

    /// Whether `part_index` on `asset_key` has an active cockpit pose override.
    pub(crate) fn ownship_has_cockpit_override(
        &self,
        asset_key: AssetKey,
        part_index: usize,
    ) -> bool {
        self.cockpit_poses.has_override(asset_key, part_index)
    }

    /// Active ownship [`UsdAircraftAsset`] reference, if visible.
    pub(crate) fn active_ownship_asset(&self) -> Option<Arc<UsdAircraftAsset>> {
        let (key, _) = self.asset_for(true)?;
        match key {
            AssetKey::Scene => Some(Arc::clone(&self.scene)),
            other => self.procedural.get(&other).cloned(),
        }
    }

    /// The asset an aircraft draws from: ownship follows the selection, traffic the scene.
    pub(crate) fn asset_for(&self, ownship: bool) -> Option<(AssetKey, &UsdAircraftAsset)> {
        self.asset_for_instance(ownship, None)
    }

    /// The asset an instance draws from: ownship follows selection/custom override;
    /// non-ownship uses `model_id` when supplied or falls back to `scene`.
    pub(crate) fn asset_for_instance(
        &self,
        ownship: bool,
        model_id: Option<TrafficModelId>,
    ) -> Option<(AssetKey, &UsdAircraftAsset)> {
        if ownship && self.ownship == OwnshipVisualKind::Hidden {
            return None;
        }
        if ownship
            && let Some(custom_key) = self.custom_ownship_key
            && let Some(asset) = self.get(custom_key)
        {
            return Some((custom_key, asset));
        }
        if !ownship
            && let Some(id) = model_id
            && let Some(asset) = self.get(AssetKey::TrafficModel(id))
        {
            return Some((AssetKey::TrafficModel(id), asset));
        }
        let mut key = if ownship {
            match self.ownship {
                OwnshipVisualKind::External(_) => AssetKey::Scene,
                other => other.asset_key()?,
            }
        } else {
            AssetKey::Scene
        };
        if matches!(key, AssetKey::C172Tail | AssetKey::C172pTail)
            && !self.procedural.contains_key(&key)
        {
            key = AssetKey::Scene;
        }
        self.get(key).map(|asset| (key, asset))
    }

    /// Ensures a groomed polar skiway mesh for `spec` is built and resident.
    pub(crate) fn ensure_polar_skiway(&mut self, spec: super::skiway::PolarSkiwayKey) -> AssetKey {
        let key = AssetKey::PolarSkiway(spec);
        self.procedural
            .entry(key)
            .or_insert_with(|| Arc::new(super::skiway::build_polar_skiway(spec)));
        key
    }

    /// The asset uploaded under `key`, once built.
    pub(crate) fn get(&self, key: AssetKey) -> Option<&UsdAircraftAsset> {
        built(&self.scene, &self.procedural, key).map(|(_, asset)| asset)
    }

    /// Every asset built so far, for lazy GPU upload.
    pub(crate) fn resident(&self) -> impl Iterator<Item = (AssetKey, &UsdAircraftAsset)> {
        std::iter::once((AssetKey::Scene, self.scene.as_ref())).chain(
            self.procedural
                .iter()
                .map(|(key, asset)| (*key, asset.as_ref())),
        )
    }
}
