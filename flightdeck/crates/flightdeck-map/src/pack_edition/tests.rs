use super::*;

fn installed(sha256: &str, correction: u32) -> InstalledPack {
    InstalledPack {
        sha256: vec![sha256.to_owned()],
        correction,
        complete: true,
        path: format!("/{sha256}"),
        ..InstalledPack::default()
    }
}

fn listed(sha256: &str, correction: u32, live: bool) -> ListedPack {
    ListedPack {
        sha256: sha256.to_owned(),
        correction,
        live,
    }
}

fn fetched(installed: &[InstalledPack], listed: &[ListedPack]) -> (Option<usize>, bool) {
    let choice = choose_pack(installed, listed);
    (choice.fetch, choice.conflict)
}

#[test]
fn a_cycle_that_is_not_here_is_fetched_with_its_highest_correction() {
    let lists = [
        listed("a", 0, true),
        listed("c", 2, false),
        listed("b", 1, true),
    ];
    assert_eq!(fetched(&[], &lists), (Some(1), false));
    assert_eq!(fetched(&[], &[]), (None, false));
    let tiles = InstalledPack {
        complete: false,
        ..installed("c", 2)
    };
    assert_eq!(fetched(&[tiles], &lists), (Some(1), false), "tiles only");
}

#[test]
fn a_higher_correction_replaces_what_is_here_wherever_it_is_listed() {
    let lists = [listed("a", 0, true), listed("b", 1, false)];
    assert_eq!(fetched(&[installed("a", 0)], &lists), (Some(1), false));
    let seed = InstalledPack {
        bundled: true,
        ..installed("a", 0)
    };
    assert_eq!(fetched(&[seed], &lists), (Some(1), false));
}

#[test]
fn a_correction_is_never_taken_back() {
    for live in [true, false] {
        let old = [listed("a", 0, live)];
        assert_eq!(fetched(&[installed("b", 1)], &old), (None, false));
    }
    let both = [installed("a", 0), installed("b", 1)];
    assert_eq!(fetched(&both, &[listed("a", 0, true)]), (None, false));
}

#[test]
fn what_is_here_is_not_fetched_again() {
    let lists = [listed("AB", 1, true), listed("a", 0, false)];
    assert_eq!(fetched(&[installed("ab", 1)], &lists), (None, false));
    let rebuilt = InstalledPack {
        sha256: vec!["own".to_owned(), "ab".to_owned()],
        ..installed("own", 1)
    };
    assert_eq!(fetched(&[rebuilt], &lists), (None, false));
}

#[test]
fn data_posted_again_is_fetched_from_a_live_list_only() {
    let here = [installed("a", 0)];
    let posted_again = [listed("a", 0, false), listed("b", 0, true)];
    assert_eq!(fetched(&here, &posted_again), (Some(1), false));
    assert_eq!(
        fetched(&[installed("b", 0)], &posted_again),
        (None, false),
        "a copy beside the live list is no conflict"
    );
    assert_eq!(fetched(&here, &[listed("b", 0, false)]), (None, true));
}

#[test]
fn the_first_of_two_live_entries_counts_and_the_conflict_is_told() {
    let lists = [listed("a", 0, true), listed("b", 0, true)];
    assert_eq!(fetched(&[], &lists), (Some(0), true));
    assert_eq!(fetched(&[installed("b", 0)], &lists), (Some(0), true));
    assert_eq!(fetched(&[installed("a", 0)], &lists), (None, true));
    assert_eq!(fetched(&[installed("c", 1)], &lists), (None, false));
    let same = [listed("a", 0, true), listed("A", 0, true)];
    assert_eq!(fetched(&[], &same), (Some(0), false));
}

#[test]
fn old_lists_cannot_replace_each_others_pack_for_ever() {
    let lists = [[listed("a", 0, false)], [listed("b", 0, false)]];
    let mut here = Vec::new();
    let mut fetches = 0;
    for list in lists.iter().cycle().take(6) {
        if let Some(place) = choose_pack(&here, list).fetch {
            here = vec![installed(&list[place].sha256, list[place].correction)];
            fetches += 1;
        }
    }
    assert_eq!(fetches, 1);
}

#[test]
fn a_pack_of_unknown_digest_is_replaced_from_a_live_list_only() {
    let unknown = [InstalledPack {
        sha256: Vec::new(),
        ..installed("", 0)
    }];
    assert_eq!(fetched(&unknown, &[listed("a", 0, true)]), (Some(0), false));
    assert_eq!(fetched(&unknown, &[listed("a", 0, false)]), (None, false));
}

#[test]
fn the_installed_pack_with_the_highest_correction_is_used() {
    let used = |packs: &[InstalledPack]| choose_pack(packs, &[]).installed;
    assert_eq!(used(&[]), None);
    let corrected_seed = InstalledPack {
        bundled: true,
        ..installed("b", 1)
    };
    assert_eq!(used(&[installed("a", 0), corrected_seed.clone()]), Some(1));
    let with_radio = InstalledPack {
        communications: true,
        ..installed("c", 0)
    };
    assert_eq!(used(&[with_radio.clone(), corrected_seed]), Some(1));

    // Between equal numbers: the whole archive, then frequencies, then the download.
    let tiles = InstalledPack {
        complete: false,
        ..installed("z", 3)
    };
    assert_eq!(used(&[tiles, installed("a", 0)]), Some(1));
    let radio_seed = InstalledPack {
        bundled: true,
        ..with_radio
    };
    assert_eq!(used(&[installed("a", 0), radio_seed]), Some(1));
    let seed = InstalledPack {
        bundled: true,
        ..installed("a", 0)
    };
    assert_eq!(used(&[seed, installed("b", 0)]), Some(1));
    assert_eq!(used(&[installed("b", 0), installed("a", 0)]), Some(1));
}
