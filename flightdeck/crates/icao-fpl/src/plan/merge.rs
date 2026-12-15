//! Field-by-field 3-way merge for external amendments across Items 7–19 (D-01, D-02, D-03).

use crate::icao::{Field18, SupplementaryInfo};
use crate::plan::IcaoFlightPlan;
use crate::vehicle::SurvivalAndAppearance;

/// Merges a user's local edits onto an externally amended remote snapshot (`D-01`, `D-02`, `D-03`).
///
/// Any field unchanged locally (`local.field == base.field`) retains `remote.field` so external
/// amendments are never overwritten. Any field modified locally (`local.field != base.field`)
/// applies on top of `remote`.
#[must_use]
pub fn merge_local_on_remote(
    base: &IcaoFlightPlan,
    local: &IcaoFlightPlan,
    remote: &IcaoFlightPlan,
) -> IcaoFlightPlan {
    let mut out = remote.clone();
    pick(&base.aircraft_id, &local.aircraft_id, &mut out.aircraft_id);
    // Flight rules are locked once filed (C-18); keep remote/base rules.
    pick(&base.flight_type, &local.flight_type, &mut out.flight_type);
    pick(
        &base.aircraft_count,
        &local.aircraft_count,
        &mut out.aircraft_count,
    );
    pick(
        &base.aircraft_type,
        &local.aircraft_type,
        &mut out.aircraft_type,
    );
    pick(
        &base.wake_turbulence,
        &local.wake_turbulence,
        &mut out.wake_turbulence,
    );
    pick(
        &base.equipment_10a,
        &local.equipment_10a,
        &mut out.equipment_10a,
    );
    pick(
        &base.surveillance_10b,
        &local.surveillance_10b,
        &mut out.surveillance_10b,
    );
    pick(&base.departure, &local.departure, &mut out.departure);
    pick(
        &base.departure_schedule,
        &local.departure_schedule,
        &mut out.departure_schedule,
    );
    pick(
        &base.cruising_speed,
        &local.cruising_speed,
        &mut out.cruising_speed,
    );
    pick(
        &base.cruising_level,
        &local.cruising_level,
        &mut out.cruising_level,
    );
    pick(&base.route_raw, &local.route_raw, &mut out.route_raw);
    pick(&base.destination, &local.destination, &mut out.destination);
    pick(&base.total_eet, &local.total_eet, &mut out.total_eet);
    pick(
        &base.eta_utc_unix,
        &local.eta_utc_unix,
        &mut out.eta_utc_unix,
    );
    pick(&base.alternate_1, &local.alternate_1, &mut out.alternate_1);
    pick(&base.alternate_2, &local.alternate_2, &mut out.alternate_2);
    out.field18 = merge_field18(&base.field18, &local.field18, &remote.field18);
    out.supplementary = merge_supplementary(
        &base.supplementary,
        &local.supplementary,
        &remote.supplementary,
    );
    pick(&base.pilot_data, &local.pilot_data, &mut out.pilot_data);
    out
}

fn pick<T: PartialEq + Clone>(base: &T, local: &T, dst: &mut T) {
    if local != base {
        *dst = local.clone();
    }
}

fn merge_field18(base: &Field18, local: &Field18, remote: &Field18) -> Field18 {
    let mut out = remote.clone();
    pick(&base.sts, &local.sts, &mut out.sts);
    pick(&base.pbn, &local.pbn, &mut out.pbn);
    pick(&base.nav, &local.nav, &mut out.nav);
    pick(&base.com, &local.com, &mut out.com);
    pick(&base.dat, &local.dat, &mut out.dat);
    pick(&base.sur, &local.sur, &mut out.sur);
    pick(&base.dep, &local.dep, &mut out.dep);
    pick(&base.dest, &local.dest, &mut out.dest);
    pick(&base.dof, &local.dof, &mut out.dof);
    pick(&base.reg, &local.reg, &mut out.reg);
    pick(&base.eet, &local.eet, &mut out.eet);
    pick(&base.sel, &local.sel, &mut out.sel);
    pick(&base.typ, &local.typ, &mut out.typ);
    pick(&base.code, &local.code, &mut out.code);
    pick(&base.dle, &local.dle, &mut out.dle);
    pick(&base.opr, &local.opr, &mut out.opr);
    pick(&base.orgn, &local.orgn, &mut out.orgn);
    pick(&base.per, &local.per, &mut out.per);
    pick(&base.altn, &local.altn, &mut out.altn);
    pick(&base.ralt, &local.ralt, &mut out.ralt);
    pick(&base.talt, &local.talt, &mut out.talt);
    pick(&base.rif, &local.rif, &mut out.rif);
    pick(&base.rmk, &local.rmk, &mut out.rmk);
    out
}

fn merge_supplementary(
    base: &SupplementaryInfo,
    local: &SupplementaryInfo,
    remote: &SupplementaryInfo,
) -> SupplementaryInfo {
    let mut out = remote.clone();
    pick(
        &base.fuel_endurance,
        &local.fuel_endurance,
        &mut out.fuel_endurance,
    );
    pick(
        &base.persons_on_board,
        &local.persons_on_board,
        &mut out.persons_on_board,
    );
    pick(
        &base.color_and_markings,
        &local.color_and_markings,
        &mut out.color_and_markings,
    );
    pick(
        &base.supplemental_remarks,
        &local.supplemental_remarks,
        &mut out.supplemental_remarks,
    );
    pick(
        &base.pilot_in_command,
        &local.pilot_in_command,
        &mut out.pilot_in_command,
    );
    out.sar = merge_sar(&base.sar, &local.sar, &remote.sar);
    out
}

fn merge_sar(
    base: &SurvivalAndAppearance,
    local: &SurvivalAndAppearance,
    remote: &SurvivalAndAppearance,
) -> SurvivalAndAppearance {
    let mut out = remote.clone();
    pick(
        &base.color_and_markings,
        &local.color_and_markings,
        &mut out.color_and_markings,
    );
    pick(
        &base.emergency_radios,
        &local.emergency_radios,
        &mut out.emergency_radios,
    );
    pick(
        &base.survival_equipment,
        &local.survival_equipment,
        &mut out.survival_equipment,
    );
    pick(&base.jackets, &local.jackets, &mut out.jackets);
    pick(&base.dinghies, &local.dinghies, &mut out.dinghies);
    out
}
