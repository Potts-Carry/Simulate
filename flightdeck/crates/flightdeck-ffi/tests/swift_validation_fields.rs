//! Every `ValidationField` must have the same name in Rust and in Swift: one that Swift does not
//! know makes the whole flight-plan form undecodable.

use std::collections::BTreeSet;

use icao_fpl::ValidationField;

const FILING_MODELS: &str =
    include_str!("../../../swift/FlightDeckKit/Sources/FlightDeckKit/FilingModels.swift");

/// Serde lists every accepted name when it refuses an unknown one.
fn rust_names() -> BTreeSet<String> {
    let refusal = serde_json::from_str::<ValidationField>("\"\"")
        .expect_err("an empty name is no field")
        .to_string();
    let (_, accepted) = refusal
        .split_once("expected one of ")
        .expect("serde lists the accepted names");
    accepted
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn swift_names() -> BTreeSet<String> {
    let (_, tail) = FILING_MODELS
        .split_once("public enum ValidationField: String")
        .expect("FilingModels.swift declares ValidationField");
    let (body, _) = tail.split_once("\n}").expect("the enum ends");
    body.lines()
        .filter_map(|line| line.trim().strip_prefix("case "))
        .map(|case| match case.split_once(" = ") {
            Some((_, raw)) => raw.trim_matches('"').to_owned(),
            None => case.to_owned(),
        })
        .collect()
}

#[test]
fn swift_knows_every_validation_field_by_its_rust_name() {
    let rust = rust_names();
    assert!(rust.contains("route") && rust.contains("field18_pbn"));
    assert_eq!(swift_names(), rust);
}
