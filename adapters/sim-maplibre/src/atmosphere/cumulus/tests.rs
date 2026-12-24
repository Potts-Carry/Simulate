use super::*;

const SHADER: &str = include_str!("../cumulus.wgsl");

pub(super) fn stages() -> Option<[Stage; STAGES]> {
    Grown::parse(ASSET).map(|grown| grown.stages)
}

#[test]
fn the_shader_reads_the_levels_that_the_file_holds() {
    let grown = Grown::parse(ASSET);
    assert!(grown.is_some(), "the simulated cloud does not load");
    let mut first = 0;
    for stage in grown.iter().flat_map(|g| g.stages) {
        assert_eq!(stage.first_level, first);
        first += stage.levels;
        let line = format!(
            "vec4<f32>({:.1}, {:.1}, {:.1}, {:.1})",
            stage.first_level as f32,
            stage.levels as f32,
            stage.level_m,
            stage.reach_m.round()
        );
        assert!(SHADER.contains(&line), "{line} is not in the shader");
        assert!(stage.top_m < stage.level_m * stage.levels as f32);
        // Stages must not run into each other in the smallest copy.
        assert_eq!(stage.levels % (1 << (SIZES - 1)), 0);
        // The shader stops looking at 0.4 of the width of the volume.
        assert!(stage.reach_m < 0.4 * 4_160.0, "{}", stage.reach_m);
    }
    let size = grown.map(|g| (g.size, g.texels.len()));
    assert_eq!(
        size,
        Some(([208, 208, first], (208 * 208 * first * 2) as usize))
    );
    for line in [
        format!("CUMULUS_SIDE: i32 = {SIDE};"),
        format!("CUMULUS_LIST: i32 = {LAYERS};"),
        format!("CUMULUS_SQUARE_M: f32 = {:.1};", table::SQUARE_M),
    ] {
        assert!(SHADER.contains(&line), "{line} is not in the shader");
    }
}

// The towers of a storm carry their row of the table of stages and their proportions as
// numbers, which spares the shader a table for every sample.
#[test]
fn the_towers_of_a_storm_keep_the_proportions_of_the_simulated_clouds() {
    let stages = stages().into_iter().flatten().collect::<Vec<_>>();
    let levels = stages.iter().map(|s| s.levels).sum::<u32>();
    assert!(SHADER.contains(&format!("/ {levels}.0;")));
    assert!(SHADER.contains(&format!("z >= {levels}u;")));
    let towers = SHADER.split("best = storm_tower(best, at, up_m, storm, ");
    let towers: Vec<Vec<f32>> = towers
        .skip(1)
        .map(|call| {
            let call = call.split(";").next().unwrap_or_default();
            let text = call.replace("vec4<f32>", "").replace("vec2<f32>", "");
            text.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
                .filter_map(|word| word.parse().ok())
                .collect()
        })
        .collect();
    assert_eq!(towers.len(), 7);
    let mut last = f32::MAX;
    for tower in &towers {
        let [_, _, wide, tall, first, count, level_m, reach, x, y] = tower[..] else {
            panic!("ten numbers, not {tower:?}");
        };
        let stage = stages.iter().find(|s| s.first_level as f32 == first);
        let Some(stage) = stage else {
            panic!("no stage starts at level {first}");
        };
        assert_eq!((count, reach), (stage.levels as f32, stage.reach_m.round()));
        assert!((level_m - stage.level_m).abs() < 1e-3);
        assert!((x.hypot(y) - 1.0).abs() < 1e-3);
        // The tallest comes first. In a storm twice as deep as its core is wide, no tower
        // is squashed or drawn out much.
        let top = tall * stage.top_m;
        assert!(top < last, "{top} after {last}");
        last = top;
        let ratio = 2.0 * tall / wide;
        assert!((0.8..1.6).contains(&ratio), "{ratio}");
    }
}

#[test]
fn a_smaller_copy_averages_each_channel() {
    let texels: Vec<u8> = (0..8).flat_map(|k| [10 * k, 200]).collect();
    assert_eq!(halve([2, 2, 2], &texels), [35, 200]);
    let grown = Grown::parse(ASSET);
    let small = grown.map(|g| halve(g.size, &g.texels).len() * 8 == g.texels.len());
    assert_eq!(small, Some(true));
}

#[test]
fn a_damaged_file_leaves_the_clouds_made_of_noise() {
    assert!(Grown::parse(&[]).is_none());
    assert!(Grown::parse(b"CUMU").is_none());
    let (half, _) = ASSET.split_at(ASSET.len() / 2);
    assert!(Grown::parse(half).is_none());
}
