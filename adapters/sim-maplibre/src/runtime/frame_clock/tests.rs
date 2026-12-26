use std::time::Duration;

use web_time::Instant;

use super::FrameClock;

const STEP: Duration = Duration::from_millis(33);

#[test]
fn quick_frames_count_steps_and_a_rest_counts_in_full() {
    let start = Instant::now();
    let mut clock = FrameClock::default();
    assert_eq!(clock.at(start), Duration::ZERO, "nothing drawn yet");
    assert_eq!(clock.step(STEP, start), STEP);
    let soon = start + Duration::from_millis(1);
    assert_eq!(clock.step(STEP, soon), 2 * STEP);

    let later = soon + Duration::from_secs(30);
    let rested = 2 * STEP + Duration::from_secs(30);
    assert_eq!(clock.at(later), rested, "time goes on without a frame");
    assert_eq!(clock.step(STEP, later), rested);
    assert_eq!(clock.at(start), rested, "never backwards");
}
