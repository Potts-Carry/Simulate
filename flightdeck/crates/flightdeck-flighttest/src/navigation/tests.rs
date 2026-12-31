use super::*;
#[test]
fn stale_or_interrupted_obs_cannot_prove_a_passage() {
    for (first, gap) in [(0, 3000), (15000, 16000)] {
        let mut nav = Navigation::default();
        let mut b = Book::default();
        nav.wire(
            0,
            16,
            true,
            b"FPN/RP:ON:N00000W008.3184..FIX,N00000E000000",
            true,
            &mut b,
        );
        for (ms, lon) in [(first, -0.002), (gap, 0.002)] {
            nav.position(
                Fix {
                    ms,
                    lon,
                    ..Fix::default()
                },
                None,
                &mut b,
            );
        }
        nav.finish(&mut b);
        assert!(b.stat("obs-to-from").values.is_empty());
    }
}
#[test]
fn unexpected_placeholders_do_not_confirm_hold_fields() {
    let mut n = Navigation::default();
    let mut b = Book::default();
    n.variation(0, -12.);
    for (key, val) in [
        ("hold-left", 244.),
        ("hold-nm", 2.),
        ("hold-altitude", 2000.),
    ] {
        n.wire(
            1,
            2,
            true,
            b"FPN/RP:F:FIX,N00000E000000:H:FIX,123,AA2000,000,L,000,0244,20,1",
            false,
            &mut b,
        );
        n.compare_hold(2, key, val, &mut b);
    }
    assert!(b.stat("hold-fields").values.is_empty());
}
