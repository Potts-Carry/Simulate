//! Compile-time zlib compression for the embedded Raketa OpenUSD stage.

use std::error::Error;
use std::fs;
use std::io::{Write, stdout};
use std::path::PathBuf;

use flate2::Compression;
use flate2::write::ZlibEncoder;

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("CARGO_FEATURE_WEB_LAZY_HANGAR").is_some() {
        return Ok(());
    }
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").ok_or("no manifest")?);
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("no OUT_DIR")?);
    let src = manifest_dir.join("assets/retro_rocket_v4.usd");
    writeln!(stdout(), "cargo:rerun-if-changed={}", src.display())?;
    let raw = fs::read(&src)?;
    let mut encoder = ZlibEncoder::new(Vec::with_capacity(raw.len() / 2), Compression::best());
    encoder.write_all(&raw)?;
    let compressed = encoder.finish()?;
    fs::write(out_dir.join("retro_rocket_v4.usd.zlib"), compressed)?;
    Ok(())
}
