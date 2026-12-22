use super::{
    GOOGLE_3DTILES_KEY_ALIAS_ENV, GOOGLE_3DTILES_KEY_ENV, LaunchDemo, LaunchOptions,
    google_3dtiles_key_from_lookup, google_3dtiles_key_raw_from_lookup, parse_launch_options,
};
use sim_navigate::SkyTimeMode;
use sim_scenario::ScenarioProfile;

#[test]
fn google_3dtiles_key_lookup_supports_alias_and_precedence() {
    let primary_wins = google_3dtiles_key_raw_from_lookup(|name| match name {
        GOOGLE_3DTILES_KEY_ENV => Some("  primary-test-token  ".to_owned()),
        GOOGLE_3DTILES_KEY_ALIAS_ENV => Some("alias-test-token".to_owned()),
        _ => None,
    });
    assert_eq!(primary_wins.as_deref(), Some("primary-test-token"));

    let fallback = google_3dtiles_key_raw_from_lookup(|name| match name {
        GOOGLE_3DTILES_KEY_ENV => Some("   ".to_owned()),
        GOOGLE_3DTILES_KEY_ALIAS_ENV => Some("  alias-test-token\n".to_owned()),
        _ => None,
    });
    assert_eq!(fallback.as_deref(), Some("alias-test-token"));

    assert!(
        google_3dtiles_key_from_lookup(|name| {
            (name == GOOGLE_3DTILES_KEY_ALIAS_ENV).then(|| "alias-test-token".to_owned())
        })
        .is_some()
    );
    assert!(google_3dtiles_key_from_lookup(|_| Some(String::new())).is_none());
}

#[test]
fn google_3dtiles_key_from_env_smoke_check() {
    // Only checks presence/non-emptiness; never prints or logs secret material.
    let key = super::google_3dtiles_key_from_env();
    if let Some(secret) = key {
        assert!(!secret.is_empty());
    }
}

#[test]
fn parses_ny_demo_and_sky_flags() {
    let vz = parse_launch_options(["--demo".to_owned(), "ny-vz".to_owned()]);
    assert_eq!(
        vz,
        LaunchOptions {
            demo: Some(LaunchDemo::NyVzBridge),
            scenario: None,
            sky: None,
            remote_control: None,
            pilotage_bridge: None,
        }
    );
    let liberty = parse_launch_options([
        "--demo=ny-liberty".to_owned(),
        "--sky".to_owned(),
        "dusk".to_owned(),
    ]);
    assert_eq!(
        liberty,
        LaunchOptions {
            demo: Some(LaunchDemo::NyLiberty),
            scenario: None,
            sky: Some(SkyTimeMode::Dusk),
            remote_control: None,
            pilotage_bridge: None,
        }
    );
    let sfra = parse_launch_options(["--scenario=ny-class-b".to_owned()]);
    assert_eq!(
        sfra,
        LaunchOptions {
            demo: None,
            scenario: Some(ScenarioProfile::NyClassBExclusion),
            sky: None,
            remote_control: None,
            pilotage_bridge: None,
        }
    );
    let sfra_space = parse_launch_options([
        "--scenario".to_owned(),
        "hudson-sfra".to_owned(),
        "--sky=noon".to_owned(),
    ]);
    assert_eq!(
        sfra_space,
        LaunchOptions {
            demo: None,
            scenario: Some(ScenarioProfile::NyClassBExclusion),
            sky: Some(SkyTimeMode::Noon),
            remote_control: None,
            pilotage_bridge: None,
        }
    );
}

#[test]
fn parses_remote_control_and_pilotage_bridge_flags() {
    let default_rc = parse_launch_options(["--remote-control".to_owned()]);
    assert_eq!(
        default_rc.remote_control,
        Some("127.0.0.1:45991".parse().unwrap())
    );
    assert_eq!(default_rc.pilotage_bridge, None);

    let custom = parse_launch_options([
        "--remote-control".to_owned(),
        "0.0.0.0:46000".to_owned(),
        "--pilotage-bridge=127.0.0.1:45990".to_owned(),
    ]);
    assert_eq!(
        custom.remote_control,
        Some("0.0.0.0:46000".parse().unwrap())
    );
    assert_eq!(
        custom.pilotage_bridge,
        Some("127.0.0.1:45990".parse().unwrap())
    );
}
