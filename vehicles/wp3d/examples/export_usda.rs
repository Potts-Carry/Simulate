//! Writes the WP-3D mesh, as the simulator receives it, to a `.usda` file for offline checks:
//! `cargo run --release -p sim-wp3d --example export_usda -- <out.usda> [n42rf|n43rf]`.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args()
        .nth(1)
        .ok_or("usage: export_usda <out.usda> [n42rf|n43rf]")?;
    let livery = match std::env::args().nth(2) {
        Some(id) => sim_wp3d::Wp3dLivery::from_id(&id).ok_or("unknown airframe")?,
        None => sim_wp3d::Wp3dLivery::default(),
    };
    std::fs::write(out, sim_wp3d::wp3d_usda(livery)?)?;
    Ok(())
}
