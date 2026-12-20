//! OMS Mission Package Worksheet (MPW), compliance tiers, and CSRC/CSAS cybersecurity metadata.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::state::StatusPeriodSec;

/// Origin classification for visual/imagery products declared in a Mission Package Worksheet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VisualProductOrigin {
    /// No visual product origin declared.
    #[default]
    Unspecified,
    /// Open or self-hosted imagery/terrain cleared for simulation and deterministic CAL buses.
    AnalyticsLicensed,
    /// Display-only licensed imagery (e.g. Google 3D Tiles); forbidden on `DeterministicCalBus`.
    RestrictedDisplayOnly,
}

/// Canonical isolator role tag for a display-only visual boundary isolator.
pub const DISPLAY_ONLY_VISUAL_ISOLATOR_KIND: &str = "display_only_visual_isolator";

/// Marker descriptor for an OMS §6 isolator keeping restricted display-only visual products
/// off `DeterministicCalBus` services and subsystems.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayOnlyVisualIsolator {
    /// Stable isolator element identifier.
    pub id: String,
    /// Human-readable isolator label.
    pub name: String,
    /// Cyber Security Risk Category.
    pub csrc: Csrc,
    /// Cyber Security Architecture Standard tier.
    pub csas: Csas,
}

/// OMS Architecture Compliance Tier (§7.5, lowest-tier rollup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComplianceTier {
    /// Tier 1: basic status, control, position, tasking, and product metadata.
    Tier1 = 1,
    /// Tier 2: adds settings, capabilities, activities, requirements, and mission/resource plans.
    Tier2 = 2,
    /// Tier 3: adds full enterprise mission autonomy and extended service contracts.
    Tier3 = 3,
}

/// OMS Cyber Security Risk Category (§3.6 / §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Csrc {
    /// Low impact cybersecurity category.
    Low = 1,
    /// Moderate impact cybersecurity category.
    Moderate = 2,
    /// High impact cybersecurity category.
    High = 3,
}

/// Cyber Security Architecture Standard (CSAS) assurance level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Csas {
    /// Baseline CSAS tier.
    Tier1 = 1,
    /// Enhanced CSAS tier.
    Tier2 = 2,
    /// High-assurance CSAS tier.
    Tier3 = 3,
}

/// Element role in an OMS Mission Architecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArchitectureElementKind {
    /// Host platform / OMS integration environment.
    Platform,
    /// Physical hardware or virtualized mission subsystem (sensor, RF, weapon, EW).
    Subsystem,
    /// Software mission service communicating over the CAL.
    Service,
    /// Cross-domain or security isolator (assessed per Section 6, excluded from tier rollup).
    Isolator,
}

/// Single row of an OMS Mission Package Worksheet (MPW).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageElement {
    /// Stable element identifier.
    pub id: String,
    /// Human-readable element name.
    pub name: String,
    /// Architectural role.
    pub kind: ArchitectureElementKind,
    /// OMS compliance tier (`None` permitted only for `Isolator`).
    pub tier: Option<ComplianceTier>,
    /// Cyber Security Risk Category.
    pub csrc: Csrc,
    /// Cyber Security Architecture Standard tier.
    pub csas: Csas,
    /// Configured heartbeat status period in seconds (1..=600 when applicable).
    pub status_period_sec: Option<u16>,
}

/// Mission Package Worksheet capturing platform, subsystems, services, and isolators.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionPackageWorksheet {
    /// Mission package identifier.
    pub package_id: String,
    /// OMS specification version string (typically `"2.5"`).
    pub oms_version: String,
    /// Registered architecture elements.
    pub elements: Vec<PackageElement>,
    /// Optional visual-product origin declarations keyed by element identifier.
    #[serde(default)]
    pub visual_origins: BTreeMap<String, VisualProductOrigin>,
    /// Element identifiers attached to a `DeterministicCalBus`.
    #[serde(default)]
    pub cal_bus_elements: BTreeSet<String>,
    /// Isolator identifiers registered specifically as [`DisplayOnlyVisualIsolator`] barriers.
    #[serde(default)]
    pub display_only_isolators: BTreeSet<String>,
}

impl MissionPackageWorksheet {
    /// Creates a new worksheet targeting OMS `oms_version` (e.g. `"2.5"`).
    #[must_use]
    pub fn new(package_id: impl Into<String>, oms_version: impl Into<String>) -> Self {
        Self {
            package_id: package_id.into(),
            oms_version: oms_version.into(),
            elements: Vec::new(),
            visual_origins: BTreeMap::new(),
            cal_bus_elements: BTreeSet::new(),
            display_only_isolators: BTreeSet::new(),
        }
    }

    /// Registers a [`DisplayOnlyVisualIsolator`] as an untiered `Isolator` row excluded from
    /// compliance-tier rollup per OMS §7.5.
    pub fn register_display_only_visual_isolator(&mut self, isolator: DisplayOnlyVisualIsolator) {
        self.display_only_isolators.insert(isolator.id.clone());
        self.elements.push(PackageElement {
            id: isolator.id,
            name: isolator.name,
            kind: ArchitectureElementKind::Isolator,
            tier: None,
            csrc: isolator.csrc,
            csas: isolator.csas,
            status_period_sec: None,
        });
    }

    /// Returns `true` when `element_id` is registered as a [`DisplayOnlyVisualIsolator`].
    #[must_use]
    pub fn is_display_only_visual_isolator(&self, element_id: &str) -> bool {
        self.display_only_isolators.contains(element_id)
            && self
                .elements
                .iter()
                .any(|e| e.id == element_id && e.kind == ArchitectureElementKind::Isolator)
    }

    /// Declares whether `element_id` consumes a visual product origin and/or attaches to
    /// `DeterministicCalBus`.
    pub fn declare_element_visual_origin(
        &mut self,
        element_id: impl Into<String>,
        origin: VisualProductOrigin,
        on_deterministic_cal_bus: bool,
    ) {
        let id = element_id.into();
        self.visual_origins.insert(id.clone(), origin);
        if on_deterministic_cal_bus {
            self.cal_bus_elements.insert(id);
        } else {
            self.cal_bus_elements.remove(&id);
        }
    }

    /// Returns `Service`/`Subsystem` element IDs attached to `DeterministicCalBus` that declare
    /// [`VisualProductOrigin::RestrictedDisplayOnly`].
    #[must_use]
    pub fn cal_bus_restricted_visual_violations(&self) -> Vec<String> {
        let mut violations = Vec::new();
        for elem in &self.elements {
            if !matches!(
                elem.kind,
                ArchitectureElementKind::Service | ArchitectureElementKind::Subsystem
            ) {
                continue;
            }
            let on_cal = self.cal_bus_elements.contains(&elem.id);
            let restricted = self.visual_origins.get(&elem.id).copied()
                == Some(VisualProductOrigin::RestrictedDisplayOnly);
            if on_cal && restricted {
                violations.push(elem.id.clone());
            }
        }
        violations
    }

    /// Computes effective mission package compliance tier per OMS §7.5
    /// (`RQMT STD-009208`, `STD-009210`, `STD-009212`): the lowest tier among
    /// Platform, Subsystem, and Service elements, ignoring Isolators.
    ///
    /// Returns `None` if no tiered element exists or any non-isolator omits a tier.
    #[must_use]
    pub fn effective_tier(&self) -> Option<ComplianceTier> {
        let mut min_tier: Option<ComplianceTier> = None;
        for elem in &self.elements {
            if elem.kind == ArchitectureElementKind::Isolator {
                continue;
            }
            let tier = elem.tier?;
            min_tier = Some(match min_tier {
                Some(cur) => cur.min(tier),
                None => tier,
            });
        }
        min_tier
    }

    /// Returns the highest Cyber Security Risk Category declared across all elements.
    #[must_use]
    pub fn highest_csrc(&self) -> Option<Csrc> {
        self.elements.iter().map(|e| e.csrc).max()
    }

    /// Returns element identifiers whose declared `status_period_sec` violates `1..=600`.
    #[must_use]
    pub fn invalid_status_periods(&self) -> Vec<String> {
        let mut bad = Vec::new();
        for elem in &self.elements {
            if let Some(sec) = elem.status_period_sec
                && StatusPeriodSec::new(sec).is_err()
            {
                bad.push(elem.id.clone());
            }
        }
        bad
    }
}
