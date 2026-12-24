use super::*;
use crate::stage::{Land, after, beside, scene};

fn own() -> Geodetic {
    Geodetic::from_degrees(39.13, -75.47, 2_000.0)
}

/// Share of the broadcasts of 200 s that come in over `km`, both aircraft at `height_m`.
fn share(sent: Broadcast, km: f64, height_m: f64, land: &Land) -> f64 {
    let own = Geodetic { height_m, ..own() };
    let there = beside(&own, [0.0, km * 1_000.0], height_m);
    let mut set = BroadcastReceiver::default();
    let sent_in_all = (0..2_000_u64)
        .filter(|tenth| {
            set.hears(
                0xA1_B2_C3,
                sent,
                [&there, &own],
                after(tenth * 100),
                scene(land),
            )
            .unwrap()
        })
        .count();
    sent_in_all as f64 / (200.0 * sent.per_second())
}

#[test]
fn an_airliner_is_heard_farther_than_a_light_aircraft() {
    let land = Land(None);
    let share = |sent, km| share(sent, km, 6_000.0, &land);
    assert!(share(Broadcast::SquitterLarge, 40.0) > 0.9);
    assert!(share(Broadcast::SquitterLight, 20.0) > 0.9);
    // On the edge of its reach half of the squitters fade away.
    let (large, light) = (
        share(Broadcast::SquitterLarge, 98.0),
        share(Broadcast::SquitterLight, 52.0),
    );
    assert!((large - 0.5).abs() < 0.1, "{large:.2}");
    assert!((light - 0.5).abs() < 0.1, "{light:.2}");
    assert!(share(Broadcast::SquitterLarge, 250.0) < 0.1);
}

#[test]
fn a_drone_is_heard_for_a_few_kilometres() {
    let share = |km| share(Broadcast::DroneIdentification, km, 500.0, &Land(None));
    assert!(share(2.0) > 0.9, "{:.2}", share(2.0));
    assert!(share(15.0) < 0.1, "{:.2}", share(15.0));
}

#[test]
fn a_ridge_between_two_aircraft_silences_them() {
    let ridge = Land(Some((own(), [9_000.0, 11_000.0], 1_500.0)));
    let share = |height_m, land: &Land| share(Broadcast::SquitterLight, 20.0, height_m, land);
    assert!(share(400.0, &Land(None)) > 0.9);
    assert_eq!(share(400.0, &ridge), 0.0);
    assert!(share(4_000.0, &ridge) > 0.9);
}

#[test]
fn a_position_comes_in_once_however_often_the_set_is_asked() {
    let (own, land) = (own(), Land(None));
    let there = beside(&own, [3_000.0, 0.0], 2_000.0);
    let heard = |every_ms: u64| {
        let mut set = BroadcastReceiver::default();
        (0..10_000 / every_ms)
            .filter(|n| {
                let at = after(n * every_ms);
                set.hears(
                    7,
                    Broadcast::SquitterLight,
                    [&there, &own],
                    at,
                    scene(&land),
                )
                .unwrap()
            })
            .count()
    };
    assert!((20..=21).contains(&heard(10)), "{}", heard(10));
    assert_eq!(heard(10), heard(100));
}
