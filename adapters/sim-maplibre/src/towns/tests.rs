use super::*;

const SIDE_M: f64 = 1_600.0;

fn block(west: f64, north: f64, width: f64, depth: f64, height_m: f32) -> Outline {
    let [w, n, e, s] = [west, north, west + width, north + depth].map(|v| v / SIDE_M);
    Outline {
        exterior: vec![[w, n], [e, n], [e, s], [w, s]],
        holes: Vec::new(),
        height_m,
        floor_m: 0.0,
        colour: None,
    }
}

fn top(town: &Town) -> f32 {
    town.corners.iter().fold(0.0, |top, c| match c.level {
        Level::Above(h) => top.max(h),
        Level::Foot => top,
    })
}

#[test]
fn a_small_house_has_a_ridge_and_a_large_one_a_flat_roof() -> Result<(), &'static str> {
    let house = Town::build(&[block(100.0, 100.0, 14.0, 10.0, 7.0)], SIDE_M).ok_or("no house")?;
    // Four walls and two slopes with four corners, and two gables with three.
    assert_eq!((house.corners.len(), house.indices.len()), (30, 42));
    let rise = 0.5 * 10.0 * 0.7;
    assert!((top(&house) - (7.0 - 0.6 * rise + rise)).abs() < 1e-3);

    let hall = Town::build(&[block(100.0, 100.0, 80.0, 40.0, 12.0)], SIDE_M).ok_or("no hall")?;
    assert_eq!(top(&hall), 12.0);
    let roofs = hall
        .corners
        .iter()
        .filter(|c| matches!(c.paint, [_, _, _, ROOF]));
    assert!(roofs.clone().count() == 6 && roofs.clone().all(|c| c.level == Level::Above(12.0)));
    Ok(())
}

#[test]
fn a_corner_on_a_straight_wall_does_not_take_the_ridge_away() {
    let mut outline = block(100.0, 100.0, 14.0, 10.0, 7.0);
    outline.exterior.insert(1, [107.0 / SIDE_M, 100.0 / SIDE_M]);
    assert!(roof::Gable::over(&outline.exterior, 7.0, SIDE_M).is_some());
    outline.exterior.insert(1, [104.0 / SIDE_M, 96.0 / SIDE_M]);
    assert!(roof::Gable::over(&outline.exterior, 7.0, SIDE_M).is_none());
}

#[test]
fn a_building_on_the_border_is_cut_there_without_a_wall_inside() -> Result<(), &'static str> {
    let town = Town::build(&[block(-10.0, 100.0, 30.0, 10.0, 7.0)], SIDE_M).ok_or("no house")?;
    assert!(
        town.corners
            .iter()
            .all(|c| c.at.iter().all(|v| (0.0..=1.0).contains(v)))
    );
    let feet = town.corners.iter().filter(|c| c.level == Level::Foot);
    assert_eq!(feet.count(), 6);
    assert!(Town::build(&[block(-50.0, 100.0, 30.0, 10.0, 7.0)], SIDE_M).is_none());
    Ok(())
}

#[test]
fn a_courtyard_has_walls_and_no_roof() -> Result<(), &'static str> {
    let mut outline = block(100.0, 100.0, 40.0, 40.0, 18.0);
    let mut yard = block(110.0, 110.0, 20.0, 20.0, 18.0).exterior;
    yard.reverse();
    outline.holes.push(yard);
    let town = Town::build(&[outline], SIDE_M).ok_or("no block")?;
    let feet = town.corners.iter().filter(|c| c.level == Level::Foot);
    assert_eq!(feet.count(), 16);
    let mut area = 0.0;
    for [a, b, c] in town.indices.as_chunks::<3>().0.iter().copied() {
        let at = |i: u32| town.corners.get(i as usize).copied();
        let (Some(a), Some(b), Some(c)) = (at(a), at(b), at(c)) else {
            return Err("an index without a corner");
        };
        if matches!(a.paint, [_, _, _, ROOF]) {
            let [[ax, ay], [bx, by], [cx, cy]] = [a.at, b.at, c.at].map(|p| p.map(f64::from));
            area += 0.5 * ((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)).abs() * SIDE_M * SIDE_M;
        }
    }
    assert!((area - 1200.0).abs() < 2.0, "{area}");
    Ok(())
}

#[test]
fn every_house_owns_its_corners() -> Result<(), &'static str> {
    let outlines = [
        block(100.0, 100.0, 14.0, 10.0, 7.0),
        block(200.0, 100.0, 80.0, 40.0, 12.0),
    ];
    let town = Town::build(&outlines, SIDE_M).ok_or("no town")?;
    let ranges: Vec<_> = town.houses.iter().map(|h| h.corners.clone()).collect();
    assert_eq!(ranges, [0..30, 30..town.corners.len()]);
    Ok(())
}

#[test]
fn windows_and_storeys_are_whole_on_every_long_wall() -> Result<(), &'static str> {
    for (width, depth, height_m) in [(14.0, 10.0, 7.0), (31.0, 17.0, 18.0), (40.0, 23.0, 61.0)] {
        let outline = block(100.0, 100.0, width, depth, height_m);
        let town = Town::build(&[outline], SIDE_M).ok_or("no house")?;
        let front = town.corners.first().ok_or("no wall")?.paint;
        let [wide, storey] = bay(front[3]).ok_or("no windows")?;
        let whole = |units: f32| (units - units.round()).abs() < 1e-3 && units.round() >= 1.0;
        let wall = town.corners.get(..4).ok_or("no wall")?;
        let along = wall.iter().fold(0.0, |far: f32, c| far.max(c.along));
        assert!(whole(along / wide), "{along} m of wall");
        let top = wall.iter().find_map(|c| match c.level {
            Level::Above(top) => Some(top),
            Level::Foot => None,
        });
        let up = top.ok_or("no top")? * town.houses.first().ok_or("no house")?.stretch;
        assert!(whole(up / storey), "{up} m of storeys");
    }
    Ok(())
}
