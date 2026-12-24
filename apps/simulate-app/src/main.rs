//! The Simulate executable for desktop and the browser.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    simulate_app::run(simulate_app::Equipment::default())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    simulate_app::run(simulate_app::Equipment::default());
}
