use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

#[test]
fn no_more_have_a_turn_at_one_time_than_there_are_places() {
    let turns = Turns::new(2);
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..200 {
                    let _turn = turns.take_blocking();
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::yield_now();
                    now.fetch_sub(1, Ordering::SeqCst);
                }
            });
        }
    });
    assert!(most.load(Ordering::SeqCst) <= 2);
    assert_eq!(*turns.taken.lock().unwrap(), 0, "all are given back");
}

#[test]
fn a_test_that_fails_gives_its_turn_back() {
    let turns = Turns::new(1);
    let failed = std::thread::scope(|scope| {
        let test = scope.spawn(|| {
            let _turn = turns.take_blocking();
            panic!("a failed test");
        });
        test.join().is_err()
    });
    assert!(failed);
    drop(turns.take_blocking());
}
