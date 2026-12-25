//! Writes the WP-3D mesh, as the simulator receives it, to a `.usda` file for offline checks:
//! `cargo run --release -p sim-wp3d --example export_usda -- <out.usda>`.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args()
        .nth(1)
        .ok_or("usage: export_usda <out.usda>")?;
    std::fs::write(out, sim_wp3d::wp3d_usda()?)?;
    Ok(())
}
