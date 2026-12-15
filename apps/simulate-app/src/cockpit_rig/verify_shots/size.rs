//! Viewport shared by deterministic cockpit captures.

use super::{AppSimError, SHOT_SIZE};

pub(super) fn size_px() -> Result<[u32; 2], AppSimError> {
    std::env::var("SIMULATE_VERIFY_SIZE")
        .ok()
        .map_or(Ok(SHOT_SIZE), |v| {
            parse_size(&v).ok_or_else(|| AppSimError::Screenshot {
                detail: "SIMULATE_VERIFY_SIZE must be WIDTHxHEIGHT, 320x180 to 4096x4096"
                    .to_owned(),
            })
        })
}

fn parse_size(v: &str) -> Option<[u32; 2]> {
    let (width, height) = v.split_once('x')?;
    let w = width.parse().ok()?;
    let h = height.parse().ok()?;
    ((320..=4096).contains(&w) && (180..=4096).contains(&h)).then_some([w, h])
}

#[test]
fn target_size_accepts_odd_width_and_rejects_invalid_extents() {
    assert_eq!(parse_size("1920x1080"), Some([1920, 1080]));
    assert_eq!(parse_size("1365x767"), Some([1365, 767]));
    for invalid in ["", "0x0", "1080", "3840x4097", "1920x", "-1x1080"] {
        assert_eq!(parse_size(invalid), None);
    }
}
