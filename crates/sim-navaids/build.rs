//! Compresses the station catalogues that the crate embeds.

use std::error::Error;
use std::fs;
use std::io::{Write, stdout};
use std::path::PathBuf;

use flate2::Compression;
use flate2::write::ZlibEncoder;

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("no manifest")?);
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("no OUT_DIR")?);
    for name in ["radios.bin", "beacons.bin"] {
        let source = manifest_dir.join("data").join(name);
        writeln!(stdout(), "cargo:rerun-if-changed={}", source.display())?;
        let raw = fs::read(&source)?;
        let mut encoder = ZlibEncoder::new(Vec::with_capacity(raw.len() / 2), Compression::best());
        encoder.write_all(&raw)?;
        fs::write(
            out_dir.join(name).with_extension("bin.zlib"),
            encoder.finish()?,
        )?;
    }
    Ok(())
}
