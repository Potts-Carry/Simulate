use super::*;
use crate::stage::{Wind, at, plain, scene};

/// Localizers of the New York area on one channel, near enough.
fn crowd() -> Vec<Transmitter> {
    (0..12_u8)
        .map(|index| {
            let along = f64::from(index);
            Transmitter {
                site: Site::new(40.1 + 0.0913 * along, -74.9 + 0.1177 * along, 3.7 * along),
                khz: 111_750,
                ident: [b'I', b'A' + index, 0, 0],
                wave: Wave::Course,
                frequency_hz: 111.75e6,
                mast_m: 3.0,
            }
        })
        .collect()
}

/// Most losses worked out in one frame, and all of them, on `seconds` of flight at
/// `north_m_s` and `up_m_s`.
fn worked_out(north_m_s: f64, up_m_s: f64, seconds: u32) -> (usize, usize) {
    let (air, land) = (Wind(0.0, 0.0), plain(0.0));
    let crowd = crowd();
    let mut paths = Paths::default();
    let from = Site::new(40.5, -74.2, 0.0);
    let (mut most, mut all) = (0, 0);
    for frame in 0..60 * seconds {
        let t = f64::from(frame) / 60.0;
        let mut listener = at(&from, 0.0, [north_m_s * t, 0.0, 600.0 + up_m_s * t]);
        listener.at = sim_spacetime::SimInstant::from_ticks_u128(
            u128::from(frame) * u128::from(TICKS_PER_SECOND) / 60,
        );
        let before = paths.clone();
        for one in &crowd {
            paths.gain_db(one, &listener, scene(&air, &land)).unwrap();
        }
        let fresh = paths
            .kept
            .iter()
            .filter(|(key, (cell, _))| before.kept.get(key).is_none_or(|(kept, _)| kept != cell));
        let fresh = fresh.count();
        // The first frame has everything to work out.
        if frame > 0 {
            most = most.max(fresh);
            all += fresh;
        }
    }
    (most, all)
}

#[test]
fn stations_on_one_channel_take_turns() {
    for (north_m_s, up_m_s) in [(0.0, 0.0), (60.0, 0.0), (60.0, 5.0)] {
        let (most, all) = worked_out(north_m_s, up_m_s, 8);
        assert!(all >= 3 * 12, "{all} losses worked out");
        assert!(most <= 4, "{most} of 12 in one frame at {north_m_s} m/s");
    }
}

#[test]
fn a_loss_is_worked_out_inside_the_cell_that_it_serves() {
    let site = Site::new(40.69, -74.17, 5.5);
    for place in [
        [0.0, 0.0, 0.5],
        [12_345.0, -678.0, 910.0],
        [-40.0, 90.0, 33.0],
    ] {
        let listener = at(&site, 0.0, place);
        let to = middle(&site, cell(&site, &listener));
        let here = listener.position;
        assert!((to.lat_rad - here.lat_rad).abs() <= 0.5 * CELL_RAD + 1e-12);
        assert!((to.lon_rad - here.lon_rad).abs() <= 0.5 * CELL_RAD + 1e-12);
        assert!((0.0..=CELL_HEIGHT_M).contains(&(to.height_m - here.height_m)));
    }
}
