use super::{EngineGauges, FIGHTER, GaugeIndications, dials, slot, wrapped_deg};

#[test]
fn winding_clock_and_synchronizer_follow_independent_inputs() {
    let panel = dials(FIGHTER);
    let clock = &slot(&panel, "clock").dial;
    let sync = &slot(&panel, "synchroscope").dial;
    let sample = GaugeIndications {
        clock_time_of_day_s: Some(14. * 3600. + 600. + 30.),
        engines: [354., 12.]
            .map(|shaft_angle_deg| EngineGauges {
                shaft_angle_deg: Some(shaft_angle_deg),
                ..EngineGauges::default()
            })
            .into(),
        ..GaugeIndications::default()
    };
    let state = sample.resolve();
    let (_, t) = clock.read_and_pose(&state.data, &state.beside(), |_| None);
    for (j, angle) in [65.25, 63., 180.].into_iter().enumerate() {
        assert!(t.pointers[j].live);
        assert!((wrapped_deg(t.pointers[j].angle_rad) - angle).abs() < 0.01);
        assert!(clock.raised_blade(j).is_some() && clock.counterweight(j).is_some());
        assert!(!clock.has_opposed_blades(j));
    }
    assert!(sync.has_opposed_blades(0));
    let (_, indication) = sync.read_and_pose(&state.data, &state.beside(), |_| None);
    assert!(indication.pointers[0].live);
    assert!((wrapped_deg(indication.pointers[0].angle_rad) - 342.).abs() < 0.01);
    let empty = GaugeIndications::default().resolve();
    let (_, stopped) = clock.read_and_pose(&empty.data, &empty.beside(), |_| None);
    assert!(stopped.pointers.iter().take(3).all(|p| !p.live));
}

#[test]
fn each_of_the_quarter_strokes_clears_the_printed_numeral() {
    use indicate_instrument_analog::Shape;
    let panel = dials(FIGHTER);
    let clock = slot(&panel, "clock").dial.builtin_spec().unwrap();
    let ring = clock.rings.first().unwrap();
    let outside = ring.numeral_radius * ring.radius + 0.5 * ring.numeral_size;
    let mut dots = 0_usize;
    let mut strokes = 0_usize;
    for m in clock.marks {
        match m.shape {
            Shape::Disc {
                center: [x, y],
                radius,
            } => {
                assert!((0.866..0.871).contains(&x.hypot(y)) && radius > 0.035);
                dots = dots.wrapping_add(1);
            }
            Shape::Line {
                from: [x, y],
                width,
                ..
            } => {
                assert!(x.hypot(y) - width * 0.5 > outside + 0.01);
                strokes = strokes.wrapping_add(1);
            }
            _ => {}
        }
    }
    assert_eq!((dots, strokes), (8, 4));
}

#[test]
fn stacked_and_opposed_hands_require_the_matching_instrument() {
    for name in ["Paddle", "Hour", "Minute", "Sweep", "Manifold"] {
        let profile = serde_json::json!({
            "profiles": [{"slots": ["engine_manifold_left"], "blades": [name]}]
        });
        let decoded = serde_json::from_value::<super::super::PanelArtwork>(profile);
        assert_eq!(decoded.is_ok(), name == "Manifold", "{name}");
    }
}
