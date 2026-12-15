//! WebAssembly stack reservation for the unoptimized browser simulator.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut cargo = io::stdout().lock();
    writeln!(cargo, "cargo:rerun-if-changed=build.rs")?;
    // In debug builds the browser startup future retains multiple copies of
    // the flight and map state across WebGPU initialization. The default 1 MiB
    // stack can underflow before the first canvas is attached.
    if std::env::var("TARGET").as_deref() == Ok("wasm32-unknown-unknown")
        && std::env::var("OPT_LEVEL").as_deref() == Ok("0")
    {
        writeln!(
            cargo,
            "cargo:rustc-link-arg-bin=simulate-app=-zstack-size=8388608"
        )?;
    }
    Ok(())
}
