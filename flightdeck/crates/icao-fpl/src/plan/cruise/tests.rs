use super::{PlannedCruise, WrittenCruise};
use crate::icao::{CruisingLevel, CruisingSpeed};

fn written(speed: &str, level: &str) -> WrittenCruise {
    WrittenCruise {
        cruising_speed: CruisingSpeed::parse(speed).unwrap(),
        cruising_level: CruisingLevel::parse(level).unwrap(),
    }
}

fn item_15(cruise: WrittenCruise) -> String {
    format!(
        "{}{}",
        cruise.cruising_speed.to_icao(),
        cruise.cruising_level.to_icao()
    )
}

#[test]
fn an_unchanged_cruise_keeps_the_form_it_was_written_in() {
    for speed in ["N0115", "K0830", "M082", "M001", "M500"] {
        for level in [
            "A055", "A190", "F085", "F330", "M0840", "S1130", "VFR", "VFR/055",
        ] {
            let cruise = written(speed, level);
            for is_altitude_chosen in [false, true] {
                let again = cruise.replanned(cruise.planned(), is_altitude_chosen);
                assert_eq!(item_15(again), format!("{speed}{level}"));
            }
        }
    }
}

#[test]
fn a_new_cruise_is_written_in_knots_and_feet() {
    for (altitude_ft, level) in [(9_000, "A090"), (17_900, "A179"), (18_000, "F180")] {
        for old in ["A055", "F085", "S1130", "VFR/055"] {
            let planned = PlannedCruise {
                knots: 141.6,
                altitude_ft: Some(altitude_ft),
            };
            let cruise = written("M082", old).replanned(planned, false);
            assert_eq!(item_15(cruise), format!("N0142{level}"), "{old}");
        }
    }
}

#[test]
fn speed_and_level_change_one_at_a_time() {
    let cruise = written("M082", "S1130");
    let planned = cruise.planned();
    let faster = PlannedCruise {
        knots: 450.0,
        ..planned
    };
    let higher = PlannedCruise {
        altitude_ft: Some(39_000),
        ..planned
    };
    assert_eq!(item_15(cruise.replanned(faster, false)), "N0450S1130");
    assert_eq!(item_15(cruise.replanned(higher, false)), "M082F390");
}

#[test]
fn only_a_chosen_altitude_replaces_a_level_of_vfr() {
    let cruise = written("N0115", "VFR");
    assert_eq!(cruise.planned().altitude_ft, None);
    let planned = PlannedCruise {
        knots: 115.0,
        altitude_ft: Some(5_500),
    };
    assert_eq!(item_15(cruise.replanned(planned, false)), "N0115VFR");
    assert_eq!(item_15(cruise.replanned(planned, true)), "N0115A055");
}
