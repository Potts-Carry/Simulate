//! Block capitals raised on cabin signs and seat tags, as five-by-seven dot rows.

use crate::faceplate::Face;
use crate::mesh::MeshBuilder;

/// Rows of `c`, top first; bit 4 is the leftmost column.
const fn rows(c: char) -> [u8; 7] {
    match c {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'N' => [0x11, 0x19, 0x19, 0x15, 0x13, 0x13, 0x11],
        'S' | '5' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        '0' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '6' => [0x0E, 0x10, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x02, 0x04, 0x04, 0x04],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        '-' => [0x00, 0x00, 0x00, 0x0E, 0x00, 0x00, 0x00],
        _ => [0; 7],
    }
}

/// Letters `text`, `height` inches tall and centred at `xy` on `face`.
pub(super) fn letter(
    mesh: &mut MeshBuilder,
    face: Face,
    [x, y]: [f32; 2],
    height: f32,
    text: &str,
) {
    let cell = height / 7.0;
    let advance = 6.0 * cell;
    let half = 0.5 * (advance * text.chars().count() as f32 - cell);
    let lift = face.normal() * 0.0003;
    for (k, c) in text.chars().enumerate() {
        let left = x - half + k as f32 * advance;
        for (r, bits) in rows(c).into_iter().enumerate() {
            let top = y + height * 0.5 - r as f32 * cell;
            for (first, len) in runs(bits) {
                let (x0, x1) = (
                    left + first as f32 * cell,
                    left + (first + len) as f32 * cell,
                );
                let corners = [[x0, top - cell], [x1, top - cell], [x1, top], [x0, top]]
                    .map(|p| face.at(p) + lift);
                mesh.polygon(&corners, face.normal());
            }
        }
    }
}

/// Runs of set dots in a five-column row as `(first column, length)`.
fn runs(bits: u8) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for col in 0..5_u32 {
        if bits >> (4 - col) & 1 == 0 {
            continue;
        }
        match out.last_mut() {
            Some((first, len)) if *first + *len == col => *len = len.wrapping_add(1),
            _ => out.push((col, 1)),
        }
    }
    out
}
