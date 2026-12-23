//! Four Allison `T56-A-14` overwing nacelles, chin oil coolers, Inconel exhaust tailpipes,
//! Hamilton Standard `54H60-77` 4-blade propellers, and `PropDisc1..4`.

pub(crate) mod nacelles;
mod propellers;
mod service;

use crate::mesh::{Wp3dMaterial, Wp3dMeshPrim, mat};

/// Polished chrome oleo piston and stainless actuator rod finish.
pub(crate) const CHROME_OLEO: Wp3dMaterial = mat([0.82, 0.84, 0.86], 0.96, 0.08);
/// Forged dark gunmetal for hinge clevises, brackets, locks, and louvers.
pub(crate) const GUNMETAL: Wp3dMaterial = mat([0.16, 0.17, 0.18], 0.78, 0.38);
/// Classic zinc-chromate interior primer for wheel wells and door liners.
pub(crate) const WHEEL_WELL_ZINC: Wp3dMaterial = mat([0.28, 0.34, 0.14], 0.08, 0.62);
/// Matte carbon-black interior duct / exhaust bore shadow surface.
pub(crate) const DARK_BORE: Wp3dMaterial = mat([0.008, 0.009, 0.010], 0.05, 0.92);
/// Heat-tinted titanium/stainless shroud surrounding overwing T56 exhausts.
pub(crate) const TITANIUM_SHROUD: Wp3dMaterial = mat([0.36, 0.34, 0.32], 0.85, 0.34);

/// Builds all four turboprop nacelles, service hardware, propellers, spinners, and discs.
pub(crate) fn powerplant_prims() -> Vec<Wp3dMeshPrim> {
    let mut prims = Vec::with_capacity(96);
    nacelles::build_nacelles(&mut prims);
    service::build_nacelle_service(&mut prims);
    propellers::build_propellers(&mut prims);
    prims
}
