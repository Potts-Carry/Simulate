//! Differences between two versions of a flight plan, in words a pilot reads.

#[cfg(test)]
mod tests;

use crate::icao::{AerodromeLocation, DurationHm};
use crate::lifecycle::FiledPlanMeta;
use crate::plan::IcaoFlightPlan;
use crate::plan::time_util::unix_to_civil;
use crate::vehicle::SurvivalAndAppearance;

/// Lines such as `"Level: A070 → F180"` for everything that decides where and how high the flight
/// goes, and for Item 18.
pub(super) fn route_changes(before: &IcaoFlightPlan, after: &IcaoFlightPlan) -> Vec<String> {
    let mut lines = Lines::default();
    lines.compare("Route", before.route_raw.trim(), after.route_raw.trim());
    lines.compare(
        "Departure",
        place(&before.departure),
        place(&after.departure),
    );
    lines.compare(
        "Destination",
        place(&before.destination),
        place(&after.destination),
    );
    lines.compare(
        "Level",
        &before.cruising_level.to_icao(),
        &after.cruising_level.to_icao(),
    );
    lines.compare(
        "Speed",
        &before.cruising_speed.to_icao(),
        &after.cruising_speed.to_icao(),
    );
    lines.compare(
        "Time en route",
        &duration(before.total_eet),
        &duration(after.total_eet),
    );
    lines.compare(
        "Alternate 1",
        place(&before.alternate_1),
        place(&after.alternate_1),
    );
    lines.compare(
        "Alternate 2",
        place(&before.alternate_2),
        place(&after.alternate_2),
    );
    lines.compare(
        "Other information",
        &before.field18.format_canonical(),
        &after.field18.format_canonical(),
    );
    lines.0
}

/// Everything in `plan` that Flight Service does not have yet. Values are compared as they are
/// transmitted: a filed plan read back from Flight Service has lost what a transmission leaves out,
/// such as equipment marked inoperative.
pub(super) fn unsent_changes(meta: &FiledPlanMeta, plan: &IcaoFlightPlan) -> Vec<String> {
    let filed = &*meta.last_synced_snapshot;
    let mut lines = Lines(route_changes(filed, plan));
    lines.compare_departure_time(meta, plan);
    lines.compare_aircraft(filed, plan);
    lines.compare_item_19(filed, plan);
    lines.0
}

#[derive(Default)]
struct Lines(Vec<String>);

impl Lines {
    fn compare(&mut self, label: &str, before: &str, after: &str) {
        if before != after {
            self.0
                .push(format!("{label}: {} → {}", or_dash(before), or_dash(after)));
        }
    }

    /// Activation writes the actual time into the plan, which Flight Service was told then.
    fn compare_departure_time(&mut self, meta: &FiledPlanMeta, plan: &IcaoFlightPlan) {
        let after = plan.departure_schedule.departure_utc_unix;
        if after.is_some() && after == meta.actual_departure_utc {
            return;
        }
        let before = meta
            .last_synced_snapshot
            .departure_schedule
            .departure_utc_unix;
        self.compare("Departure time", &zulu(before), &zulu(after));
    }

    fn compare_aircraft(&mut self, filed: &IcaoFlightPlan, plan: &IcaoFlightPlan) {
        self.compare(
            "Aircraft identification",
            &filed.aircraft_id.item7_code(),
            &plan.aircraft_id.item7_code(),
        );
        self.compare(
            "Type of flight",
            filed.flight_type.map_or("", |t| t.as_str()),
            plan.flight_type.map_or("", |t| t.as_str()),
        );
        self.compare("Aircraft type", &item_9(filed), &item_9(plan));
        self.compare(
            "Equipment",
            &filed.equipment_10a.encode(&filed.field18),
            &plan.equipment_10a.encode(&plan.field18),
        );
        self.compare(
            "Surveillance",
            &filed.encoded_field_10b(),
            &plan.encoded_field_10b(),
        );
    }

    fn compare_item_19(&mut self, filed: &IcaoFlightPlan, plan: &IcaoFlightPlan) {
        let (before, after) = (&filed.supplementary, &plan.supplementary);
        self.compare(
            "Fuel endurance",
            &duration(before.fuel_endurance),
            &duration(after.fuel_endurance),
        );
        self.compare(
            "Persons on board",
            before.persons_on_board.trim(),
            after.persons_on_board.trim(),
        );
        self.compare(
            "Aircraft colors",
            before.effective_color(),
            after.effective_color(),
        );
        self.compare(
            "Remarks for Flight Service",
            before.supplemental_remarks.as_deref().unwrap_or("").trim(),
            after.supplemental_remarks.as_deref().unwrap_or("").trim(),
        );
        self.compare(
            "Survival equipment",
            &survival(&before.sar),
            &survival(&after.sar),
        );
        self.compare(
            "Pilot",
            &filed.pilot_data.format_pilot_data(),
            &plan.pilot_data.format_pilot_data(),
        );
    }
}

fn or_dash(text: &str) -> &str {
    if text.is_empty() { "—" } else { text }
}

fn place(location: &Option<AerodromeLocation>) -> &str {
    location.as_ref().map_or("", AerodromeLocation::as_str)
}

fn duration(value: Option<DurationHm>) -> String {
    value.map_or_else(String::new, DurationHm::to_hhmm)
}

/// Whole minutes, because Flight Service does not keep seconds.
fn zulu(unix: Option<i64>) -> String {
    unix.map_or_else(String::new, |unix| {
        let time = unix_to_civil(unix, 0);
        format!(
            "{:02}/{:02} {:02}{:02}Z",
            time.month, time.day, time.hour, time.minute
        )
    })
}

fn item_9(plan: &IcaoFlightPlan) -> String {
    let count = match plan.aircraft_count {
        1 => String::new(),
        several => several.to_string(),
    };
    format!(
        "{count}{}/{}",
        plan.aircraft_type.item9_code(),
        plan.wake_turbulence.as_str()
    )
}

fn survival(sar: &SurvivalAndAppearance) -> String {
    let dinghies = sar.dinghies.as_ref().map_or_else(String::new, |d| {
        let cover = if d.covered { " covered" } else { "" };
        format!("D/{} {}{cover} {}", d.count, d.capacity, d.color.trim())
    });
    [
        ("R/", sar.emergency_radios.icao_letters()),
        ("S/", sar.survival_equipment.icao_letters()),
        ("J/", sar.jackets.icao_letters()),
        ("", dinghies),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(indicator, value)| format!("{indicator}{}", value.trim_end()))
    .collect::<Vec<_>>()
    .join(" ")
}
