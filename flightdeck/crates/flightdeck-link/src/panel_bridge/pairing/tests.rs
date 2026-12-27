//! Codes that are right, wrong, too many and missing.

use std::net::{IpAddr, Ipv4Addr};

use super::{PAUSE_MS, Pairing, PairingAnswer, PairingCode, WRONG_CODES_TAKEN};

const TABLET: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
const OTHER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 8));

fn pairing() -> Pairing {
    Pairing::new(Some(PairingCode::from_random(7_000_042)))
}

#[test]
fn a_code_has_six_figures_and_is_not_written_to_a_log() {
    let code = PairingCode::from_random(7_000_042);
    assert_eq!(code.figures(), "000042");
    assert_eq!(format!("{code:?}"), "PairingCode(..)");
}

#[test]
fn only_the_device_that_gives_the_code_is_paired() {
    let mut pairing = pairing();
    assert_eq!(pairing.offer(0, TABLET, "42"), PairingAnswer::Wrong);
    assert!(!pairing.is_paired(TABLET));
    assert_eq!(pairing.offer(0, TABLET, " 000042 "), PairingAnswer::Paired);
    assert!(pairing.is_paired(TABLET));
    assert!(!pairing.is_paired(OTHER));
}

#[test]
fn after_too_many_wrong_codes_the_right_one_waits_too() {
    let mut pairing = pairing();
    for _ in 0..WRONG_CODES_TAKEN {
        assert_eq!(pairing.offer(1_000, OTHER, "999999"), PairingAnswer::Wrong);
    }
    let again = 1_000 + PAUSE_MS;
    assert_eq!(
        pairing.offer(again - 1, TABLET, "000042"),
        PairingAnswer::Paused
    );
    assert_eq!(
        pairing.offer(again, TABLET, "000042"),
        PairingAnswer::Paired
    );
}

#[test]
fn without_a_code_nothing_is_paired() {
    let mut pairing = Pairing::new(None);
    assert_eq!(pairing.offer(0, TABLET, "000000"), PairingAnswer::Closed);
    assert!(!pairing.is_paired(TABLET));
}
