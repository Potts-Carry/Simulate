use super::{EditedPoint, RouteEdit, edit_focus};

/// Points on one parallel, each named by its place along it.
fn route(places: &[i32]) -> Vec<EditedPoint> {
    places
        .iter()
        .map(|&place| EditedPoint {
            latitude_deg: 40.0,
            longitude_deg: f64::from(place),
            procedure_role_tag: String::new(),
            is_missed_approach: false,
        })
        .collect()
}

fn places(points: &[EditedPoint]) -> Vec<i32> {
    #[allow(clippy::cast_possible_truncation)]
    points
        .iter()
        .map(|point| point.longitude_deg as i32)
        .collect()
}

fn focus(before: &[i32], after: &[i32]) -> Vec<i32> {
    places(&edit_focus(&RouteEdit {
        before: route(before),
        after: route(after),
        is_before_shown: false,
    }))
}

#[test]
fn an_edit_inside_the_route_is_about_the_points_around_it() {
    let before = [1, 2, 3, 4, 5, 6];
    assert_eq!(focus(&before, &[1, 2, 3, 9, 4, 5, 6]), [3, 9, 4], "insert");
    assert_eq!(focus(&before, &[1, 2, 9, 4, 5, 6]), [2, 9, 4], "replace");
    assert_eq!(focus(&before, &[1, 2, 4, 5, 6]), [2, 4], "delete");
    assert_eq!(
        focus(&before, &[1, 2, 7, 8, 9, 5, 6]),
        [2, 7, 8, 9, 5],
        "airway"
    );
    assert_eq!(
        focus(&before, &[7, 8, 2, 3, 4, 5, 6]),
        [7, 8, 2],
        "departure"
    );
}

#[test]
fn taking_an_edit_back_shows_the_same_place() {
    let (short, long) = ([1, 2, 3, 4], [1, 2, 9, 3, 4]);
    assert_eq!(focus(&short, &long), [2, 9, 3]);
    assert_eq!(focus(&long, &short), [2, 3]);
}

#[test]
fn a_new_end_or_another_route_is_about_all_of_it() {
    assert_eq!(focus(&[], &[1]), [1], "a departure alone");
    assert_eq!(focus(&[1], &[1, 2]), [1, 2], "a destination");
    assert_eq!(focus(&[1, 2], &[1, 2, 3]), [1, 2, 3], "one more point");
    assert_eq!(
        focus(&[1, 2, 3], &[1, 2, 4]),
        [1, 2, 4],
        "another destination"
    );
    assert_eq!(focus(&[1, 2, 3], &[7, 8, 9]), [7, 8, 9], "another plan");
}

#[test]
fn an_edit_that_moves_no_point_shows_nothing() {
    assert!(focus(&[1, 2, 3], &[1, 2, 3]).is_empty(), "an altitude");
    assert!(focus(&[1, 2, 3], &[3, 2, 1]).is_empty(), "the way back");
    assert!(focus(&[1, 2, 3], &[]).is_empty(), "no route");
}

#[test]
fn a_point_flown_twice_is_not_counted_twice() {
    assert_eq!(focus(&[1, 2, 3], &[1, 2, 2, 3]), [2, 2, 3]);
    assert_eq!(focus(&[1, 2, 2, 3], &[1, 2, 3]), [2, 3]);
}

#[test]
fn an_approach_is_about_the_way_to_its_final_fix() {
    let mut after = route(&[1, 2, 20, 21, 22, 3, 30, 31]);
    after[2].procedure_role_tag = "IAF".into();
    after[4].procedure_role_tag = "FAF".into();
    for missed in &mut after[6..] {
        missed.is_missed_approach = true;
    }
    let edit = RouteEdit {
        before: route(&[1, 2, 3]),
        after,
        is_before_shown: false,
    };
    assert_eq!(places(&edit_focus(&edit)), [2, 20, 21, 22]);
}

#[test]
fn a_clearance_is_shown_from_where_the_routes_part_to_where_they_meet() {
    let focus = |before: &[i32], after: &[i32]| {
        places(&edit_focus(&RouteEdit {
            before: route(before),
            after: route(after),
            is_before_shown: true,
        }))
    };
    assert_eq!(
        focus(&[1, 2, 3, 4, 5, 6], &[1, 2, 8, 9, 5, 6]),
        [2, 8, 9, 5, 2, 3, 4, 5]
    );
    assert_eq!(
        focus(&[1, 2, 3, 4], &[1, 2, 9]),
        [2, 9, 2, 3, 4],
        "another end"
    );
}
