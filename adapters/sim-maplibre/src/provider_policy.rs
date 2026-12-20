//! Sealed data-licensing policy types guarding display-only providers (such as Google
//! Photorealistic 3D Tiles) from leaking pixels, geometry, depth, or raycasts into
//! simulation, physics, analytics, coverage, sensor processing, or replay packages.

use crate::GoogleTilesStatus;

mod sealed {
    pub trait Sealed {}
}

/// Compile-time policy contract describing what a data/tile provider permits downstream.
///
/// Sealed so external crates cannot forge permissions for display-only imagery.
pub trait ProviderPolicy: sealed::Sealed + Copy + Default {
    /// Runtime equivalent of this policy marker.
    const POLICY: DataLicensePolicy;
}

/// Marker trait permitting CPU pixel readback from a texture rendered by this provider.
pub trait ReadbackAllowed: ProviderPolicy {}

/// Marker trait permitting optical/EVS/synthetic sensor simulation on this provider's imagery.
pub trait SensorSimAllowed: ProviderPolicy {}

/// Marker trait permitting mesh extraction, depth-probe raycasts, or analytics queries.
pub trait MeshQueryAllowed: ProviderPolicy {}

/// Default display-only policy (e.g., Google Photorealistic 3D Tiles).
///
/// Implements [`ProviderPolicy`] only — intentionally omits [`ReadbackAllowed`],
/// [`SensorSimAllowed`], and [`MeshQueryAllowed`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestrictedDisplayOnly;

impl sealed::Sealed for RestrictedDisplayOnly {}

impl ProviderPolicy for RestrictedDisplayOnly {
    const POLICY: DataLicensePolicy = DataLicensePolicy::RestrictedDisplayOnly;
}

/// Open/self-hosted policy for terrain and catalog sources cleared for simulation & analytics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnalyticsLicensed;

impl sealed::Sealed for AnalyticsLicensed {}

impl ProviderPolicy for AnalyticsLicensed {
    const POLICY: DataLicensePolicy = DataLicensePolicy::AnalyticsLicensed;
}

impl ReadbackAllowed for AnalyticsLicensed {}
impl SensorSimAllowed for AnalyticsLicensed {}
impl MeshQueryAllowed for AnalyticsLicensed {}

/// Runtime mirror of [`ProviderPolicy`] for dynamic slot/session boundary guards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataLicensePolicy {
    /// Display-only provider: readback, sensor simulation, and mesh/depth queries are forbidden.
    #[default]
    RestrictedDisplayOnly,
    /// Licensed/open provider: readback, sensor simulation, and mesh/depth queries are permitted.
    AnalyticsLicensed,
}

impl DataLicensePolicy {
    /// Whether CPU pixel readback is permitted under this policy.
    #[must_use]
    pub const fn allows_readback(self) -> bool {
        matches!(self, Self::AnalyticsLicensed)
    }

    /// Whether synthetic sensor simulation is permitted under this policy.
    #[must_use]
    pub const fn allows_sensor_sim(self) -> bool {
        matches!(self, Self::AnalyticsLicensed)
    }

    /// Whether depth-probe raycasts, mesh queries, or analytics extraction are permitted.
    #[must_use]
    pub const fn allows_mesh_query(self) -> bool {
        matches!(self, Self::AnalyticsLicensed)
    }
}

/// Witness value proving a non-empty provider copyright attribution caption is ready to render.
///
/// Marked `#[must_use]` so callers cannot silently discard required attribution.
#[must_use = "required provider attribution must be rendered or forwarded to the HUD"]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributionProof {
    text: String,
}

impl AttributionProof {
    /// Constructs a proof only when `raw` contains non-whitespace attribution text.
    #[must_use]
    pub fn from_non_empty(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| Self {
            text: trimmed.to_owned(),
        })
    }

    /// Borrowed attribution caption string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Consumes the proof and returns the owned attribution caption.
    #[must_use]
    pub fn into_string(self) -> String {
        self.text
    }
}

/// Extracts an [`AttributionProof`] from a [`GoogleTilesStatus`] when active with non-empty text.
#[must_use]
pub fn attribution_proof_for(status: &GoogleTilesStatus) -> Option<AttributionProof> {
    match status {
        GoogleTilesStatus::Active { attribution, .. } => {
            AttributionProof::from_non_empty(attribution)
        }
        GoogleTilesStatus::Disabled
        | GoogleTilesStatus::Connecting
        | GoogleTilesStatus::Error { .. } => None,
    }
}

/// Type-level gate helper usable by callers requiring readback capability at compile time.
#[must_use]
pub const fn assert_readback_allowed<P: ReadbackAllowed>(_policy: P) -> bool {
    P::POLICY.allows_readback()
}

/// Type-level gate helper usable by callers requiring sensor-simulation capability.
#[must_use]
pub const fn assert_sensor_sim_allowed<P: SensorSimAllowed>(_policy: P) -> bool {
    P::POLICY.allows_sensor_sim()
}

/// Type-level gate helper usable by callers requiring mesh/depth query capability.
#[must_use]
pub const fn assert_mesh_query_allowed<P: MeshQueryAllowed>(_policy: P) -> bool {
    P::POLICY.allows_mesh_query()
}

#[cfg(test)]
mod tests {
    use super::{
        AnalyticsLicensed, AttributionProof, DataLicensePolicy, ProviderPolicy,
        RestrictedDisplayOnly, assert_mesh_query_allowed, assert_readback_allowed,
        assert_sensor_sim_allowed, attribution_proof_for,
    };
    use crate::GoogleTilesStatus;

    #[test]
    fn default_policy_is_restricted_display_only() {
        assert_eq!(
            DataLicensePolicy::default(),
            DataLicensePolicy::RestrictedDisplayOnly
        );
        assert_eq!(
            RestrictedDisplayOnly::POLICY,
            DataLicensePolicy::RestrictedDisplayOnly
        );
        assert!(!RestrictedDisplayOnly::POLICY.allows_readback());
        assert!(!RestrictedDisplayOnly::POLICY.allows_sensor_sim());
        assert!(!RestrictedDisplayOnly::POLICY.allows_mesh_query());
    }

    #[test]
    fn analytics_licensed_grants_capabilities_and_status_tracks_policy() {
        assert!(assert_readback_allowed(AnalyticsLicensed));
        assert!(assert_sensor_sim_allowed(AnalyticsLicensed));
        assert!(assert_mesh_query_allowed(AnalyticsLicensed));
        assert_eq!(
            GoogleTilesStatus::Disabled.policy(),
            DataLicensePolicy::AnalyticsLicensed
        );
        assert_eq!(
            GoogleTilesStatus::Connecting.policy(),
            DataLicensePolicy::RestrictedDisplayOnly
        );
        let active = GoogleTilesStatus::Active {
            loaded_tiles: 3,
            drawn_tiles: 2,
            in_flight: 1,
            attribution: "  Google, Vexcel  ".to_owned(),
        };
        assert_eq!(active.policy(), DataLicensePolicy::RestrictedDisplayOnly);
        assert_eq!(
            attribution_proof_for(&active)
                .as_ref()
                .map(AttributionProof::as_str),
            Some("Google, Vexcel")
        );
        assert!(AttributionProof::from_non_empty("   ").is_none());
    }
}
