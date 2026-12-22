//! Compile-time zlib compression for embedded NAIF ephemeris kernels.

use std::error::Error;
use std::fs;
use std::io::{Write, stdout};
use std::path::PathBuf;

use flate2::Compression;
use flate2::write::ZlibEncoder;

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("no manifest")?);
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("no OUT_DIR")?);
    let assets = [
        (
            "data/solar_de440s_mar099s_2026_2028.bsp",
            "solar_de440s_mar099s_2026_2028.bsp.zlib",
        ),
        (
            "data/earth_itrf93_2026_2028.bpc",
            "earth_itrf93_2026_2028.bpc.zlib",
        ),
        (
            "data/moon_pa_de440_2026_2028.bpc",
            "moon_pa_de440_2026_2028.bpc.zlib",
        ),
        ("data/pck00011.tpc", "pck00011.tpc.zlib"),
        ("data/moon_de440_250416.tf", "moon_de440_250416.tf.zlib"),
        ("data/gm_de440.tpc", "gm_de440.tpc.zlib"),
    ];
    for (rel, out_name) in assets {
        let src = manifest_dir.join(rel);
        writeln!(stdout(), "cargo:rerun-if-changed={}", src.display())?;
        let raw = fs::read(&src)?;
        let mut encoder = ZlibEncoder::new(Vec::with_capacity(raw.len() / 2), Compression::best());
        encoder.write_all(&raw)?;
        let compressed = encoder.finish()?;
        fs::write(out_dir.join(out_name), compressed)?;
    }
    Ok(())
}
